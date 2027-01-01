//! How the system's `ssh` is called, and what its failures mean.

use crate::error::{AppError, AppResult};
use crate::platform::ToolOutput;
use std::ffi::OsString;
use std::path::Path;

const MAX_TARGET: usize = 255;
const MAX_REASON: usize = 200;

/// Nobody is there to answer a question, so `ssh` must not ask one. Forwards, remote commands and
/// shared connections from the user's config are for terminals: one left behind would keep the
/// output open.
///
/// With `ControlPersist` from the config, a shared connection would leave LocalDeck's child for the
/// background. It and the ports open through it would outlive LocalDeck.
const OPTIONS: [&str; 12] = [
    "-T",
    "-oBatchMode=yes",
    "-oStrictHostKeyChecking=yes",
    "-oConnectTimeout=10",
    "-oClearAllForwardings=yes",
    "-oControlPersist=no",
    "-oForwardAgent=no",
    "-oForwardX11=no",
    "-oPermitLocalCommand=no",
    "-oRemoteCommand=none",
    "-oServerAliveInterval=5",
    "-oServerAliveCountMax=3",
];

/// Which connection a call uses.
#[derive(Debug, Clone, Copy)]
pub enum Via<'a> {
    /// One of its own.
    Own,
    /// The shared one behind this socket. `ssh` makes one of its own if that is gone.
    Shared(&'a Path),
    /// Opens the shared one.
    Share(&'a Path),
}

/// `command` is run by the login shell, so it holds no input: that goes through stdin.
pub fn arguments(target: &str, via: Via, command: &str) -> Vec<OsString> {
    let mut args: Vec<OsString> = OPTIONS.map(OsString::from).into();
    let mut path = OsString::from("-oControlPath=");
    let master = match via {
        Via::Own => {
            path.push("none");
            "no"
        }
        Via::Shared(socket) => {
            path.push(socket);
            "no"
        }
        Via::Share(socket) => {
            path.push(socket);
            "yes"
        }
    };
    args.push(format!("-oControlMaster={master}").into());
    args.push(path);
    args.extend(["--".into(), target.into(), command.into()]);
    args
}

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

/// Callers that wait for the same answer share it, which `AppError` can't be.
impl From<AppError> for Failure {
    fn from(err: AppError) -> Self {
        match err {
            AppError::RemoteUnavailable {
                message,
                fix_command,
            } => Self {
                message,
                fix_command,
            },
            err => Self::new(err.to_string()),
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

pub fn no_answer(target: &str) -> Failure {
    Failure::fixed_by_connecting("The server did not answer in time.", target)
}

/// Why `ssh` ended without having run the script.
pub fn failure(output: &ToolOutput, target: &str) -> Failure {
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
    fn the_target_comes_after_the_options_and_the_connection_is_named() {
        let socket = Path::new("/tmp/x/1");
        for (via, path, master) in [
            (Via::Own, "-oControlPath=none", "-oControlMaster=no"),
            (
                Via::Shared(socket),
                "-oControlPath=/tmp/x/1",
                "-oControlMaster=no",
            ),
            (
                Via::Share(socket),
                "-oControlPath=/tmp/x/1",
                "-oControlMaster=yes",
            ),
        ] {
            let args = arguments("web", via, "true");
            let at = args.iter().position(|arg| arg == "--").unwrap();
            assert_eq!(args[at + 1..], ["web", "true"]);
            for option in [
                path,
                master,
                "-oBatchMode=yes",
                "-oStrictHostKeyChecking=yes",
                "-oForwardAgent=no",
                "-oControlPersist=no",
            ] {
                assert!(args[..at].iter().any(|arg| arg == option), "{option}");
            }
        }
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
}
