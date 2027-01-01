//! Running the user's own command-line tools (`cloudflared`, `tailscale`) and reading their output.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::command::Os;
use super::shell_path::{is_executable, resolve_program, user_path};
use super::Signal;
use crate::error::{AppError, AppResult};

const POLL: Duration = Duration::from_millis(20);
/// More than any answer these tools give; the rest is dropped.
const MAX_OUTPUT: u64 = 4 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Where the user's shell would find `name`. May block on first use, like [`user_path`].
pub fn find_program(name: &str) -> Option<PathBuf> {
    resolve_program(name, user_path()).or_else(|| bundled_program(Os::current().ok()?, name))
}

/// Tailscale's Mac app contains the command-line tool but doesn't put it in the `PATH`.
fn bundled_program(os: Os, name: &str) -> Option<PathBuf> {
    let program = Path::new("/Applications/Tailscale.app/Contents/MacOS/Tailscale");
    let found = os == Os::MacOs && name == "tailscale" && is_executable(program);
    found.then(|| program.to_path_buf())
}

/// Starts a tool that keeps running, with its output piped. The caller reads both pipes and waits
/// for the child. It gets its own process group, so a signal to LocalDeck's doesn't reach it.
pub fn spawn_tool(program: &Path, args: &[OsString], env: &[(&str, &str)]) -> AppResult<Child> {
    spawn(program, args, env, Stdio::null(), None)
}

/// Like [`spawn_tool`], with an open input that gets `input` first. It closes when the child is
/// dropped or LocalDeck ends, however that happens, so what runs at the other end of an SSH
/// connection can tell. The input is written on a thread of its own, so a tool that doesn't read
/// it cannot hold up the caller.
pub fn spawn_tool_with_input(
    program: &Path,
    args: &[OsString],
    env: &[(&str, &str)],
    input: &[u8],
) -> AppResult<Child> {
    let mut child = spawn(program, args, env, Stdio::piped(), None)?;
    if input.is_empty() {
        return Ok(child);
    }
    let writer = match child
        .stdin
        .as_ref()
        .map(|pipe| pipe.as_fd().try_clone_to_owned())
    {
        Some(Ok(fd)) => File::from(fd),
        Some(Err(err)) => {
            signal_tool(child.id(), Signal::Kill);
            let _ = child.wait();
            let name = program.file_name().unwrap_or(program.as_os_str());
            return Err(AppError::CommandSpawnFailed(format!(
                "`{}`: could not send its input: {err}",
                name.to_string_lossy()
            )));
        }
        None => return Ok(child),
    };
    let input = input.to_vec();
    // The original pipe stays in `child.stdin`, so SSH still sees an open input until the child
    // ends or is dropped.
    thread::spawn(move || {
        let mut writer = writer;
        let _ = writer.write_all(&input);
    });
    Ok(child)
}

fn spawn(
    program: &Path,
    args: &[OsString],
    env: &[(&str, &str)],
    stdin: Stdio,
    path: Option<&OsStr>,
) -> AppResult<Child> {
    let mut command = Command::new(program);
    command.args(args).envs(env.iter().copied());
    // A tool of the system must not load or run what LocalDeck's own AppImage brought with it.
    clean_appimage(&mut command);
    command
        .env("PATH", path.map_or_else(tool_path, OsStr::to_os_string))
        // Belongs to no project.
        .current_dir("/")
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|err| {
            let name = program.file_name().unwrap_or(program.as_os_str());
            AppError::CommandSpawnFailed(format!("`{}`: {err}", name.to_string_lossy()))
        })
}

/// An AppImage brings its own libraries and programs with it. `APPDIR` marks a process that was
/// started from one. A tool of the system must not take them for its own.
pub(super) fn clean_appimage(command: &mut Command) {
    let Some(appdir) = env::var_os("APPDIR") else {
        return;
    };
    let appdir = PathBuf::from(appdir);
    for (key, value) in env::vars_os() {
        let own = matches!(key.to_str(), Some("APPIMAGE" | "APPDIR" | "OWD" | "ARGV0"));
        if own || mentions(&value, &appdir) {
            command.env_remove(&key);
        }
    }
    for key in ["PATH", "XDG_DATA_DIRS", "XDG_CONFIG_DIRS"] {
        if let Some(value) = env::var_os(key) {
            command.env(key, without(&value, &appdir));
        }
    }
}

/// Whether `value` names `folder`, as one path or one of several.
fn mentions(value: &OsStr, folder: &Path) -> bool {
    let folder = folder.as_os_str().as_encoded_bytes();
    !folder.is_empty()
        && value
            .as_encoded_bytes()
            .windows(folder.len())
            .any(|part| part == folder)
}

/// The user's `PATH`, without the folders of an AppImage.
fn tool_path() -> OsString {
    let path = user_path();
    match env::var_os("APPDIR") {
        Some(appdir) => without(path, Path::new(&appdir)),
        None => path.to_os_string(),
    }
}

fn without(path: &OsStr, folder: &Path) -> OsString {
    let kept: Vec<PathBuf> = env::split_paths(path)
        .filter(|entry| !entry.starts_with(folder))
        .collect();
    env::join_paths(kept).unwrap_or_default()
}

/// Signals a tool started with [`spawn_tool`] and everything it started: an installed `tailscale`
/// is often a script around the real program. The child must not have been waited for yet, so that
/// its number can't belong to something else. One that has already ended is fine.
pub fn signal_tool(child_pid: u32, signal: Signal) {
    let raw = match signal {
        Signal::Terminate => libc::SIGTERM,
        Signal::Kill => libc::SIGKILL,
    };
    if let Some(group) = libc::pid_t::try_from(child_pid).ok().filter(|pid| *pid > 1) {
        // SAFETY: `killpg(2)` takes plain integers; `group > 1` is the group made by `spawn_tool`.
        unsafe { libc::killpg(group, raw) };
    }
}

/// Blocks until `child` has ended, and leaves it to be waited for: until then its process id, and
/// that of its group, stays reserved.
pub fn await_exit(child: &Child) {
    // SAFETY: an all-zero `siginfo_t` is valid, and the call only writes to it. The caller's
    // `Child` keeps the id from being reaped elsewhere.
    unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        let options = libc::WEXITED | libc::WNOWAIT;
        while libc::waitid(libc::P_PID, child.id(), &mut info, options) == -1
            && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted
        {}
    }
}

/// Runs a tool to its end and returns what it printed. Ends it after `timeout`.
pub fn tool_output(
    program: &Path,
    args: &[OsString],
    env: &[(&str, &str)],
    timeout: Duration,
) -> AppResult<ToolOutput> {
    let child = spawn_tool(program, args, env)?;
    output_of(child, program, timeout, &AtomicBool::new(false))
}

/// Like [`tool_output`], for a tool that reads `input` to its end. Setting `cancelled` ends it.
pub fn tool_output_with_input(
    program: &Path,
    args: &[OsString],
    input: &[u8],
    timeout: Duration,
    cancelled: &AtomicBool,
) -> AppResult<ToolOutput> {
    tool_output_with_input_in(program, args, None, input, timeout, cancelled)
}

/// Like [`tool_output_with_input`], with `PATH` replaced by `path` when one is given.
pub fn tool_output_with_input_in(
    program: &Path,
    args: &[OsString],
    path: Option<&OsStr>,
    input: &[u8],
    timeout: Duration,
    cancelled: &AtomicBool,
) -> AppResult<ToolOutput> {
    let mut child = spawn(program, args, &[], Stdio::piped(), path)?;
    if let Some(mut pipe) = child.stdin.take() {
        let input = input.to_vec();
        // A tool that doesn't read would block this thread and not the caller.
        thread::spawn(move || {
            let _ = pipe.write_all(&input);
        });
    }
    output_of(child, program, timeout, cancelled)
}

fn output_of(
    mut child: Child,
    program: &Path,
    timeout: Duration,
    cancelled: &AtomicBool,
) -> AppResult<ToolOutput> {
    let stdout = collect(child.stdout.take());
    let stderr = collect(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if cancelled.load(Ordering::Relaxed) => break None,
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            Ok(None) | Err(_) => break None,
        }
    };
    let Some(status) = status else {
        // With everything it started: a helper left behind, such as the connection to a jump host,
        // would keep the pipes open and the threads reading them.
        signal_tool(child.id(), Signal::Kill);
        let _ = child.wait();
        if cancelled.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let name = program.file_name().unwrap_or(program.as_os_str());
        return Err(AppError::ToolUnavailable(format!(
            "`{}` did not answer in time",
            name.to_string_lossy()
        )));
    };
    Ok(ToolOutput {
        success: status.success(),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// Reads on a thread of its own, so that a full pipe never blocks the tool.
fn collect(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = pipe {
            let _ = pipe.take(MAX_OUTPUT).read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str, timeout: Duration) -> AppResult<ToolOutput> {
        tool_output(
            Path::new("/bin/sh"),
            &["-c".into(), script.into()],
            &[("LOCALDECK_TEST", "ü")],
            timeout,
        )
    }

    #[test]
    fn returns_both_outputs_and_whether_the_tool_succeeded() {
        let output = sh(
            "echo \"$LOCALDECK_TEST\"; echo no >&2; exit 3",
            Duration::from_secs(10),
        )
        .unwrap();
        assert_eq!(
            output,
            ToolOutput {
                success: false,
                stdout: "ü\n".into(),
                stderr: "no\n".into()
            }
        );
    }

    #[test]
    fn output_larger_than_a_pipe_does_not_block() {
        let output = sh(
            "head -c 300000 /dev/zero | tr '\\0' x",
            Duration::from_secs(10),
        )
        .unwrap();
        assert_eq!(output.stdout.len(), 300_000);
    }

    #[test]
    fn a_signal_reaches_the_program_behind_a_wrapper_script() {
        let script = "sleep 30 & echo started; wait";
        let mut child =
            spawn_tool(Path::new("/bin/sh"), &["-c".into(), script.into()], &[]).unwrap();
        let mut pipe = child.stdout.take().unwrap();
        pipe.read_exact(&mut [0; 8]).unwrap();
        signal_tool(child.id(), Signal::Terminate);
        await_exit(&child);
        // Both had the pipe open, so this only returns once both have ended.
        pipe.read_to_end(&mut Vec::new()).unwrap();
        assert_eq!(child.wait().unwrap().code(), None, "ended by the signal");
    }

    #[test]
    fn input_reaches_the_tool_and_ends_or_stays_open() {
        let sh = Path::new("/bin/sh");
        let never = AtomicBool::new(false);
        let args = ["-c".into(), "cat; echo end".into()];
        let long = Duration::from_secs(10);
        let output = tool_output_with_input(sh, &args, b"a\nb\n", long, &never).unwrap();
        assert_eq!(output.stdout, "a\nb\nend\n");

        let mut child = spawn_tool_with_input(sh, &args, &[], b"a\n").unwrap();
        let mut pipe = child.stdout.take().unwrap();
        pipe.read_exact(&mut [0; 2]).unwrap();
        assert!(child.try_wait().unwrap().is_none(), "its input is open");
        drop(child.stdin.take());
        let mut rest = String::new();
        pipe.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "end\n");
        child.wait().unwrap();
    }

    #[test]
    fn input_that_the_tool_does_not_read_yet_does_not_hold_up_returning() {
        let input = vec![b'x'; 1 << 20];
        let args: [OsString; 2] = ["-c".into(), "sleep 1; head -c 1048576 >/dev/null".into()];
        let started = Instant::now();
        let mut child = spawn_tool_with_input(Path::new("/bin/sh"), &args, &[], &input).unwrap();
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "returning waited for the input"
        );
        assert!(child.stdin.is_some(), "the input stays open");
        signal_tool(child.id(), Signal::Kill);
        await_exit(&child);
        assert_eq!(child.wait().unwrap().code(), None);
    }

    #[test]
    fn a_cancelled_tool_is_ended() {
        let cancelled = AtomicBool::new(false);
        let args = ["-c".into(), "exec sleep 30".into()];
        let started = Instant::now();
        let err = thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(50));
                cancelled.store(true, Ordering::Relaxed);
            });
            let long = Duration::from_secs(30);
            tool_output_with_input(Path::new("/bin/sh"), &args, b"", long, &cancelled)
        })
        .unwrap_err();
        assert!(matches!(err, AppError::Cancelled), "{err:?}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_tool_that_hangs_is_ended() {
        let started = Instant::now();
        let err = sh("exec sleep 30", Duration::from_millis(200)).unwrap_err();
        assert!(matches!(err, AppError::ToolUnavailable(_)), "{err:?}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn folders_of_an_appimage_are_left_out_of_paths() {
        let mount = Path::new("/tmp/.mount_LocalDeckAb12");
        let path = OsStr::new(
            "/tmp/.mount_LocalDeckAb12/usr/bin:/usr/bin:/tmp/.mount_LocalDeckAb12/bin:/bin",
        );
        assert_eq!(without(path, mount), OsString::from("/usr/bin:/bin"));
        assert_eq!(
            without(OsStr::new("/usr/bin"), mount),
            OsString::from("/usr/bin")
        );
        assert!(mentions(
            OsStr::new("/usr/lib:/tmp/.mount_LocalDeckAb12/usr/lib"),
            mount
        ));
        assert!(!mentions(OsStr::new("/usr/lib:/opt/lib"), mount));
        assert!(!mentions(
            OsStr::new("/tmp/.mount_LocalDeckAb12"),
            Path::new("")
        ));
    }
}
