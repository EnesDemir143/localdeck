//! The bounded log of one tunnel, and what its tool's output may look like.

use crate::models::{LogLevel, TunnelLogLine};
use std::collections::VecDeque;
use std::io::{self, BufRead, Read};

const MAX_LINES: usize = 500;
pub const MAX_CHARS: usize = 2_000;
/// The rest of a longer line is skipped while reading, so it never piles up in memory.
const MAX_LINE_BYTES: u64 = 16 * 1024;
const REDACTED: &str = "[redacted]";
/// What a secret is called, in lower case. More may follow, as in `SECRET_KEY_BASE`.
const SECRET_NAMES: [&str; 6] = [
    "password", "passwd", "secret", "api_key", "api-key", "apikey",
];
/// The longest rest of a name that is looked at.
const MAX_NAME: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Stdout,
    Stderr,
}

/// Calls `on_line` for each line until the other end closes. Lines come without colours.
pub fn read_lines(mut reader: impl BufRead, mut on_line: impl FnMut(&str)) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if (&mut reader)
            .take(MAX_LINE_BYTES)
            .read_until(b'\n', &mut line)?
            == 0
        {
            return Ok(());
        }
        if !line.ends_with(b"\n") {
            reader.skip_until(b'\n')?;
        }
        on_line(&plain_text(&String::from_utf8_lossy(&line)));
    }
}

/// Without terminal sequences and other control characters.
pub fn plain_text(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut chars = line.trim_end().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                // `ESC [ … letter`: colours, cursor movement.
                Some('[') => {
                    chars.find(|c| ('\u{40}'..='\u{7e}').contains(c));
                }
                // `ESC ( B`: character sets.
                Some(' '..='/') => {
                    chars.find(|c| ('\u{30}'..='\u{7e}').contains(c));
                }
                // `ESC ] … BEL` or `ESC ] … ESC \`: titles, links, and other texts for the terminal.
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' || (c == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\t' => text.push(' '),
            c if c.is_control() => {}
            c => text.push(c),
        }
    }
    text
}

/// Replaces credentials: JSON Web Tokens and tunnel tokens (`eyJ…`), Tailscale keys, whatever
/// follows `--token`, values with a name like `password`, and passwords in addresses.
pub fn redact(text: &str) -> String {
    let is_secret = |c: char| c.is_ascii_alphanumeric() || "_-+/=.".contains(c);
    let mut clean = text.to_string();
    for start in ["eyJ", "tskey-"] {
        clean = redact_after(&clean, &clean, start, |rest| {
            Some((0, rest.find(|c| !is_secret(c)).unwrap_or(rest.len())))
        });
    }
    for name in ["--token", "TUNNEL_TOKEN"] {
        clean = redact_after(&clean, &clean, name, |rest| {
            let from = rest.find(|c: char| !" =:\"'".contains(c))?;
            // `--token-file` and the like are something else.
            (from > 0).then(|| {
                let end = rest[from..].find([' ', '"', '\'']);
                (from, end.map_or(rest.len(), |end| from + end))
            })
        });
    }
    clean = redact_after(&clean, &clean, "--", flag_value);
    for name in SECRET_NAMES {
        let value = |rest: &str| named_value(rest, false);
        clean = redact_after(&clean, &clean.to_ascii_lowercase(), name, value);
    }
    clean = redact_after(&clean, &clean.to_ascii_lowercase(), "token", |rest| {
        // `max_tokens: 100` is no secret.
        let goes_on = rest.starts_with(|c: char| c.is_ascii_alphanumeric());
        named_value(rest, false).filter(|_| !goes_on)
    });
    clean = redact_after(
        &clean,
        &clean.to_ascii_lowercase(),
        "authorization",
        // Its schemes are endless, so all of it goes.
        |rest| named_value(rest, true),
    );
    redact_after(&clean, &clean, "://", url_password)
}

fn name_end(text: &str) -> Option<usize> {
    let mut start = text.char_indices().take(MAX_NAME);
    let end = start.find(|(_, c)| !(c.is_ascii_alphanumeric() || "_-".contains(*c)))?;
    Some(end.0)
}

/// The value in `--password value`, as it follows the dashes.
fn flag_value(rest: &str) -> Option<(usize, usize)> {
    let end = name_end(rest)?;
    let name = rest[..end].to_ascii_lowercase();
    let secret = name.ends_with("token") || SECRET_NAMES.iter().any(|n| name.contains(n));
    if !secret || name.ends_with("file") {
        return None;
    }
    let value = rest[end..]
        .strip_prefix(' ')?
        .trim_start_matches([' ', '"', '\'']);
    let length = value.find([' ', '"', '\'']).unwrap_or(value.len());
    let from = rest.len() - value.len();
    (length > 0 && !value.starts_with('-')).then_some((from, from + length))
}

/// The value in `=value`, `: value` or `": "value"`, as it follows a name; with `whole`, all words.
fn named_value(rest: &str, whole: bool) -> Option<(usize, usize)> {
    let name_end = name_end(rest)?;
    let after = rest[name_end..]
        .trim_start_matches([' ', '"', '\'', '\\'])
        .strip_prefix([':', '='])
        // `secret::Key` is a name in a program.
        .filter(|after| !after.starts_with(':'))?;
    let mut value = after.trim_start_matches([' ', '"', '\'', '\\', '>']);
    let before = &after[..after.len() - value.len()];
    let quote = before.chars().next_back().filter(|c| "\"'".contains(*c));
    for scheme in ["bearer ", "basic ", "token "] {
        let begins = value.get(..scheme.len());
        if begins.is_some_and(|begins| begins.eq_ignore_ascii_case(scheme)) {
            value = value[scheme.len()..].trim_start();
        }
    }
    let end = match quote {
        // JSON inside a text: `\"password\":\"value\"`.
        Some(_) if before.contains('\\') => value.find('\\'),
        Some(quote) => value.find(quote),
        None if whole => value.find(['"', '\'']),
        None => value.find([' ', '"', '\'', '\\', '&']),
    };
    let from = rest.len() - value.len();
    let length = end.unwrap_or(value.len());
    (length > 0).then_some((from, from + length))
}

/// The password in `user:password@host`.
fn url_password(rest: &str) -> Option<(usize, usize)> {
    let end = rest.find([' ', '/', '?', '#', '"', '\'']);
    let authority = &rest[..end.unwrap_or(rest.len())];
    let at = authority.rfind('@')?;
    let from = authority[..at].find(':')? + 1;
    (from < at).then_some((from, at))
}

/// Replaces the range `secret` finds in the text after each `marker`. The marker is looked for in
/// `haystack`: the text itself, or the text in lower case.
fn redact_after(
    text: &str,
    haystack: &str,
    marker: &str,
    secret: impl Fn(&str) -> Option<(usize, usize)>,
) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = haystack[text.len() - rest.len()..].find(marker) {
        let after = at + marker.len();
        match secret(&rest[after..]) {
            // The marker is the beginning of the secret itself.
            Some((0, end)) => {
                clean.push_str(&rest[..at]);
                clean.push_str(REDACTED);
                rest = &rest[after + end..];
            }
            Some((from, end)) => {
                clean.push_str(&rest[..after + from]);
                clean.push_str(REDACTED);
                rest = &rest[after + end..];
            }
            None => {
                clean.push_str(&rest[..after]);
                rest = &rest[after..];
            }
        }
    }
    clean + rest
}

/// Level and message of a cloudflared log line: `2027-01-01T10:00:00Z INF message`.
fn cloudflared_line(line: &str) -> Option<(LogLevel, &str)> {
    let (time, rest) = line.trim_start().split_once(' ')?;
    if !(time.ends_with('Z')
        && time.contains('T')
        && time.starts_with(|c: char| c.is_ascii_digit()))
    {
        return None;
    }
    let (level, message) = rest.split_once(' ').unwrap_or((rest, ""));
    let level = match level {
        "DBG" | "INF" => LogLevel::Info,
        "WRN" => LogLevel::Warning,
        "ERR" | "FTL" | "PNC" => LogLevel::Error,
        _ => return None,
    };
    Some((level, message.trim_end()))
}

fn plain_level(line: &str) -> LogLevel {
    let begins = |word: &str| {
        line.get(..word.len())
            .is_some_and(|l| l.eq_ignore_ascii_case(word))
    };
    if begins("error") {
        LogLevel::Error
    } else if begins("warning") {
        LogLevel::Warning
    } else {
        LogLevel::Info
    }
}

/// A line that may explain why a tool ended, from weak to strong evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Evidence {
    /// A logged error. cloudflared goes on after most of them.
    Logged,
    /// Said outside the log, on stderr.
    Said,
    /// The same, and it starts with "error". Hints on usage may follow it.
    Error,
}

#[derive(Debug, Default)]
pub struct Log {
    lines: VecDeque<TunnelLogLine>,
    count: u32,
    complaint: Option<(Evidence, String)>,
}

impl Log {
    /// `line` as it comes from [`read_lines`].
    pub fn push(&mut self, line: &str, source: Source, at: i64) {
        let logged = cloudflared_line(line);
        let (level, message) = logged.unwrap_or_else(|| (plain_level(line), line));
        let text: String = redact(message).chars().take(MAX_CHARS).collect();
        let evidence = match (logged.is_some(), level) {
            (true, LogLevel::Error) => Some(Evidence::Logged),
            (false, LogLevel::Error) => Some(Evidence::Error),
            (false, _) if source == Source::Stderr && !text.trim().is_empty() => {
                Some(Evidence::Said)
            }
            _ => None,
        };
        if let Some(evidence) = evidence {
            let known = self.complaint.as_ref().map(|(known, _)| *known);
            if evidence != Evidence::Said || known != Some(Evidence::Error) {
                self.complaint = Some((evidence, text.trim().to_string()));
            }
        }
        self.count = self.count.wrapping_add(1);
        self.lines.push_back(TunnelLogLine {
            number: self.count,
            at,
            level,
            text,
        });
        if self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
    }

    pub fn lines(&self) -> Vec<TunnelLogLine> {
        self.lines.iter().cloned().collect()
    }

    /// The line that best explains why the tool ended. Errors that were only logged don't count for
    /// a tool that ended in good order (`orderly`).
    pub fn complaint(&self, orderly: bool) -> Option<&str> {
        self.complaint
            .as_ref()
            .filter(|(evidence, _)| !orderly || *evidence != Evidence::Logged)
            .map(|(_, text)| text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        read_lines(bytes, |line| lines.push(line.to_string())).unwrap();
        lines
    }

    fn log(lines: &[&str]) -> Log {
        let mut log = Log::default();
        for line in lines {
            log.push(line, Source::Stderr, 7);
        }
        log
    }

    #[test]
    fn lines_lose_colours_titles_and_control_characters() {
        assert_eq!(
            read(b"\x1b[32mINF\x1b(B\x1b[m up\r\n\x1b]0;title\x07a\tb\x00\n\x1b]8;;x\x1b\\link\nlast"),
            ["INF up", "a b", "link", "last"]
        );
    }

    #[test]
    fn an_endless_line_is_cut_and_the_next_one_is_intact() {
        let mut bytes = vec![b'x'; 200_000];
        bytes.extend(b"\nnext\n");
        let lines = read(&bytes);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].len() as u64, MAX_LINE_BYTES);
        assert_eq!(lines[1], "next");
        assert_eq!(log(&[&lines[0]]).lines()[0].text.len(), MAX_CHARS);
    }

    #[test]
    fn keeps_the_last_lines_and_goes_on_counting() {
        let mut log = Log::default();
        for n in 1..=MAX_LINES + 20 {
            log.push(&format!("line {n}"), Source::Stdout, n as i64);
        }
        let lines = log.lines();
        assert_eq!(lines.len(), MAX_LINES);
        assert_eq!((lines[0].number, lines[0].text.as_str()), (21, "line 21"));
        assert_eq!(lines.last().unwrap().number as usize, MAX_LINES + 20);
    }

    #[test]
    fn credentials_never_reach_the_log() {
        for (line, kept) in [
            (
                "run --token abc.def --url x",
                "run --token [redacted] --url x",
            ),
            ("--token=\"abc\" x", "--token=\"[redacted]\" x"),
            ("TUNNEL_TOKEN=abc", "TUNNEL_TOKEN=[redacted]"),
            ("got eyJhIjoi-_x=, next", "got [redacted], next"),
            ("a:eyJ1.eyJ2.s eyJ3", "a:[redacted] [redacted]"),
            ("--token eyJhbGci", "--token [redacted]"),
            (concat!("key tskey-", "api-", "example"), "key [redacted]"),
            ("--token-file /a/b --token", "--token-file /a/b --token"),
            (
                "DB_PASSWORD=a1,b2 port=3000",
                "DB_PASSWORD=[redacted] port=3000",
            ),
            (
                r#"{"client_secret": "a b", "user": "x"}"#,
                r#"{"client_secret": "[redacted]", "user": "x"}"#,
            ),
            (
                r#"{\"password\":\"abc\",\"n\":1}"#,
                r#"{\"password\":\"[redacted]\",\"n\":1}"#,
            ),
            (
                "?api_key=abc&page=2 Api-Key: abc",
                "?api_key=[redacted]&page=2 Api-Key: [redacted]",
            ),
            (
                "SECRET_KEY_BASE=abc NPM_TOKEN=abc",
                "SECRET_KEY_BASE=[redacted] NPM_TOKEN=[redacted]",
            ),
            (
                "-H 'Authorization: Bearer abc' x",
                "-H 'Authorization: Bearer [redacted]' x",
            ),
            (
                "secret: abc İ password=x",
                "secret: [redacted] İ password=[redacted]",
            ),
            (
                "postgres://me:p:w@db:5432/app redis://:pw@cache",
                "postgres://me:[redacted]@db:5432/app redis://:[redacted]@cache",
            ),
            (
                "http://localhost:3000/@fs/a secret::Key password: ''",
                "http://localhost:3000/@fs/a secret::Key password: ''",
            ),
        ] {
            assert_eq!(log(&[line]).lines()[0].text, kept);
        }
        assert_eq!(
            log(&["2027-01-01T10:00:00Z ERR bad token --token abc"]).complaint(false),
            Some("bad token --token [redacted]")
        );
    }

    #[test]
    fn levels_come_from_the_tool_and_the_prefix_is_dropped() {
        let log = log(&[
            "2027-01-01T10:00:00Z INF Starting tunnel tunnelID=x",
            "2027-01-01T10:00:00Z WRN  Careful",
            "2027-01-01T10:00:00Z ERR Cannot determine default origin certificate path",
            "Error: no such flag",
            "2027-01-01 is a date",
        ]);
        let lines: Vec<_> = log.lines().into_iter().map(|l| (l.level, l.text)).collect();
        assert_eq!(
            lines,
            [
                (LogLevel::Info, "Starting tunnel tunnelID=x".to_string()),
                (LogLevel::Warning, " Careful".to_string()),
                (
                    LogLevel::Error,
                    "Cannot determine default origin certificate path".to_string()
                ),
                (LogLevel::Error, "Error: no such flag".to_string()),
                (LogLevel::Info, "2027-01-01 is a date".to_string()),
            ]
        );
    }

    #[test]
    fn the_complaint_is_the_line_that_explains_the_end() {
        let logged = "2027-01-01T10:00:00Z ERR Cannot determine default origin certificate path";
        let info = "2027-01-01T10:00:00Z INF Initiating graceful shutdown";
        assert_eq!(log(&[info]).complaint(false), None);
        let harmless = log(&[logged, info]);
        assert_eq!(
            harmless.complaint(false),
            Some("Cannot determine default origin certificate path")
        );
        assert_eq!(harmless.complaint(true), None);
        assert_eq!(
            log(&[logged, "listen tcp: address in use", ""]).complaint(true),
            Some("listen tcp: address in use")
        );
        assert_eq!(
            log(&[
                "error: listener already exists for port 443",
                "try `tailscale serve --help` for usage info"
            ])
            .complaint(false),
            Some("error: listener already exists for port 443")
        );
    }

    #[test]
    fn what_a_tool_prints_to_stdout_is_no_complaint() {
        let mut log = Log::default();
        log.push("Press Ctrl+C to exit.", Source::Stdout, 1);
        assert_eq!(log.complaint(false), None);
    }

    #[test]
    fn secrets_given_as_flags_or_under_any_name_of_a_token_are_removed() {
        for (line, clean) in [
            (
                "mysql --password hunter2 -u me",
                "mysql --password [redacted] -u me",
            ),
            ("tool --api-key 'abc' x", "tool --api-key '[redacted]' x"),
            ("tool --gh-token abc", "tool --gh-token [redacted]"),
            ("token: ghp_abc", "token: [redacted]"),
            (
                r#"{"accessToken":"abc","n":1}"#,
                r#"{"accessToken":"[redacted]","n":1}"#,
            ),
            ("Authorization: ApiKey abc def", "Authorization: [redacted]"),
            (
                r#"-H "Authorization: Digest a b" x"#,
                r#"-H "Authorization: [redacted]" x"#,
            ),
        ] {
            assert_eq!(redact(line), clean);
        }
        for harmless in [
            "--password-file /run/x",
            "--password --other",
            "max_tokens: 100 tokens=5",
            "Unexpected token '<'",
            "--- a --",
        ] {
            assert_eq!(redact(harmless), harmless);
        }
    }

    /// Looking at the rest of the line for each name took seconds for a line like this.
    #[test]
    fn a_line_of_nothing_but_names_is_done_at_once() {
        let line = "secret".repeat(40_000);
        let started = std::time::Instant::now();
        assert_eq!(redact(&line), line);
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
    }
}
