//! What LocalDeck changes in the user's Cloudflare account: a tunnel and its DNS record for one
//! address. Always through `cloudflared` and the certificate it got when the user signed in.

use super::output::message;
use crate::error::{AppError, AppResult};
use crate::platform::{tool_output, ToolOutput};
use crate::services::tunnels::log::{plain_text, redact};
use serde::Deserialize;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// cloudflared itself gives Cloudflare 15 seconds per request, and some commands make several.
const TIMEOUT: Duration = Duration::from_secs(40);
const MAX_REASON_CHARS: usize = 300;
/// A flag can also be given in the environment. This one would replace a record of the user's.
const NEVER_OVERWRITE: (&str, &str) = ("TUNNEL_FORCE_PROVISIONING_DNS", "false");

/// The certificate `cloudflared tunnel login` leaves in `dir`. Only whether it is there matters, so
/// it is never read. Like cloudflared, this takes an empty one for none.
pub fn certificate(dir: &Path) -> Option<PathBuf> {
    let path = dir.join("cert.pem");
    let there = path
        .metadata()
        .is_ok_and(|file| file.is_file() && file.len() > 0);
    there.then_some(path)
}

pub struct Account<'a> {
    pub program: &'a Path,
    pub certificate: &'a Path,
}

/// What became of a DNS record.
#[derive(Debug, PartialEq, Eq)]
pub enum Routed {
    /// The record's whole name; cloudflared writes only into the domain it is signed in for.
    To { name: String, new: bool },
    /// There is one that leads somewhere else.
    Taken { name: Option<String> },
    /// One sentence.
    Refused(String),
}

#[derive(Debug, Deserialize)]
pub struct AccountTunnel {
    pub id: String,
    pub name: String,
    /// The year 1 for a tunnel that exists.
    #[serde(default)]
    deleted_at: String,
    pub connections: Option<Vec<AccountConnection>>,
}

#[derive(Debug, Deserialize)]
pub struct AccountConnection {
    /// Lost a moment ago.
    #[serde(default)]
    pub is_pending_reconnect: bool,
}

impl AccountTunnel {
    pub fn is_deleted(&self) -> bool {
        !self.deleted_at.is_empty() && !self.deleted_at.starts_with("0001-")
    }
}

impl Account<'_> {
    /// Every tunnel of the account. The deleted ones tell a leftover credentials file from one of
    /// another account.
    pub fn list(&self) -> AppResult<Vec<AccountTunnel>> {
        let output = self.run(&["list", "--show-deleted", "--output", "json"])?;
        if !output.success {
            return Err(AppError::ToolUnavailable(reason(&output)));
        }
        parse_list(&output.stdout).ok_or_else(unreadable)
    }

    /// Returns the new tunnel's UUID. cloudflared keeps its credentials next to the certificate.
    pub fn create(&self, name: &str) -> AppResult<String> {
        let output = self.run(&["create", "--output", "json", name])?;
        if !output.success {
            return Err(AppError::ToolUnavailable(reason(&output)));
        }
        created_id(&output.stdout).ok_or_else(unreadable)
    }

    /// Makes a DNS record that leads to the tunnel. An error means it is not known whether there is
    /// one now; asking again is fine then.
    pub fn route(&self, tunnel_id: &str, host_name: &str) -> AppResult<Routed> {
        let output = self.run(&["route", "dns", tunnel_id, host_name])?;
        routed(&output).ok_or_else(|| match output.success {
            true => unreadable(),
            false => AppError::ToolUnavailable(reason(&output)),
        })
    }

    pub fn delete(&self, tunnel_id: &str) -> AppResult<()> {
        let output = self.run(&["delete", tunnel_id])?;
        match output.success {
            true => Ok(()),
            false => Err(AppError::ToolUnavailable(reason(&output))),
        }
    }

    fn run(&self, command: &[&str]) -> AppResult<ToolOutput> {
        let mut args: Vec<OsString> = vec![
            "tunnel".into(),
            "--config".into(),
            "/dev/null".into(),
            "--origincert".into(),
            self.certificate.into(),
        ];
        args.extend(command.iter().map(OsString::from));
        tool_output(self.program, &args, &[NEVER_OVERWRITE], TIMEOUT)
    }
}

fn unreadable() -> AppError {
    AppError::ToolUnavailable("`cloudflared` gave an answer LocalDeck can't read".to_string())
}

/// A warning may come before the list; no tunnels at all is `null`.
pub(super) fn parse_list(output: &str) -> Option<Vec<AccountTunnel>> {
    json_after_warnings::<Option<Vec<AccountTunnel>>>(output, &["[", "null"])
        .map(Option::unwrap_or_default)
}

/// The answer also has the tunnel's token, which is left where it is.
fn created_id(output: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Created {
        id: String,
    }
    super::discovery::uuid(&json_after_warnings::<Created>(output, &["{"])?.id)
}

fn json_after_warnings<'a, T: Deserialize<'a>>(output: &'a str, starts: &[&str]) -> Option<T> {
    let mut rest = output;
    while !rest.is_empty() {
        if starts.iter().any(|start| rest.starts_with(start)) {
            if let Ok(value) = serde_json::from_str(rest) {
                return Some(value);
            }
        }
        rest = rest.split_once('\n')?.1;
    }
    None
}

/// The words are those of `SuccessSummary` in cloudflared's `cfapi/hostname.go` and of Cloudflare's
/// own answer behind `Failed to add route`.
fn routed(output: &ToolOutput) -> Option<Routed> {
    let mut lines = output.stderr.lines().chain(output.stdout.lines());
    if output.success {
        return lines.filter_map(message).find_map(|text| {
            let (name, new) = match text.strip_prefix("Added CNAME ") {
                Some(rest) => (rest.split_once(" which will route to this tunnel")?.0, true),
                None => {
                    let known = text.split_once(" is already configured to route to your tunnel");
                    let updated = || text.split_once(" updated to route to your tunnel");
                    (known.or_else(updated)?.0, false)
                }
            };
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            super::command::is_domain(&name).then_some(Routed::To { name, new })
        });
    }
    let refusal = lines.find(|line| line.contains("Failed to add route"))?;
    if !refusal.contains("already exists") {
        return Some(Routed::Refused(reason(output)));
    }
    let name = refusal
        .split_once("Failed to create record ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .map(|name| name.trim_end_matches('.').to_ascii_lowercase())
        .filter(|name| super::command::is_domain(name));
    Some(Routed::Taken { name })
}

/// Why a command failed, in one sentence.
fn reason(output: &ToolOutput) -> String {
    let all = format!("{}\n{}", output.stderr, output.stdout);
    let says = |texts: &[&str]| texts.iter().any(|text| all.contains(text));
    if all.to_ascii_lowercase().contains("unauthorized")
        || says(&["Authentication error", "code: 9109"])
    {
        return "Cloudflare no longer accepts this sign-in. Move `~/.cloudflared/cert.pem` to a safe place, then refresh and sign in again."
            .to_string();
    }
    if says(&["REST request failed"]) {
        return "Cloudflare could not be reached.".to_string();
    }
    // Its own log lines have a date in front; what ended it has none.
    let line = all
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && message(line).is_none());
    match line {
        Some(line) => {
            let line: String = redact(&plain_text(line))
                .chars()
                .take(MAX_REASON_CHARS)
                .collect();
            format!("Cloudflare refused: {line}")
        }
        None => "Cloudflare refused without a reason.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";

    fn said(stderr: &str) -> ToolOutput {
        ToolOutput {
            success: true,
            stdout: String::new(),
            stderr: stderr.into(),
        }
    }

    fn failed(stderr: &str) -> ToolOutput {
        ToolOutput {
            success: false,
            ..said(stderr)
        }
    }

    #[test]
    fn a_new_tunnel_is_known_by_its_id() {
        let answer = format!(
            "Your version is outdated {{see the notes}}\n{{\n  \"id\": \"{}\",\n  \"name\": \"x\",\n  \"token\": \"eyJh\"\n}}\n",
            ID.to_uppercase()
        );
        assert_eq!(created_id(&answer).as_deref(), Some(ID));
        for other in ["", "{}", r#"{"id":"--force"}"#, "Created tunnel x"] {
            assert_eq!(created_id(other), None, "{other}");
        }
    }

    #[test]
    fn the_record_that_was_made_is_told_by_its_whole_name() {
        let to = |name: &str, new| {
            Some(Routed::To {
                name: name.into(),
                new,
            })
        };
        for (text, expected) in [
            (
                "Added CNAME app.example.com which will route to this tunnel",
                to("app.example.com", true),
            ),
            (
                "Added CNAME App.example.com.other.dev which will route to this tunnel",
                to("app.example.com.other.dev", true),
            ),
            (
                "app.example.com is already configured to route to your tunnel",
                to("app.example.com", false),
            ),
            ("Something new", None),
            ("Added CNAME  which will route to this tunnel", None),
        ] {
            let line = format!("2027-01-01T10:00:00Z INF {text} tunnelID={ID}\n");
            assert_eq!(routed(&said(&line)), expected, "{text}");
        }
    }

    #[test]
    fn a_record_of_someone_else_is_told_from_other_failures() {
        let taken = "Failed to add route: code: 1003, reason: Failed to create record app.example.com with err An A, AAAA, or CNAME record with that host already exists.\n";
        let name = Some("app.example.com".to_string());
        assert_eq!(routed(&failed(taken)), Some(Routed::Taken { name }));

        let denied = "Failed to add route: code: 10000, reason: Authentication error\n";
        let Some(Routed::Refused(reason)) = routed(&failed(denied)) else {
            panic!("the record was not made");
        };
        assert!(reason.contains("sign in again"), "{reason}");

        let lost = r#"REST request failed: Put "https://api.cloudflare.com/…/routes": EOF"#;
        assert_eq!(routed(&failed(lost)), None, "it may have been made");
    }

    #[test]
    fn a_failure_is_one_sentence() {
        for (stderr, expected) in [
            (
                "2027-01-01T10:00:00Z WRN Your version is outdated\nfailed to create tunnel: Create Tunnel API call failed: tunnel with name already exists\n",
                "Cloudflare refused: failed to create tunnel: Create Tunnel API call failed: tunnel with name already exists",
            ),
            ("", "Cloudflare refused without a reason."),
            (
                "REST request failed: dial tcp: lookup api.cloudflare.com: no such host",
                "Cloudflare could not be reached.",
            ),
        ] {
            assert_eq!(reason(&failed(stderr)), expected);
        }
    }

    #[test]
    fn reads_an_empty_account_and_refuses_other_output() {
        assert_eq!(parse_list("null\n").map(|l| l.len()), Some(0));
        assert_eq!(parse_list("warning\n[]\n").map(|l| l.len()), Some(0));
        assert!(parse_list("No tunnels were found").is_none());
        assert!(parse_list("").is_none());
    }
}
