//! What LocalDeck runs, and the check of what the user typed into it.

use crate::error::{AppError, AppResult};
use crate::services::tunnels::{service, types::ToolCommand};
use std::ffi::OsString;
use std::path::Path;

/// The first version with `--allowed-mail`.
const INVITES_SINCE: [u32; 3] = [2026, 9, 2];
/// cloudflared's own limits.
const MAX_RULES: usize = 100;
const MAX_RULE_BYTES: usize = 320;

/// `cloudflared` arguments for a quick tunnel to `origin` (`http://localhost:3000`).
pub fn quick_command(
    program: &Path,
    origin: &str,
    allowed_emails: &[String],
    local_host_header: bool,
) -> ToolCommand {
    // The user's config could publish another service than the chosen one.
    let mut args = tunnel_args(false);
    let host = service::origin(origin).and_then(|origin| origin.split_once("://"));
    if let Some((_, host)) = host.filter(|_| local_host_header) {
        args.extend(["--http-host-header".into(), host.into()]);
    }
    for rule in allowed_emails {
        args.extend(["--allowed-mail".into(), rule.into()]);
    }
    args.extend(["--url".into(), origin.into()]);
    tool(program, args)
}

pub fn named_command(program: &Path, tunnel_id: &str, in_local_config: bool) -> ToolCommand {
    let mut args = tunnel_args(in_local_config);
    args.extend(["run".into(), tunnel_id.into()]);
    tool(program, args)
}

fn tunnel_args(use_local_config: bool) -> Vec<OsString> {
    let mut args = vec!["tunnel"];
    if !use_local_config {
        args.extend(["--config", "/dev/null"]);
    }
    args.extend(["--no-autoupdate", "--metrics", "127.0.0.1:0"]);
    args.into_iter().map(OsString::from).collect()
}

fn tool(program: &Path, args: Vec<OsString>) -> ToolCommand {
    ToolCommand {
        program: program.to_path_buf(),
        args,
        env: Vec::new(),
        input: None,
    }
}

/// Checks addresses and `*@domain` rules; trims, drops blanks and duplicates.
pub fn clean_emails(emails: &[String]) -> AppResult<Vec<String>> {
    let mut clean: Vec<String> = Vec::new();
    for email in emails {
        // cloudflared compares in lower case too.
        let rule = email.trim().to_lowercase();
        if rule.is_empty() || clean.contains(&rule) {
            continue;
        }
        if !is_rule(&rule) {
            return Err(AppError::InvalidInput(format!(
                "`{}` is not an email address. Use name@example.com, or *@example.com for everyone there.",
                email.trim()
            )));
        }
        clean.push(rule);
    }
    if clean.len() > MAX_RULES {
        return Err(AppError::InvalidInput(format!(
            "A tunnel can have at most {MAX_RULES} invited addresses"
        )));
    }
    Ok(clean)
}

/// Stricter than the mail standards: cloudflared splits at commas, and a leading `-` would be a flag.
fn is_rule(rule: &str) -> bool {
    let Some((name, domain)) = rule.split_once('@') else {
        return false;
    };
    let name_ok = name == "*"
        || (!name.starts_with('-')
            && name.split('.').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'+-/=?^_`{|}~".contains(&b))
            }));
    let domain_ok = domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
    rule.len() <= MAX_RULE_BYTES && name_ok && domain_ok
}

/// Whether this version can limit a quick tunnel to invited emails.
pub fn supports_invites(version: Option<&str>) -> bool {
    version
        .and_then(|version| {
            version
                .split('.')
                .map(|part| part.parse().ok())
                .collect::<Option<Vec<u32>>>()
        })
        .is_some_and(|version| version.len() == 3 && version[..] >= INVITES_SINCE[..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(command: &ToolCommand) -> Vec<&str> {
        command.args.iter().map(|a| a.to_str().unwrap()).collect()
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn a_quick_tunnel_ignores_the_users_config() {
        let command = quick_command(
            Path::new("/bin/cloudflared"),
            "http://localhost:3000",
            &[],
            false,
        );
        assert_eq!(command.program, Path::new("/bin/cloudflared"));
        assert_eq!(
            words(&command).join(" "),
            "tunnel --config /dev/null --no-autoupdate --metrics 127.0.0.1:0 --url http://localhost:3000"
        );
    }

    #[test]
    fn a_quick_tunnel_can_send_the_local_host_and_limit_visitors() {
        let command = quick_command(
            Path::new("cloudflared"),
            "http://[::1]:5173/",
            &strings(&["a@example.com", "*@example.org"]),
            true,
        );
        assert_eq!(
            words(&command)[6..],
            [
                "--http-host-header",
                "[::1]:5173",
                "--allowed-mail",
                "a@example.com",
                "--allowed-mail",
                "*@example.org",
                "--url",
                "http://[::1]:5173/"
            ]
        );
    }

    #[test]
    fn a_named_tunnel_uses_the_config_only_when_it_is_about_it() {
        let id = "6ff42ae2-765d-4adf-8112-31c55c1551ef";
        let run = |local| {
            words(&named_command(Path::new("cloudflared"), id, local))
                .join(" ")
                .to_string()
        };
        assert_eq!(
            run(true),
            format!("tunnel --no-autoupdate --metrics 127.0.0.1:0 run {id}")
        );
        assert_eq!(
            run(false),
            format!("tunnel --config /dev/null --no-autoupdate --metrics 127.0.0.1:0 run {id}")
        );
    }

    #[test]
    fn emails_are_trimmed_and_listed_once() {
        let clean = clean_emails(&strings(&[
            " Ada.L+test@Example.com ",
            "",
            "ada.l+test@example.com",
            "*@mail.example.org",
        ]))
        .unwrap();
        assert_eq!(clean, ["ada.l+test@example.com", "*@mail.example.org"]);
    }

    #[test]
    fn anything_but_an_address_is_refused_by_name() {
        for bad in [
            "ada",
            "@example.com",
            "ada@",
            "ada@localhost",
            "ada@-example.com",
            "ada@example..com",
            "a@b@example.com",
            "a*@example.com",
            "*@*",
            "*",
            "--url=http://x@example.com",
            "-a@example.com",
            "a@example.com,b@example.com",
            "Ada <ada@example.com>",
            "ada@exämple.com",
            "a\n@example.com",
        ] {
            let err = clean_emails(&strings(&["ok@example.com", bad])).expect_err(bad);
            assert!(
                matches!(&err, AppError::InvalidInput(m) if m.contains(bad)),
                "{bad:?}: {err:?}"
            );
        }
    }

    #[test]
    fn invites_need_a_recent_known_version() {
        for (version, expected) in [
            (Some("2026.9.2"), true),
            (Some("2026.12.0"), true),
            (Some("2027.1.0"), true),
            (Some("2026.9.1"), false),
            (Some("2025.12.9"), false),
            (Some("DEV"), false),
            (Some("2027"), false),
            (None, false),
        ] {
            assert_eq!(supports_invites(version), expected, "{version:?}");
        }
    }
}
