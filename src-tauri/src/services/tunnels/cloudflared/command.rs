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
/// Those of DNS.
const MAX_HOST_NAME: usize = 253;
const MAX_LABEL: usize = 63;

/// `cloudflared` arguments for a quick tunnel to `origin` (`http://localhost:3000`).
pub fn quick_command(
    program: &Path,
    origin: &str,
    allowed_emails: &[String],
    local_host_header: bool,
) -> ToolCommand {
    // The user's config could publish another service than the chosen one.
    let mut args = tunnel_args(false);
    args.extend(host_header(origin, local_host_header));
    for rule in allowed_emails {
        args.extend(["--allowed-mail".into(), rule.into()]);
    }
    args.extend(["--url".into(), origin.into()]);
    tool(program, args)
}

/// Waits for the user in the browser, then leaves a certificate in `~/.cloudflared`.
pub fn login_command(program: &Path) -> ToolCommand {
    tool(program, vec!["tunnel".into(), "login".into()])
}

pub fn named_command(program: &Path, tunnel_id: &str, in_local_config: bool) -> ToolCommand {
    let mut args = tunnel_args(in_local_config);
    args.extend(["run".into(), tunnel_id.into()]);
    tool(program, args)
}

/// Runs a tunnel that has no rules of its own, with everything it gets going to `origin`.
pub fn domain_command(
    program: &Path,
    tunnel_id: &str,
    origin: &str,
    local_host_header: bool,
) -> ToolCommand {
    let mut args = tunnel_args(false);
    args.extend(host_header(origin, local_host_header));
    args.extend(["--url", origin, "run", tunnel_id].map(OsString::from));
    tool(program, args)
}

/// In addition to the edge policy, require cloudflared to validate each Access JWT.
pub fn protected_command(
    program: &Path,
    tunnel_id: &str,
    host_name: &str,
    origin: &str,
    local_host_header: bool,
    team: &str,
    audience: &str,
) -> AppResult<(ToolCommand, tempfile::TempPath)> {
    let mut options = serde_json::json!({
        "access": { "required": true, "teamName": team, "audTag": [audience] }
    });
    if local_host_header {
        if let Some((_, host)) = origin.split_once("://") {
            options["httpHostHeader"] = host.into();
        }
    }
    let config = serde_json::json!({
        "ingress": [
            { "hostname": host_name, "service": origin, "originRequest": options },
            { "service": "http_status:404" }
        ]
    });
    let file = tempfile::Builder::new()
        .suffix(".yml")
        .tempfile()
        .map_err(|e| AppError::ToolUnavailable(format!("Cannot prepare Access rules: {e}")))?;
    serde_json::to_writer(&file, &config)
        .map_err(|e| AppError::ToolUnavailable(format!("Cannot write Access rules: {e}")))?;
    let path = file.into_temp_path();
    let mut args = configured_args(Some(&path));
    args.extend(["run".into(), tunnel_id.into()]);
    Ok((tool(program, args), path))
}

/// Tells the server it was asked for under its local name.
fn host_header(origin: &str, wanted: bool) -> Vec<OsString> {
    let host = service::origin(origin).and_then(|origin| origin.split_once("://"));
    match host.filter(|_| wanted) {
        Some((_, host)) => vec!["--http-host-header".into(), host.into()],
        None => Vec::new(),
    }
}

fn tunnel_args(use_local_config: bool) -> Vec<OsString> {
    configured_args((!use_local_config).then_some(Path::new("/dev/null")))
}

fn configured_args(path: Option<&Path>) -> Vec<OsString> {
    let mut args = vec![OsString::from("tunnel")];
    if let Some(path) = path {
        args.extend(["--config".into(), path.into()]);
    }
    args.extend(["--no-autoupdate", "--metrics", "127.0.0.1:0"].map(OsString::from));
    args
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
    rule.len() <= MAX_RULE_BYTES && name_ok && is_domain(domain)
}

/// At least two labels of letters, digits and inner hyphens.
pub(super) fn is_domain(name: &str) -> bool {
    name.contains('.')
        && name.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

/// The address a user typed, in lower case. It becomes an argument and part of an address, so
/// nothing but a plain host name passes.
pub fn clean_host_name(typed: &str) -> AppResult<String> {
    let name = typed.trim().to_lowercase();
    let top = name.rsplit('.').next().unwrap_or_default();
    let fits = name.len() <= MAX_HOST_NAME && name.split('.').all(|label| label.len() <= MAX_LABEL);
    // An IP address ends in a number, a domain never does.
    if fits && is_domain(&name) && !top.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(name);
    }
    Err(AppError::InvalidInput(
        "This is not an address on a domain. Use a name such as app.example.com.".to_string(),
    ))
}

/// What the tunnel for `host_name` is called in the user's account. A hyphen counts double, so that
/// `a-b.example.com` and `a.b.example.com` don't share one.
pub fn tunnel_name(host_name: &str) -> String {
    let name = host_name.replace('-', "--").replace('.', "-");
    format!("localdeck-{name}")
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
    fn an_own_domain_leads_everything_to_the_chosen_origin() {
        let id = "6ff42ae2-765d-4adf-8112-31c55c1551ef";
        let run = |header| {
            let program = Path::new("cloudflared");
            words(&domain_command(
                program,
                id,
                "http://localhost:3000",
                header,
            ))
            .join(" ")
        };
        let start = "tunnel --config /dev/null --no-autoupdate --metrics 127.0.0.1:0";
        assert_eq!(
            run(false),
            format!("{start} --url http://localhost:3000 run {id}")
        );
        assert_eq!(
            run(true),
            format!(
                "{start} --http-host-header localhost:3000 --url http://localhost:3000 run {id}"
            )
        );
    }

    #[test]
    fn only_a_plain_host_name_is_an_address() {
        for (typed, clean) in [
            (" App.Example.com ", "app.example.com"),
            ("example.co.uk", "example.co.uk"),
            ("my-app.xn--mnchen-3ya.de", "my-app.xn--mnchen-3ya.de"),
        ] {
            assert_eq!(clean_host_name(typed).unwrap(), clean);
        }
        let long_label = format!("{}.example.com", "a".repeat(64));
        let long_name = format!("{}example.com", "a.".repeat(125));
        for bad in [
            "",
            "com",
            "localhost",
            "*.example.com",
            "-app.example.com",
            "app-.example.com",
            "--overwrite-dns",
            "app..example.com",
            ".example.com",
            "app.example.com.",
            "https://app.example.com",
            "app.example.com/x",
            "app.example.com:443",
            "app_1.example.com",
            "münchen.de",
            "a b.example.com",
            "a.example.com\nb",
            "192.168.1.20",
            &long_label,
            &long_name,
        ] {
            assert!(clean_host_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn two_addresses_never_share_a_tunnel() {
        assert_eq!(tunnel_name("app.example.com"), "localdeck-app-example-com");
        assert_ne!(
            tunnel_name("a-b.example.com"),
            tunnel_name("a.b.example.com")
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
