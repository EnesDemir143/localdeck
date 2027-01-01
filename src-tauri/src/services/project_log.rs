//! The output of commands that LocalDeck started, in one bounded file per project.
//!
//! The commands append to the file themselves, because they outlive LocalDeck. So LocalDeck can't
//! count what they write; while it runs, it looks at the sizes now and then.

use super::runtime::{lock, Runtime};
use super::tunnels::log::{plain_text, redact, MAX_CHARS};
use crate::error::{AppError, AppResult};
use crate::models::ProjectId;
use crate::platform;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// The most that is read and returned at once.
const MAX_LINES: usize = 500;
const MAX_BYTES: usize = 256 * 1024;
/// A file larger than this is cut to its end.
const LIMIT: u64 = 5 << 20;
const KEEP: u64 = 1 << 20;
const CHECK_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLog {
    /// Oldest first, without terminal sequences and known credentials.
    pub lines: Vec<String>,
    /// There are older lines than these.
    pub more: bool,
}

#[derive(Default)]
pub(super) struct Logs {
    dir: OnceLock<PathBuf>,
    /// Held while a file is emptied, cut, read or deleted: each needs the others to be done.
    /// Nothing else is locked or waited for meanwhile.
    files: Mutex<()>,
    checked: Mutex<Option<Instant>>,
}

impl Logs {
    fn path(&self, id: ProjectId) -> Option<PathBuf> {
        Some(self.dir.get()?.join(format!("{id}.log")))
    }

    /// Where the project's commands write to. Without a file they still start, so this is no error.
    pub fn open(&self, id: ProjectId, anew: bool) -> Option<File> {
        let path = self.path(id)?;
        let _turn = lock(&self.files);
        platform::open_log(&path, anew)
            .inspect_err(|err| tracing::warn!(project = id, %err, "could not open the log"))
            .ok()
    }

    pub fn remove(&self, ids: &[ProjectId]) {
        for id in ids {
            let Some(path) = self.path(*id) else {
                return;
            };
            let _turn = lock(&self.files);
            match fs::remove_file(path) {
                Err(err) if err.kind() != ErrorKind::NotFound => {
                    tracing::warn!(project = id, %err, "could not delete the log");
                }
                _ => {}
            }
        }
    }

    /// Cuts files that have become too large, on a thread of its own. Called after every scan;
    /// most calls do nothing.
    pub fn tend(self: &Arc<Self>, now: Instant) {
        if self.dir.get().is_none() {
            return;
        }
        {
            let mut checked = lock(&self.checked);
            if checked.is_some_and(|at| now.duration_since(at) < CHECK_INTERVAL) {
                return;
            }
            *checked = Some(now);
        }
        let logs = self.clone();
        let thread = std::thread::Builder::new().name("localdeck-logs".to_string());
        if let Err(err) = thread.spawn(move || logs.cut_all(LIMIT, KEEP)) {
            tracing::warn!(%err, "could not look at the logs");
        }
    }

    /// Every file in the folder, not only those of this session: projects outlive LocalDeck.
    fn cut_all(&self, limit: u64, keep: u64) {
        // There is no folder before the first start.
        let Some(Ok(entries)) = self.dir.get().map(fs::read_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let too_large = entry
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.len() > limit);
            if !too_large {
                continue;
            }
            let _turn = lock(&self.files);
            if let Err(err) = cut(&entry.path(), limit, keep) {
                tracing::warn!(%err, "could not cut a log");
            }
        }
    }

    /// The end of the log, and when it was written, in epoch milliseconds.
    fn read(&self, id: ProjectId, count: usize) -> io::Result<Option<(ProjectLog, i64)>> {
        let Some(path) = self.path(id) else {
            return Ok(None);
        };
        let turn = lock(&self.files);
        let mut file = match File::open(path) {
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            file => file?,
        };
        let meta = file.metadata()?;
        let start = meta.len().saturating_sub(MAX_BYTES as u64);
        let written_at = meta.modified()?.duration_since(UNIX_EPOCH);
        let written_at = written_at.map_or(0, |at| at.as_millis() as i64);
        let end = read_from(&mut file, start, MAX_BYTES)?;
        drop(turn);
        Ok(Some((last_lines(&end, start > 0, count), written_at)))
    }
}

fn read_from(file: &mut File, start: u64, most: usize) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::with_capacity(most);
    file.take(most as u64).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Reduces a file to its last whole lines. Commands go on appending meanwhile: their output stays
/// behind the part that is rewritten, so it can get lost, but never ends up between other lines.
fn cut(path: &Path, limit: u64, keep: u64) -> io::Result<()> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    let length = file.metadata()?.len();
    // It may have begun anew since someone looked.
    if length <= limit {
        return Ok(());
    }
    let end = read_from(&mut file, length.saturating_sub(keep), keep as usize)?;
    let after_break = |at: usize| at + 1;
    let first = end.iter().position(|b| *b == b'\n').map_or(0, after_break);
    let last = end.iter().rposition(|b| *b == b'\n').map_or(0, after_break);
    // Without a whole line in it, a piece of one is better than nothing.
    let kept = if first < last {
        &end[first..last]
    } else {
        &end
    };
    file.seek(SeekFrom::Start(0))?;
    file.write_all(kept)?;
    file.set_len(kept.len() as u64)
}

/// The last `count` lines of `bytes`, which are the end of a longer text if `cut`.
fn last_lines(bytes: &[u8], cut: bool, count: usize) -> ProjectLog {
    let count = count.min(MAX_LINES);
    let mut rest = bytes;
    if cut {
        // The beginning of the first line is missing, and with it perhaps what shows that the rest
        // is a password.
        let end = rest.iter().position(|b| matches!(b, b'\n' | b'\r'));
        rest = end.map_or(&[], |end| &rest[end + 1..]);
    }
    let mut log = ProjectLog {
        lines: Vec::new(),
        more: cut,
    };
    if rest.is_empty() {
        return log;
    }
    let mut left = MAX_BYTES;
    for line in rest
        .strip_suffix(b"\n")
        .unwrap_or(rest)
        .rsplit(|b| *b == b'\n')
    {
        let line = (log.lines.len() < count).then(|| clean_line(line));
        // Replacing broken characters makes a text longer.
        let Some(line) = line.filter(|line| line.len() <= left) else {
            log.more = true;
            break;
        };
        left -= line.len();
        log.lines.push(line);
    }
    log.lines.reverse();
    log
}

/// What a terminal would show in the end: progress displays overwrite their line after each `\r`.
fn clean_line(line: &[u8]) -> String {
    let text = line
        .rsplit(|b| *b == b'\r')
        .map(|part| plain_text(&String::from_utf8_lossy(part)))
        .find(|text| !text.is_empty())
        .unwrap_or_default();
    let mut text = redact(&text);
    if let Some((end, _)) = text.char_indices().nth(MAX_CHARS) {
        text.truncate(end);
        text.push('…');
    }
    text
}

impl Runtime {
    /// Where logs are kept. Without one, output is discarded. Only the first call counts.
    pub fn set_log_dir(&self, dir: PathBuf) {
        let _ = self.logs.dir.set(dir);
    }

    /// The last `lines` lines. `None` when LocalDeck hasn't started this project, or something else
    /// has started it since: the old lines would pass for those of what runs now.
    pub fn project_log(&self, id: ProjectId, lines: usize) -> AppResult<Option<ProjectLog>> {
        if !lock(&self.state).registry.contains_key(&id) {
            return Err(AppError::ProjectNotFound { id });
        }
        let failed =
            |err: io::Error| AppError::Internal(format!("The project's log can't be read: {err}"));
        let Some((log, written_at)) = self.logs.read(id, lines).map_err(failed)? else {
            return Ok(None);
        };
        let snapshot = self.snapshot();
        let project = snapshot.projects.iter().find(|project| project.id == id);
        let started = project.and_then(|p| p.processes.iter().filter_map(|p| p.started_at).min());
        let is_old = !log.lines.is_empty() && started.is_some_and(|started| written_at < started);
        Ok((!is_old).then_some(log))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    fn lines(bytes: &[u8]) -> Vec<String> {
        last_lines(bytes, false, MAX_LINES).lines
    }

    #[test]
    fn a_log_is_cut_to_whole_lines_while_a_command_goes_on_writing() {
        let tmp = TempDir::new().unwrap();
        let logs = Logs::default();
        logs.dir.set(tmp.path().join("logs")).unwrap();
        let file = logs.open(1, true).unwrap();
        let path = logs.path(1).unwrap();
        // Keep the same append descriptor across cuts. A fast writer can otherwise exit
        // before the test thread is scheduled even once.
        use std::io::{BufRead, BufReader};
        let script = r#"
            i=0
            while read -r end; do
                while [ "$i" -lt "$end" ]; do
                    echo "line $i end"
                    i=$((i+1))
                done
                echo "$i" >&2
            done
        "#;
        let mut writer = Command::new("sh")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(file)
            .spawn()
            .unwrap();
        let mut ready = BufReader::new(writer.stderr.take().unwrap()).lines();
        for end in [1000, 2000, 3000] {
            writeln!(writer.stdin.as_mut().unwrap(), "{end}").unwrap();
            assert_eq!(ready.next().unwrap().unwrap(), end.to_string());
            assert!(fs::metadata(&path).unwrap().len() > 4096);
            logs.cut_all(4096, 1024);
            assert!(fs::metadata(&path).unwrap().len() <= 1024);
        }
        // Also exercise concurrent appends, without depending on how often the OS
        // schedules the reader before the writer finishes.
        writeln!(writer.stdin.as_mut().unwrap(), "4000\n6000").unwrap();
        assert_eq!(ready.next().unwrap().unwrap(), "4000");
        logs.cut_all(4096, 1024);
        assert_eq!(ready.next().unwrap().unwrap(), "6000");
        logs.cut_all(4096, 1024);
        writeln!(writer.stdin.as_mut().unwrap(), "6002").unwrap();
        assert!(writer.wait().unwrap().success());
        logs.cut_all(4096, 1024);
        assert!(fs::metadata(&path).unwrap().len() <= 4096);

        let text = fs::read_to_string(&path).unwrap();
        let numbers: Vec<u32> = text
            .lines()
            .map(|line| {
                let number = line
                    .strip_prefix("line ")
                    .and_then(|l| l.strip_suffix(" end"));
                number.unwrap_or_else(|| panic!("broken line {line:?}"))
            })
            .map(|number| number.parse().unwrap())
            .collect();
        assert!(numbers.is_sorted_by(|a, b| a < b), "{numbers:?}");
        assert!(numbers.ends_with(&[6000, 6001]));
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn cutting_keeps_the_end_and_leaves_small_files_alone() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join("1.log");
        for (text, kept) in [
            ("aaaa\nbbbb\ncccc\n", "cccc\n"),
            ("aaaa\nbbbb\ncccc\ndd", "cccc\n"),
            ("aaaabbbbccccdddd", "ccccdddd"),
            ("aaaa\nbbbb", "aaaa\nbbbb"),
        ] {
            fs::write(&path, text).unwrap();
            cut(&path, 10, 8).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), kept);
        }
    }

    #[test]
    fn reads_only_the_end_of_a_big_file() {
        let tmp = TempDir::new().unwrap();
        let logs = Logs::default();
        logs.dir.set(tmp.path().to_path_buf()).unwrap();
        assert_eq!(logs.read(1, 5).unwrap(), None);
        let text: String = (0..200_000).map(|n| format!("line {n}\n")).collect();
        fs::write(logs.path(1).unwrap(), text).unwrap();
        let (log, _) = logs.read(1, 2).unwrap().unwrap();
        assert_eq!(log.lines, ["line 199998", "line 199999"]);
        assert!(log.more);
        assert_eq!(
            logs.read(1, usize::MAX).unwrap().unwrap().0.lines.len(),
            500
        );
    }

    #[test]
    fn says_whether_there_are_older_lines() {
        let log = |bytes: &[u8], cut, count| {
            let log = last_lines(bytes, cut, count);
            (log.lines, log.more)
        };
        let some = |lines: &[&str]| lines.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(log(b"", false, 5), (vec![], false));
        assert_eq!(log(b"a\n\nb\n", false, 3), (some(&["a", "", "b"]), false));
        assert_eq!(log(b"a\nb", false, 1), (some(&["b"]), true));
        assert_eq!(log(b"a\n", false, 0), (vec![], true));
        // The first line may be the rest of a password.
        assert_eq!(log(b"word=x y\nb\n", true, 5), (some(&["b"]), true));
        assert_eq!(log(b"word=x", true, 5), (vec![], true));
    }

    #[test]
    fn lines_look_as_in_a_terminal_and_hold_no_credentials() {
        assert_eq!(
            lines(b"10%\r\x1b[K50%\r100%\r\n\x1b[31mred\x1b[0m\nbad \xff\0 byte\n80%\r"),
            ["100%", "red", "bad \u{fffd} byte", "80%"]
        );
        assert_eq!(
            lines(b"DB_PASSWORD=abc\nto postgres://me:abc@db/x\n"),
            ["DB_PASSWORD=[redacted]", "to postgres://me:[redacted]@db/x"]
        );
    }

    #[test]
    fn the_answer_stays_small_whatever_was_written() {
        let long = lines("ü".repeat(MAX_CHARS + 5).as_bytes());
        assert_eq!(long[0].chars().count(), MAX_CHARS + 1);
        assert!(long[0].ends_with('…'));
        // Each broken byte becomes three.
        let broken = [[0xff; 1000].as_slice(), b"\n"].concat().repeat(260);
        let log = last_lines(&broken, false, MAX_LINES);
        assert!(log.more);
        assert!(log.lines.iter().map(String::len).sum::<usize>() <= MAX_BYTES);
    }
}
