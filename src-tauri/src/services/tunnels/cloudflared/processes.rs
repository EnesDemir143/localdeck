//! Tunnels that something else on this machine runs.

use super::config;
use crate::engine::raw::RawProcess;
use crate::services::tunnels::types::{CloudflaredKind, CloudflaredProcess};
use std::path::Path;

/// Flags without a value. Any other flag takes the next argument, unless it has a `=`.
const SWITCHES: &[&str] = &[
    "bastion",
    "disable-path-normalization",
    "f",
    "h",
    "hello-world",
    "help",
    "http2-origin",
    "is-autoupdated",
    "management-diagnostics",
    "no-autoupdate",
    "no-chunked-encoding",
    "no-prechecks",
    "no-tls-verify",
    "overwrite-dns",
    "post-quantum",
    "pq",
    "proxy-dns",
    "proxy-no-happy-eyeballs",
    "quic-disable-pmtu-discovery",
    "socks5",
    "ssh-server",
    "ui",
    "use-reconnect-token",
    "v",
    "version",
];

/// The tunnels among all processes of this machine.
pub fn running(processes: &[RawProcess]) -> Vec<CloudflaredProcess> {
    processes
        .iter()
        .filter(|process| {
            is_cloudflared(&process.exe_name()) || is_cloudflared(&process.name_lower())
        })
        .filter_map(|process| {
            Some(CloudflaredProcess {
                pid: process.pid,
                started_at: process.started_at,
                kind: kind(process)?,
            })
        })
        .collect()
}

/// Downloads are called `cloudflared-linux-amd64` and the like.
fn is_cloudflared(name: &str) -> bool {
    name == "cloudflared" || name.starts_with("cloudflared-")
}

fn kind(process: &RawProcess) -> Option<CloudflaredKind> {
    let (mut url, mut name, mut config) = (None, None, None);
    let (mut token, mut hello_world) = (false, false);
    let mut words = Vec::new();

    let mut args = process.args.iter().skip(1).map(String::as_str);
    while let Some(arg) = args.next() {
        let Some(flag) = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-')) else {
            words.push(arg);
            continue;
        };
        let (flag, value) = match flag.split_once('=') {
            Some((flag, value)) => (flag, Some(value)),
            None if SWITCHES.contains(&flag) => (flag, None),
            None => (flag, args.next()),
        };
        match flag {
            "url" => url = value,
            "name" | "n" => name = value,
            "config" => config = value,
            "token" | "token-file" => token = true,
            "hello-world" => hello_world = value != Some("false"),
            _ => {}
        }
    }

    match words[..] {
        // `cloudflared --url …` is the same as `cloudflared tunnel --url …`.
        [] | ["tunnel"] => {
            if let Some(name) = name {
                Some(CloudflaredKind::Named {
                    tunnel: Some(name.to_string()),
                })
            } else if hello_world {
                // What cloudflared calls its built-in page in a config.
                Some(CloudflaredKind::Quick {
                    service: "hello_world".to_string(),
                })
            } else {
                url.map(|url| CloudflaredKind::Quick {
                    service: with_scheme(url),
                })
            }
        }
        ["tunnel", "run", ..] if token => Some(CloudflaredKind::Token),
        ["tunnel", "run", tunnel, ..] => Some(CloudflaredKind::Named {
            tunnel: Some(tunnel.to_string()),
        }),
        // Installed as a service on Linux, cloudflared runs with `--config /etc/cloudflared/…`.
        ["tunnel", "run"] => Some(CloudflaredKind::Named {
            tunnel: config.and_then(|path| configured_tunnel(process, path)),
        }),
        _ => None,
    }
}

fn configured_tunnel(process: &RawProcess, path: &str) -> Option<String> {
    let path = match &process.cwd {
        Some(cwd) => cwd.join(path),
        None => Path::new(path).to_path_buf(),
    };
    config::read(&path)?.tunnel
}

/// cloudflared takes `localhost:3000` for `http://localhost:3000`.
fn with_scheme(url: &str) -> String {
    if url.contains("://") {
        url.to_string()
    } else {
        format!("http://{url}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AccessLevel;
    use std::path::PathBuf;

    fn process(executable: Option<&str>, name: &str, command: &str) -> RawProcess {
        RawProcess {
            pid: 42,
            parent_pid: Some(1),
            name: name.to_string(),
            executable: executable.map(PathBuf::from),
            args: command.split_whitespace().map(str::to_string).collect(),
            cwd: None,
            cpu_usage: 0.0,
            memory_bytes: 0,
            started_at: Some(1_000),
            access: AccessLevel::Full,
        }
    }

    fn kind_of(command: &str) -> Option<CloudflaredKind> {
        running(&[process(
            Some("/opt/homebrew/bin/cloudflared"),
            "cloudflared",
            command,
        )])
        .pop()
        .map(|found| found.kind)
    }

    fn quick(service: &str) -> Option<CloudflaredKind> {
        Some(CloudflaredKind::Quick {
            service: service.to_string(),
        })
    }

    fn named(tunnel: Option<&str>) -> Option<CloudflaredKind> {
        Some(CloudflaredKind::Named {
            tunnel: tunnel.map(str::to_string),
        })
    }

    #[test]
    fn recognises_every_way_to_run_a_tunnel() {
        for (command, expected) in [
            (
                "cloudflared tunnel --url http://localhost:3000",
                quick("http://localhost:3000"),
            ),
            (
                "cloudflared tunnel --no-autoupdate --url=localhost:3000",
                quick("http://localhost:3000"),
            ),
            (
                "cloudflared -url localhost:3000",
                quick("http://localhost:3000"),
            ),
            ("cloudflared tunnel --hello-world", quick("hello_world")),
            ("cloudflared tunnel run plane", named(Some("plane"))),
            (
                "/opt/homebrew/bin/cloudflared --config /Users/me/.cloudflared/config.yml tunnel run home-lab",
                named(Some("home-lab")),
            ),
            (
                "cloudflared tunnel --metrics 127.0.0.1:0 run --protocol http2 --pq plane",
                named(Some("plane")),
            ),
            (
                "cloudflared tunnel run --url http://localhost:80 plane",
                named(Some("plane")),
            ),
            (
                "cloudflared tunnel --name adhoc --url localhost:3000",
                named(Some("adhoc")),
            ),
            ("cloudflared tunnel run", named(None)),
            (
                "cloudflared --no-autoupdate tunnel run --token s3cret",
                Some(CloudflaredKind::Token),
            ),
            (
                "cloudflared tunnel run --token=s3cret",
                Some(CloudflaredKind::Token),
            ),
            (
                "cloudflared tunnel run --token-file /etc/token",
                Some(CloudflaredKind::Token),
            ),
        ] {
            assert_eq!(kind_of(command), expected, "{command}");
        }
    }

    #[test]
    fn other_commands_are_not_tunnels() {
        for command in [
            "",
            "cloudflared",
            "cloudflared tunnel",
            "cloudflared tunnel list",
            "cloudflared tunnel --output json list",
            "cloudflared tunnel login",
            "cloudflared login",
            "cloudflared access tcp --hostname db.example.com --url localhost:5432",
            "cloudflared proxy-dns --port 5353",
        ] {
            assert_eq!(kind_of(command), None, "{command}");
        }
    }

    #[test]
    fn a_service_names_its_tunnel_in_its_own_config() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("my.yml"), "tunnel: server\n").unwrap();
        let mut service = process(
            Some("/usr/bin/cloudflared"),
            "cloudflared",
            "cloudflared --no-autoupdate --config my.yml tunnel run",
        );
        service.cwd = Some(dir.path().to_path_buf());
        assert_eq!(running(&[service])[0].kind, named(Some("server")).unwrap());
    }

    #[test]
    fn goes_by_the_program_and_not_by_its_arguments() {
        let command = "cloudflared tunnel run x";
        let found = running(&[
            process(Some("/bin/zsh"), "zsh", "zsh -c cloudflared tunnel run x"),
            process(Some("/usr/bin/tail"), "tail", "tail -f cloudflared"),
            process(None, "cloudflared", command),
            process(
                Some("/opt/cloudflared-linux-amd64"),
                "cloudflared-lin",
                command,
            ),
            process(
                Some("/usr/bin/cloudflared (deleted)"),
                "cloudflared",
                command,
            ),
        ]);
        assert_eq!(found.len(), 3);
        assert_eq!((found[0].pid, found[0].started_at), (42, Some(1_000)));
    }
}
