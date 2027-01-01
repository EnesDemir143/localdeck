//! Cloudflare tunnels that the server's own `cloudflared` runs while LocalDeck holds them.

use super::{needs_loopback, Attempt};
use crate::error::{AppError, AppResult};
use crate::models::{Remote, RemotePort, Tunnel, TunnelProvider, TunnelStatus};
use crate::services::remote::script::{Host, Sections};
use crate::services::runtime::Runtime;
use crate::services::tunnels::cloudflared::{named_command, quick_command, supports_invites};
use crate::services::tunnels::types::ToolCommand;
use std::path::Path;
use std::time::Duration;

/// Its version, and the tunnel that the config is about which it would find by itself.
const LOOK: &str = r#"if command -v cloudflared >/dev/null; then
  limit=
  command -v timeout >/dev/null && limit="timeout 5"
  echo "$mark version"; $limit cloudflared --version </dev/null 2>/dev/null
fi
echo "$mark config"
for folder in "$HOME/.cloudflared" "$HOME/.cloudflare-warp" "$HOME/cloudflare-warp" /etc/cloudflared /usr/local/etc/cloudflared; do
  for name in config.yml config.yaml; do
    if [ -f "$folder/$name" ]; then
      grep -E "^.?tunnel.?[[:space:]]*:" "$folder/$name"
      break 2
    fi
  done
done"#;

/// One argument per line, up to an empty one.
const RUN: &str = r#"set --
while IFS= read -r arg && [ -n "$arg" ]; do set -- "$@" "$arg"; done
---
cloudflared "$@" & tool=$!"#;

const LOOK_TIMEOUT: Duration = Duration::from_secs(20);
/// A quick tunnel usually takes five seconds.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// What the server says about its `cloudflared`.
#[derive(Debug, PartialEq, Eq)]
struct Installed {
    version: Option<String>,
    /// UUID or name.
    config_tunnel: Option<String>,
}

fn installed(sections: &Sections) -> AppResult<Installed> {
    if !sections.has("version") {
        return Err(AppError::ToolUnavailable(
            "`cloudflared` is not installed on the server".into(),
        ));
    }
    let version = sections.first("version").unwrap_or_default();
    Ok(Installed {
        // `cloudflared version 2026.12.2 (built …)`
        version: version.split_whitespace().nth(2).map(str::to_string),
        config_tunnel: sections.lines("config").iter().find_map(|l| tunnel_of(l)),
    })
}

/// `tunnel: <UUID or name>`, perhaps in quotes and with a comment after it.
fn tunnel_of(line: &str) -> Option<String> {
    let quotes = ['"', '\''];
    let (key, value) = line.split_once(':')?;
    if key.trim().trim_matches(quotes) != "tunnel" {
        return None;
    }
    let value = value.split(" #").next()?.trim().trim_matches(quotes);
    (!value.is_empty()).then(|| value.to_string())
}

/// The ids of a server's tunnels end with the UUID.
fn uuid_of(tunnel: &Tunnel) -> Option<&str> {
    let uuid = tunnel.id.rsplit(':').next()?;
    let groups = uuid.split('-').map(str::len);
    let hex = |b: u8| b == b'-' || b.is_ascii_hexdigit();
    (groups.eq([8, 4, 4, 4, 12]) && uuid.bytes().all(hex)).then_some(uuid)
}

/// What the script reads: the arguments of the command that would run here.
fn input(command: &ToolCommand) -> Vec<&str> {
    let args = command.args.iter().filter_map(|arg| arg.to_str());
    args.chain([""]).collect()
}

impl Runtime {
    fn look_for_cloudflared(&self, remote: &Remote) -> AppResult<Installed> {
        installed(&self.ask_host(Host::Remote(remote), LOOK, &[], LOOK_TIMEOUT)?)
    }

    pub(super) fn quick_tunnel(
        &self,
        remote: &Remote,
        port: &RemotePort,
        emails: Vec<String>,
        local_host_header: bool,
    ) -> Attempt {
        needs_loopback(port)?;
        let tool = self.look_for_cloudflared(remote)?;
        if !emails.is_empty() && !supports_invites(tool.version.as_deref()) {
            return Err(AppError::ToolUnavailable(
                "Inviting emails needs a newer version of `cloudflared` on the server".into(),
            )
            .into());
        }
        // The same as on this machine: `cloudflared` tries both families.
        let origin = format!("http://localhost:{}", port.port);
        let program = Path::new("cloudflared");
        let command = quick_command(program, &origin, &emails, local_host_header);
        let command = self.tool_on_remote(remote, RUN, &input(&command))?;
        let run = self.list_run(remote, TunnelProvider::CloudflareQuick, None, |run| {
            run.origin = Some(origin);
            run.local_port = Some(port.port);
            run.allowed_emails = emails;
        })?;
        self.run_tool(run, &command, CONNECT_TIMEOUT)
    }

    /// `tunnel` is one of a fresh snapshot.
    pub(super) fn named_tunnel(&self, remote: &Remote, tunnel: &Tunnel) -> Attempt {
        let refused = |message: &str| Err(AppError::InvalidInput(message.into()).into());
        if !matches!(tunnel.status, TunnelStatus::Stopped | TunnelStatus::Failed) {
            return refused("This tunnel already runs on the server");
        }
        if tunnel.runs_elsewhere {
            return refused("This tunnel already runs on another machine");
        }
        if !tunnel.can_start {
            return Err(AppError::ToolUnavailable(
                "The server has no credentials for this tunnel".into(),
            )
            .into());
        }
        let Some(uuid) = uuid_of(tunnel) else {
            return refused("LocalDeck doesn't know the UUID of this tunnel");
        };
        let named = self.look_for_cloudflared(remote)?.config_tunnel;
        let in_config = named.is_some_and(|named| {
            named.eq_ignore_ascii_case(uuid) || Some(&named) == tunnel.name.as_ref()
        });
        let command = named_command(Path::new("cloudflared"), uuid, in_config);
        let command = self.tool_on_remote(remote, RUN, &input(&command))?;
        let provider = TunnelProvider::CloudflareNamed;
        let run = self.list_run(remote, provider, Some(&tunnel.id), |run| {
            run.name = tunnel.name.clone();
            run.routes = tunnel.routes.clone();
        })?;
        self.run_tool(run, &command, CONNECT_TIMEOUT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::engine::project_detector::DetectorConfig;
    use crate::engine::Engine;
    use crate::persistence::Database;
    use crate::services::remote::SshPaths;
    use crate::services::runtime::lock;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    const UUID: &str = "3f2b8c1e-0000-4000-8000-00000000a001";

    fn named(id: &str) -> Tunnel {
        serde_json::from_value(serde_json::json!({
            "id": id, "remoteId": 1, "provider": "cloudflareNamed", "name": "plane",
            "status": "stopped", "reach": "public", "routes": [], "localPort": null,
            "managed": false, "canStart": true, "canStop": false, "runsElsewhere": false,
            "allowedEmails": [], "error": null, "needsSetup": false, "startedAt": null,
            "hasLog": false,
        }))
        .unwrap()
    }

    #[test]
    fn a_named_tunnel_uses_the_servers_config_only_when_it_is_about_it_and_runs_once() {
        for (config, uses_it) in [("tunnel: plane", true), ("tunnel: other", false)] {
            let tmp = tempfile::tempdir().unwrap();
            let here = tmp.path().display().to_string();
            let program = |name: &str, script: &str| {
                let path = tmp.path().join(name);
                fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
                path
            };
            fs::create_dir(tmp.path().join(".cloudflared")).unwrap();
            fs::write(tmp.path().join(".cloudflared/config.yml"), config).unwrap();
            program(
                "cloudflared",
                &format!(
                    "[ \"$1\" != --version ] || exit 0\necho \"$*\" >>\"{here}/args\"\n\
                     echo \"2027-01-01T10:00:02Z INF Registered tunnel connection connIndex=0\"\n\
                     exec sleep 60"
                ),
            );
            let ssh = program(
                "ssh",
                &format!(
                    "for last; do case \"$last\" in -oControlPath=/*) : >\"${{last#*=}}\" ;; esac; done\n\
                     export HOME=\"{here}\" PATH=\"{here}:$PATH\"\nexec sh -c \"$last\""
                ),
            );
            let engine = Engine::new(DetectorConfig::default());
            let runtime = Runtime::new(Database::open_in_memory().unwrap(), engine).unwrap();
            runtime.set_ssh_paths(SshPaths {
                ssh: Some(ssh),
                config: None,
            });
            let asked = runtime.ask_host(Host::Here, "identity", &[], LOOK_TIMEOUT);
            let identity = asked.unwrap().first("begin").unwrap().to_string();
            let added = lock(&runtime.db).insert_remote("box", "box", &identity, 1);
            let remote = added.unwrap().unwrap();

            let tunnel = named(&format!("remote:1:named:{UUID}"));
            let done = runtime.named_tunnel(&remote, &tunnel);
            assert_eq!(done.ok().map(|done| done.id), Some(tunnel.id.clone()));
            let args = fs::read_to_string(tmp.path().join("args")).unwrap();
            assert!(args.ends_with(&format!(" run {UUID}\n")), "{args}");
            assert_eq!(!args.contains("--config /dev/null"), uses_it, "{args}");

            let again = runtime.named_tunnel(&remote, &tunnel);
            assert!(again.is_err_and(|t| t.error.to_string().contains("already runs")));
            let elsewhere = Tunnel {
                id: format!("remote:1:named:{}", UUID.replace("a001", "a002")),
                status: TunnelStatus::Active,
                ..tunnel
            };
            assert!(runtime.named_tunnel(&remote, &elsewhere).is_err());
            runtime.end_tunnels();
            runtime.close_remotes();
        }
    }

    #[test]
    fn the_server_gets_the_same_arguments_as_this_machine_one_per_line() {
        let emails = ["a@example.com".to_string()];
        let program = Path::new("cloudflared");
        let command = quick_command(program, "http://localhost:3000", &emails, true);
        assert_eq!(
            input(&command).join("\n"),
            "tunnel\n--config\n/dev/null\n--no-autoupdate\n--metrics\n127.0.0.1:0\n\
             --http-host-header\nlocalhost:3000\n--allowed-mail\na@example.com\n\
             --url\nhttp://localhost:3000\n"
        );
    }

    #[test]
    fn the_servers_config_counts_only_for_the_tunnel_it_names() {
        for (line, tunnel) in [
            ("tunnel: plane", Some("plane")),
            ("\"tunnel\" : 'plane' # mine", Some("plane")),
            ("#tunnel: old", None),
            ("tunnels: x", None),
            ("tunnel:", None),
        ] {
            assert_eq!(tunnel_of(line).as_deref(), tunnel, "{line}");
        }
        let output = "@@ld-1 version\ncloudflared version 2026.12.2 (built x)\n\
                      @@ld-1 config\n#tunnel: old\ntunnel: plane\n";
        assert_eq!(
            installed(&Sections::parse(output, "1")).unwrap(),
            Installed {
                version: Some("2026.12.2".into()),
                config_tunnel: Some("plane".into()),
            }
        );
        let missing = Sections::parse("@@ld-1 config\n", "1");
        assert!(installed(&missing).is_err());
    }

    #[test]
    fn only_a_uuid_is_ever_run() {
        assert_eq!(
            uuid_of(&named(&format!("remote:1:named:{UUID}"))),
            Some(UUID)
        );
        for bad in ["remote:1:named:--token", "named:plane", ""] {
            assert_eq!(uuid_of(&named(bad)), None, "{bad}");
        }
    }
}
