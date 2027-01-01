//! Running the script on a server with the system's `ssh`.

use super::probe::{self, Facts};
use crate::error::{AppError, AppResult};
use crate::platform::{tool_output, ToolOutput};
use std::ffi::OsString;
use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::time::Duration;

const SCRIPT: &str = include_str!("probe.sh");
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_TARGET: usize = 255;
const MAX_REASON: usize = 200;

/// Nobody is there to answer a question, so `ssh` must not ask one. Forwards, remote commands and
/// shared connections from the user's config are for terminals: one left behind would keep the
/// output open.
const OPTIONS: [&str; 12] = [
    "-T",
    "-oBatchMode=yes",
    "-oConnectTimeout=10",
    "-oControlMaster=no",
    "-oClearAllForwardings=yes",
    "-oForwardAgent=no",
    "-oForwardX11=no",
    "-oPermitLocalCommand=no",
    "-oRemoteCommand=none",
    "-oServerAliveInterval=5",
    "-oServerAliveCountMax=3",
    "--",
];

/// Why a server couldn't be read, in a form that callers waiting for the same answer can share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub fix_command: Option<String>,
}

impl Failure {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            fix_command: None,
        }
    }

    fn fixed_by_connecting(message: &str, target: &str) -> Self {
        Self {
            message: message.into(),
            fix_command: Some(format!("ssh {target}")),
        }
    }
}

impl From<Failure> for AppError {
    fn from(failure: Failure) -> Self {
        Self::RemoteUnavailable {
            message: failure.message,
            fix_command: failure.fix_command,
        }
    }
}

/// An alias from the SSH config or `user@host`. Nothing that `ssh` could take for an option or that
/// needs quoting in the command shown to the user.
pub fn checked_target(target: &str) -> AppResult<&str> {
    let target = target.trim();
    let allowed = |c: char| c.is_alphanumeric() || "._-@:%[]+".contains(c);
    if target.is_empty() || target.len() > MAX_TARGET {
        return Err(AppError::InvalidInput(
            "Enter a host from your SSH config or user@host".into(),
        ));
    }
    if target.starts_with('-') || !target.chars().all(allowed) {
        return Err(AppError::InvalidInput(format!(
            "`{target}` is not a host from your SSH config or user@host"
        )));
    }
    Ok(target)
}

/// What the script begins each section with is different every time. Otherwise a text on the server,
/// such as the label of a container, could pass for a section.
fn new_mark() -> String {
    format!("{:016x}", RandomState::new().hash_one(()))
}

fn arguments(target: &str, mark: &str) -> Vec<OsString> {
    // The login shell passes a single-quoted text on as it is. Only csh and tcsh allow no line break
    // in it. Sending the script encoded would work there too, but look like an attack in the
    // server's logs.
    let script = format!("sh -c '{SCRIPT}' localdeck {mark}");
    let mut args: Vec<OsString> = OPTIONS.map(OsString::from).into();
    args.extend([target.into(), script.into()]);
    args
}

/// What the script finds on `target`.
pub fn read(ssh: Option<&Path>, target: &str) -> Result<Facts, Failure> {
    let ssh = ssh.ok_or_else(|| Failure::new("The `ssh` command was not found."))?;
    let mark = new_mark();
    match tool_output(ssh, &arguments(target, &mark), &[], TIMEOUT) {
        // Without it, the script never ran.
        Ok(output) if output.stdout.contains(&format!("@@ld-{mark} system")) => {
            probe::parse(&output.stdout, &mark)
        }
        Ok(output) => Err(failure(&output, target)),
        Err(AppError::ToolUnavailable(_)) => Err(Failure::fixed_by_connecting(
            "The server did not answer in time.",
            target,
        )),
        Err(err) => Err(Failure::new(err.to_string())),
    }
}

fn failure(output: &ToolOutput, target: &str) -> Failure {
    let stderr = &output.stderr;
    let says = |text: &str| stderr.contains(text);
    if says("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        // Removing the old key could be just what an attacker hopes for, so no command here.
        return Failure::new(
            "The server's host key has changed. Find out why before you connect again.",
        );
    }
    if says("Host key verification failed") {
        return Failure::fixed_by_connecting(
            "This computer doesn't know the server yet. Connect once in a terminal and check its key.",
            target,
        );
    }
    if says("Permission denied") || says("Too many authentication failures") {
        return Failure::fixed_by_connecting(
            "The server refused the login. LocalDeck needs a key that works without a password prompt.",
            target,
        );
    }
    if says("Could not resolve hostname") {
        return Failure::new("There is no server with this name.");
    }
    if says("Unmatched '") {
        return Failure::new(
            "LocalDeck can't read a server whose login shell is csh or tcsh. Use an account with another shell.",
        );
    }
    if says("Connection refused") {
        return Failure::new("The server refuses SSH connections.");
    }
    if ["timed out", "No route to host", "Network is unreachable"]
        .iter()
        .any(|text| says(text))
    {
        return Failure::new("The server can't be reached. Is it on, and is your VPN connected?");
    }
    let reason: String = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_REASON)
        .collect();
    Failure::fixed_by_connecting(
        &if reason.is_empty() {
            "The server could not run LocalDeck's script.".to_string()
        } else {
            format!("SSH reported: {reason}")
        },
        target,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_can_never_be_an_option_or_need_quoting() {
        for good in [
            "web",
            "agent@10.0.0.1",
            "deploy@web-1.example.com",
            "root@[fd7a::1]",
            "me@fe80::1%en0",
            " web ",
        ] {
            assert_eq!(checked_target(good).unwrap(), good.trim());
        }
        let long = "a".repeat(256);
        for bad in [
            "",
            "  ",
            "-oProxyCommand=touch /tmp/x",
            "-v",
            "a b",
            "a;b",
            "a'b",
            "$(x)",
            "a\nb",
            "a/b",
            &long,
        ] {
            assert!(checked_target(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_script_reaches_the_server_as_one_argument_after_the_options() {
        assert!(!SCRIPT.contains('\''), "it is sent in single quotes");
        let args = arguments("web", "1f");
        let at = args.iter().position(|arg| arg == "--").unwrap();
        assert_eq!(args[at + 1], "web");
        assert_eq!(args.len(), at + 3);
        assert!(args[at + 2].to_str().unwrap().ends_with("' localdeck 1f"));
        assert_ne!(new_mark(), new_mark());
    }

    #[test]
    fn failures_are_told_apart() {
        let says = |stderr: &str| {
            failure(
                &ToolOutput {
                    success: false,
                    stdout: String::new(),
                    stderr: stderr.into(),
                },
                "web",
            )
        };
        let connect = Some("ssh web".to_string());
        for (stderr, message, fix) in [
            ("Host key verification failed.\n", "doesn't know", &connect),
            (
                "agent@100.0.0.1: Permission denied (publickey).\n",
                "refused the login",
                &connect,
            ),
            (
                "ssh: Could not resolve hostname x: nodename nor servname provided, or not known\n",
                "no server with this name",
                &None,
            ),
            (
                "ssh: connect to host 100.0.0.1 port 22: Operation timed out\n",
                "can't be reached",
                &None,
            ),
            (
                "ssh: connect to host 100.0.0.1 port 22: Connection refused\n",
                "refuses SSH",
                &None,
            ),
            (
                "@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @\nHost key verification failed.\n",
                "has changed",
                &None,
            ),
            ("Unmatched '\''.\n", "csh or tcsh", &None),
            ("warning\n\u{1b}[31mkex error\n\n", "SSH reported: [31mkex error", &connect),
            ("", "could not run", &connect),
        ] {
            let failure = says(stderr);
            assert!(failure.message.contains(message), "{failure:?}");
            assert_eq!(&failure.fix_command, fix, "{stderr}");
        }
    }

    /// An earlier script never ended on a folder it was not allowed to read.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_real_script_ends_and_can_be_read() {
        let output = tool_output(
            Path::new("/bin/sh"),
            &["-c".into(), SCRIPT.into(), "localdeck".into(), "1f".into()],
            &[],
            TIMEOUT,
        )
        .unwrap();
        let facts = probe::parse(&output.stdout, "1f").unwrap();
        assert!(facts.processes.contains_key(&std::process::id()));
    }
}
