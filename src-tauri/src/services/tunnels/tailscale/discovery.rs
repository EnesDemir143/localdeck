//! Whether Tailscale can share anything right now, and what it already serves.

use super::serve_config::ServeConfig;
use super::ENV;
use crate::error::AppResult;
use crate::models::{Platform, SignIn, ToolState, TunnelTool};
use crate::platform::{tool_output, ToolOutput};
use crate::services::tunnels::types::{TailscaleFacts, ToolPaths};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);

/// The part of `tailscale status --json` that matters: `Status` in `ipn/ipnstate/ipnstate.go`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Status {
    version: String,
    backend_state: String,
}

/// Blocking; talks to the local daemon only.
///
/// Entries are only read while Tailscale runs: until then none of them can be reached.
pub fn discover(paths: &ToolPaths) -> TailscaleFacts {
    let Some(program) = &paths.tailscale else {
        return without_entries(missing(Platform::current()));
    };
    let mut tool = tool(ask(program, &["status", "--json", "--peers=false"]));
    if tool.sign_in == SignIn::Possible && !may_change(program) {
        tool.sign_in = SignIn::NotNeeded;
    }
    if tool.state != ToolState::Ready {
        return without_entries(tool);
    }
    let config = answer(ask(program, &["serve", "status", "--json"])).and_then(|json| {
        serde_json::from_str::<ServeConfig>(&json)
            .map_err(|err| format!("Tailscale's Serve settings could not be read: {err}"))
    });
    match config {
        Ok(config) => TailscaleFacts {
            tool,
            entries: config.entries(),
            used_ports: config.used_ports(),
        },
        // Without them a share could end up on a port that is taken or already public.
        Err(message) => without_entries(not_ready(tool.version, message, None)),
    }
}

/// Whether `tailscale up` works without `sudo`. On Linux the daemon takes changes only from root and
/// from one user it was told about; on macOS from whoever uses the Mac.
fn may_change(program: &Path) -> bool {
    if Platform::current() != Platform::Linux {
        return true;
    }
    let user = std::env::var("USER").unwrap_or_default();
    answer(ask(program, &["debug", "prefs"])).is_ok_and(|prefs| is_operator(&user, &prefs))
}

fn is_operator(user: &str, prefs: &str) -> bool {
    /// Part of `Prefs` in Tailscale's `ipn/prefs.go`; left out when there is none.
    #[derive(Deserialize)]
    struct Prefs {
        #[serde(rename = "OperatorUser", default)]
        operator: String,
    }
    let operator = serde_json::from_str::<Prefs>(prefs).map(|prefs| prefs.operator);
    user == "root" || !user.is_empty() && operator.is_ok_and(|operator| operator == user)
}

fn without_entries(tool: TunnelTool) -> TailscaleFacts {
    TailscaleFacts {
        tool,
        ..TailscaleFacts::default()
    }
}

fn ask(program: &Path, args: &[&str]) -> AppResult<ToolOutput> {
    let args: Vec<_> = args.iter().map(Into::into).collect();
    tool_output(program, &args, &[ENV], TIMEOUT)
}

/// What the tool printed, or one sentence about why there is nothing.
fn answer(output: AppResult<ToolOutput>) -> Result<String, String> {
    let output = output.map_err(|err| err.to_string())?;
    if output.success {
        return Ok(output.stdout);
    }
    // A client and a daemon of different versions put a warning in front of everything.
    let reason = output
        .stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("Warning:"));
    Err(match reason {
        // The same words with "which appears to be running as" mean that it does run.
        Some(line)
            if line.starts_with("failed to connect to local")
                && !line.contains("appears to be running as") =>
        {
            "Tailscale isn't running.".to_string()
        }
        Some(line) => format!("Tailscale reported an error: {line}"),
        None => "Tailscale gave no answer.".to_string(),
    })
}

fn missing(platform: Platform) -> TunnelTool {
    TunnelTool {
        state: ToolState::Missing,
        version: None,
        message: Some("The `tailscale` command was not found.".to_string()),
        fix_command: (platform == Platform::Macos)
            .then(|| "brew install --cask tailscale-app".to_string()),
        ..TunnelTool::default()
    }
}

fn not_ready(version: Option<String>, message: String, fix_command: Option<&str>) -> TunnelTool {
    TunnelTool {
        state: ToolState::NotReady,
        version,
        message: Some(message),
        fix_command: fix_command.map(str::to_string),
        ..TunnelTool::default()
    }
}

/// Reads the answer to `tailscale status --json`.
pub fn tool(output: AppResult<ToolOutput>) -> TunnelTool {
    let status = answer(output).and_then(|json| {
        serde_json::from_str::<Status>(&json)
            .map_err(|err| format!("Tailscale's status could not be read: {err}"))
    });
    let status = match status {
        Ok(status) => status,
        Err(message) => return not_ready(None, message, None),
    };
    // `1.106.7-t6e0a772fa-gf98ee0bfd`: the rest names commits.
    let version = status.version.split('-').next().map(str::to_string);
    let (message, fix_command) = match status.backend_state.as_str() {
        "Running" => {
            return TunnelTool {
                state: ToolState::Ready,
                version,
                message: None,
                fix_command: None,
                ..TunnelTool::default()
            }
        }
        "Stopped" => ("Tailscale is switched off.", Some("tailscale up")),
        "NeedsLogin" => ("Tailscale is signed out.", Some("tailscale login")),
        "NeedsMachineAuth" => (
            "An admin of your tailnet has to approve this device first.",
            None,
        ),
        "InUseOtherUser" => ("Another user of this computer is using Tailscale.", None),
        "Starting" | "NoState" => ("Tailscale is still starting.", None),
        other => {
            let message = format!("Tailscale isn't ready (state: {other}).");
            return not_ready(version, message, None);
        }
    };
    TunnelTool {
        // The states with a command are those the command ends.
        sign_in: match fix_command {
            Some(_) => SignIn::Possible,
            None => SignIn::NotNeeded,
        },
        ..not_ready(version, message.to_string(), fix_command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use std::os::unix::fs::PermissionsExt;

    fn printed(json: &str) -> AppResult<ToolOutput> {
        Ok(ToolOutput {
            success: true,
            stdout: json.into(),
            stderr: String::new(),
        })
    }

    fn failed(stderr: &str) -> AppResult<ToolOutput> {
        Ok(ToolOutput {
            success: false,
            stdout: String::new(),
            stderr: stderr.into(),
        })
    }

    #[test]
    fn every_backend_state_but_running_says_what_to_do() {
        for (state, expected, fix) in [
            ("Running", ToolState::Ready, None),
            ("Stopped", ToolState::NotReady, Some("tailscale up")),
            ("NeedsLogin", ToolState::NotReady, Some("tailscale login")),
            ("NeedsMachineAuth", ToolState::NotReady, None),
            ("InUseOtherUser", ToolState::NotReady, None),
            ("Starting", ToolState::NotReady, None),
            ("NoState", ToolState::NotReady, None),
            ("SomethingNew", ToolState::NotReady, None),
        ] {
            let tool = tool(printed(&format!(
                r#"{{"Version":"1.106.7-t6e0a772fa-gf98ee0bfd","BackendState":"{state}",
                    "AuthURL":"","Self":{{"HostName":"mac"}},"Health":["Tailscale is stopped."]}}"#
            )));
            assert_eq!(tool.state, expected, "{state}");
            assert_eq!(tool.fix_command.as_deref(), fix, "{state}");
            assert_eq!(
                tool.message.is_none(),
                expected == ToolState::Ready,
                "{state}"
            );
            assert_eq!(tool.version.as_deref(), Some("1.106.7"));
            let possible = matches!(state, "Stopped" | "NeedsLogin");
            assert_eq!(tool.sign_in == SignIn::Possible, possible, "{state}");
        }
    }

    #[test]
    fn on_linux_only_the_operator_can_sign_in() {
        let prefs = r#"{"ControlURL":"x","OperatorUser":"ann","NoSNAT":true}"#;
        assert!(is_operator("ann", prefs));
        assert!(is_operator("root", "{}"));
        assert!(!is_operator("bob", prefs));
        assert!(!is_operator("bob", r#"{"ControlURL":"x"}"#));
        assert!(!is_operator("", r#"{"OperatorUser":""}"#));
        assert!(!is_operator("ann", "Access denied"));
    }

    #[test]
    fn tells_a_daemon_that_is_not_running_from_one_that_refuses() {
        let message = |output| tool(output).message.unwrap();
        for stderr in [
            "failed to connect to local Tailscale service; is Tailscale running?\n",
            "failed to connect to local tailscaled; it doesn't appear to be running (sudo systemctl start tailscaled ?)\n",
        ] {
            assert_eq!(message(failed(stderr)), "Tailscale isn't running.");
        }
        assert_eq!(
            message(failed(
                "Warning: client version \"1.2\" != tailscaled server version \"1.1\"\n\
                 failed to connect to local tailscaled (which appears to be running as tailscaled, pid 7). Got error: EOF\n"
            )),
            "Tailscale reported an error: failed to connect to local tailscaled (which appears to be running as tailscaled, pid 7). Got error: EOF"
        );
        assert_eq!(
            message(Err(AppError::ToolUnavailable(
                "`tailscale` did not answer in time".into()
            ))),
            "`tailscale` did not answer in time"
        );
    }

    #[test]
    fn only_suggests_homebrew_where_it_has_the_app() {
        assert!(missing(Platform::Macos).fix_command.is_some());
        assert_eq!(missing(Platform::Linux).fix_command, None);
    }

    /// Runs `discover` with a shell script in place of `tailscale`.
    fn discover_with(script: &str) -> TailscaleFacts {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("tailscale");
        std::fs::write(&program, format!("#!/bin/sh\n{script}")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        discover(&ToolPaths {
            tailscale: Some(program),
            ..ToolPaths::default()
        })
    }

    #[test]
    fn reads_the_serve_settings_of_a_running_tailscale() {
        let facts = discover_with(
            r#"case "$TAILSCALE_BE_CLI $*" in
"1 status --json --peers=false") echo '{"Version":"1.106.7","BackendState":"Running"}' ;;
"1 serve status --json") echo '{"TCP":{"443":{"HTTPS":true}},"Web":{"mac.tail1234.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3000"}}}}}' ;;
*) exit 2 ;;
esac"#,
        );
        assert_eq!(facts.tool.state, ToolState::Ready);
        assert_eq!(facts.entries[0].route.url, "https://mac.tail1234.ts.net/");
        assert_eq!(facts.used_ports, [443]);
    }

    #[test]
    fn is_not_ready_when_the_used_ports_are_unknown() {
        let facts = discover_with(
            r#"case "$1" in
status) echo '{"Version":"1.106.7","BackendState":"Running"}' ;;
*) echo 'getting serve config: Access denied: serve config denied' >&2; exit 1 ;;
esac"#,
        );
        assert_eq!(facts.tool.state, ToolState::NotReady);
        assert_eq!(
            facts.tool.message.as_deref(),
            Some("Tailscale reported an error: getting serve config: Access denied: serve config denied")
        );
    }
}
