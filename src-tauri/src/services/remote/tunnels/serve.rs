//! Addresses published with the server's own `tailscale`. Its configuration outlives LocalDeck, so
//! there is a record of each one, and only what still matches its record is taken back.

use super::{needs_loopback, About, Attempt, Done, Trouble};
use crate::error::{AppError, AppResult};
use crate::models::{
    ActionResult, Remote, RemoteActivityKind, RemoteAddress, RemoteId, RemotePort, RemoteSnapshot,
    ToolState, TunnelProvider, TunnelReach,
};
use crate::persistence::OwnAddress;
use crate::services::remote::access::Actor;
use crate::services::remote::probe::clean;
use crate::services::remote::script::{Answer, Host, Sections};
use crate::services::runtime::{lock, unix_ms, Runtime};
use crate::services::tunnels::service;
use crate::services::tunnels::tailscale::{free_https_port, off_command, parse_line, ServeConfig};
use crate::services::tunnels::types::{ServeEntry, Update};
use std::net::IpAddr;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::MutexGuard;
use std::time::Duration;

/// Reads the configuration. With a checksum it first runs `tailscale` with the arguments that follow,
/// if the configuration still has that checksum: what was decided about another one may be wrong.
const SERVE: &str = r#"IFS= read -r seen
set --
while IFS= read -r arg && [ -n "$arg" ]; do set -- "$@" "$arg"; done
if ! command -v tailscale >/dev/null; then
  echo "$mark missing"
else
  limit=
  command -v timeout >/dev/null && limit="timeout 20"
  look() {
    config=$($limit tailscale serve status --json </dev/null 2>&1)
    sum=$(printf "%s" "$config" | sha256sum | cut -c1-32)
  }
  look
  if [ -n "$seen" ] && [ "$sum" = "$seen" ]; then
    echo "$mark said"
    $limit tailscale "$@" </dev/null 2>&1
    echo
    look
  fi
  echo "$mark sum $sum"
  echo "$mark config"
  printf "%s\n" "$config"
fi"#;

const TIMEOUT: Duration = Duration::from_secs(70);
/// Someone else may change the configuration at the same time.
const TRIES: usize = 3;
/// Longer than reading a server takes: what was read before an address was published doesn't show it,
/// which must not make LocalDeck forget it.
const SETTLED_MS: i64 = 30_000;
const DENIED: &str = "This account may not change Tailscale on the server. Run this command there once, then try again.";

/// The configuration, and what `tailscale` said if it was run.
struct Served {
    config: ServeConfig,
    sum: String,
    said: Option<Vec<String>>,
}

/// What became of a change to the configuration.
enum Change {
    /// The script ended. `said` is `Some` when `tailscale` ran; `None` when the configuration
    /// changed before it could.
    Seen(Served),
    /// The connection was lost after the script began, so `tailscale` may have run. Holds a fresh
    /// read if one worked.
    Lost(Option<Served>),
}

fn served(sections: &Sections) -> AppResult<Served> {
    if sections.has("missing") {
        return Err(AppError::ToolUnavailable(
            "Tailscale is not installed on the server".into(),
        ));
    }
    let lines = sections.lines("config");
    // A client and a daemon of different versions put a warning first. No configuration is `null`.
    let start = lines
        .iter()
        .position(|line| line.starts_with('{') || line == "null");
    let config = start.and_then(|start| {
        let json = lines[start..].join("\n");
        serde_json::from_str::<Option<ServeConfig>>(&json).ok()
    });
    Ok(Served {
        // Without it, a share could end up on a port that is taken or already public.
        config: config
            .ok_or_else(|| complaint(lines, false))?
            .unwrap_or_default(),
        sum: sections.first("sum").unwrap_or_default().to_string(),
        said: sections.has("said").then(|| sections.lines("said").into()),
    })
}

/// Why `tailscale` did not do it.
fn complaint(said: &[String], public: bool) -> AppError {
    let setup = said.iter().flat_map(|line| parse_line(line));
    let setup = setup.into_iter().find_map(|update| match update {
        Update::Setup(url) if is_plain(&url) => Some(url),
        _ => None,
    });
    if let Some(url) = setup {
        let what = if public { "Funnel" } else { "Serve" };
        return AppError::RemoteUnavailable {
            message: format!(
                "Your tailnet has to allow Tailscale {what} first. Open this page in a browser, then try again."
            ),
            fix_command: Some(url),
        };
    }
    if said.iter().any(|line| line.contains("Access denied")) {
        return AppError::RemoteUnavailable {
            message: DENIED.into(),
            fix_command: Some("sudo tailscale set --operator=$USER".into()),
        };
    }
    let mut lines = said.iter().map(|line| clean(line));
    let reason = lines.find(|line| !line.is_empty() && !line.starts_with("Warning:"));
    AppError::ToolUnavailable(match reason {
        Some(reason) => format!("Tailscale on the server reported: {reason}"),
        None => "Tailscale on the server did not do this and gave no reason".into(),
    })
}

/// It is shown for copying, perhaps into a terminal.
fn is_plain(url: &str) -> bool {
    url.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"/:?=-_.%".contains(&b))
}

fn reach(public: bool) -> TunnelReach {
    if public {
        TunnelReach::Public
    } else {
        TunnelReach::Tailnet
    }
}

fn tunnel_provider(public: bool) -> TunnelProvider {
    if public {
        TunnelProvider::TailscaleFunnel
    } else {
        TunnelProvider::TailscaleServe
    }
}

/// HTTPS port and path of an address; `None` for one that LocalDeck can't have published.
fn place(url: &str) -> Option<(u16, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (authority, mount) = rest.split_at(rest.find('/')?);
    let port = match authority.split_once(':') {
        Some((_, port)) => port.parse().ok()?,
        None => 443,
    };
    Some((port, mount))
}

fn address_id(entry: &ServeEntry) -> String {
    // As `compose` names them.
    format!("serve:{}", entry.route.url)
}

impl OwnAddress {
    fn is_at(&self, url: &str) -> bool {
        place(url) == Some((self.https_port, &self.mount))
    }

    fn is(&self, url: &str, service: &str, reached_by: TunnelReach) -> bool {
        self.is_at(url) && self.service == service && reach(self.public) == reached_by
    }
}

/// HTTPS ports that are taken: by Tailscale, or by a web server that would get the visitors instead.
fn used_ports(config: &ServeConfig, ports: &[RemotePort]) -> Vec<u16> {
    let is_loopback = |address: &String| {
        let ip = address.parse().map(|ip: IpAddr| ip.to_canonical());
        ip.is_ok_and(|ip| ip.is_loopback())
    };
    let open = ports
        .iter()
        .filter(|port| !port.addresses.iter().all(is_loopback));
    let mut used = config.used_ports();
    used.extend(open.map(|port| port.port));
    used
}

/// The arguments that publish `service`, and the HTTPS port they use.
fn publish_args(
    config: &ServeConfig,
    ports: &[RemotePort],
    service: &str,
    public: bool,
) -> AppResult<(u16, Vec<String>)> {
    let published = config.entries().into_iter().find(|entry| {
        entry.reach == reach(public)
            && entry.mount == "/"
            && entry.route.local_port == service::local_port(service)
    });
    if let Some(entry) = published {
        return Err(AppError::InvalidInput(format!(
            "This port is already published at {}",
            clean(&entry.route.url)
        )));
    }
    let https_port = free_https_port(&used_ports(config, ports), public);
    let https_port = https_port.ok_or_else(|| {
        AppError::InvalidInput(if public {
            "Funnel only works on the ports 443, 8443 and 10000, and the server uses all of them"
                .into()
        } else {
            "The server already uses every port this could be published on".into()
        })
    })?;
    let args = [
        if public { "funnel" } else { "serve" },
        "--bg",
        "--yes",
        &format!("--https={https_port}"),
        service,
    ];
    Ok((https_port, args.map(str::to_string).into()))
}

fn lost(message: &str) -> Trouble {
    Trouble {
        result: ActionResult::Unconfirmed,
        error: AppError::RemoteUnavailable {
            message: message.into(),
            fix_command: None,
        },
    }
}

fn busy() -> Trouble {
    AppError::InvalidInput("Tailscale on the server is being changed right now. Try again.".into())
        .into()
}

impl Runtime {
    /// Marks the addresses of a fresh snapshot that LocalDeck published on that machine, and forgets
    /// those that are gone.
    pub(in crate::services::remote) fn mark_own_addresses(
        &self,
        snapshot: &mut RemoteSnapshot,
        identity: &str,
    ) {
        let mut db = lock(&self.db);
        let own = match db.own_addresses(snapshot.remote_id) {
            Ok(own) => own,
            Err(err) => {
                tracing::warn!(%err, "could not read which addresses are LocalDeck's");
                return;
            }
        };
        // While Tailscale gives no answer, an address that isn't listed may still be there.
        let was_read =
            snapshot.tailscale.state == ToolState::Ready || !snapshot.addresses.is_empty();
        for record in own {
            let is_own = |address: &&mut RemoteAddress| {
                record.identity == identity
                    && record.is(&address.url, &address.service, address.reach)
            };
            if let Some(address) = snapshot.addresses.iter_mut().find(is_own) {
                address.managed = true;
            } else if was_read && record.created_at + SETTLED_MS < snapshot.checked_at {
                if let Err(err) = db.forget_address(&record) {
                    tracing::warn!(%err, "could not forget an address");
                }
            }
        }
    }

    fn serve_config(&self, remote: &Remote) -> AppResult<Served> {
        served(&self.ask_host(Host::Remote(remote), SERVE, &["", ""], TIMEOUT)?)
    }

    /// Runs `tailscale` if nothing has changed since `seen`. `Lost` when the connection was lost,
    /// so the command may or may not have run.
    fn change_serve(&self, remote: &Remote, seen: &Served, args: &[String]) -> AppResult<Change> {
        let input: Vec<&str> = std::iter::once(seen.sum.as_str())
            .chain(args.iter().map(String::as_str))
            .chain([""])
            .collect();
        let never = AtomicBool::new(false);
        let host = Host::Remote(remote);
        match self.act_on_host(host, SERVE, &input, TIMEOUT, &never)? {
            Answer::Complete(sections) => served(&sections).map(Change::Seen),
            Answer::Lost(_) => Ok(Change::Lost(self.serve_config(remote).ok())),
        }
    }

    /// `ports` are all of the server's.
    pub(super) fn publish(
        &self,
        actor: Actor,
        remote: &Remote,
        port: &RemotePort,
        ports: &[RemotePort],
        public: bool,
    ) -> Attempt {
        let service = format!("http://{}:{}", needs_loopback(port)?, port.port);
        let permission = super::permission(tunnel_provider(public));
        let identity = lock(&self.db).remote_identity(remote.id)?;
        let visit = self.remotes.visit(remote.id);
        let one_at_a_time = lock(&visit.preparing);
        // The actor may have lost permission while waiting for another change.
        self.allow_on_remote(actor, remote.id, permission)?;
        let mut seen = self.serve_config(remote)?;
        for _ in 0..TRIES {
            let (https_port, args) = publish_args(&seen.config, ports, &service, public)?;
            let record = OwnAddress {
                remote_id: remote.id,
                identity: identity.clone().unwrap_or_default(),
                https_port,
                mount: "/".into(),
                service: service.clone(),
                public,
                created_at: unix_ms(),
            };
            // The actor may have lost permission while the configuration was read.
            self.allow_on_remote(actor, remote.id, permission)?;
            match self.change_serve(remote, &seen, &args)? {
                Change::Seen(now) => {
                    let Some(said) = &now.said else {
                        seen = now;
                        continue;
                    };
                    let is_new = |entry: &ServeEntry| {
                        !entry.foreground
                            && record.is(&entry.route.url, &entry.route.service, entry.reach)
                    };
                    let Some(entry) = now.config.entries().into_iter().find(is_new) else {
                        return Err(complaint(said, public).into());
                    };
                    lock(&self.db).keep_address(&record)?;
                    drop(one_at_a_time);
                    // So that the address can be opened at once. It is published even if this fails.
                    let _ = self.refresh_remote(remote.id);
                    return Ok(Done::well(address_id(&entry), Some(entry.route.url)));
                }
                Change::Lost(fresh) => {
                    // The command may still be running or may have applied. Keep the record: if
                    // the address is there, the next look at the server marks it as LocalDeck's.
                    lock(&self.db).keep_address(&record)?;
                    let is_new = |entry: &ServeEntry| {
                        !entry.foreground
                            && record.is(&entry.route.url, &entry.route.service, entry.reach)
                    };
                    let applied =
                        fresh.and_then(|now| now.config.entries().into_iter().find(is_new));
                    drop(one_at_a_time);
                    if let Some(entry) = applied {
                        let _ = self.refresh_remote(remote.id);
                        return Ok(Done::well(address_id(&entry), Some(entry.route.url)));
                    }
                    return Err(lost(
                        "The connection was lost. The address may be published by now: look at the server's addresses before you try again.",
                    ));
                }
            }
        }
        Err(busy())
    }

    /// Takes back an address that LocalDeck published.
    pub(super) fn stop_address(
        &self,
        actor: Actor,
        id: RemoteId,
        address: &str,
    ) -> AppResult<ActionResult> {
        let url = address.strip_prefix("serve:");
        let url = url.ok_or_else(|| AppError::TunnelNotFound {
            id: address.to_string(),
        })?;
        let visit = self.remotes.visit(id);
        let one_at_a_time = lock(&visit.preparing);
        let (record, identity) = {
            let db = lock(&self.db);
            let record = db.own_addresses(id)?.into_iter().find(|r| r.is_at(url));
            (record, db.remote_identity(id)?)
        };
        let record = record
            .filter(|record| Some(&record.identity) == identity.as_ref())
            .ok_or_else(|| {
                AppError::InvalidInput(
                    "LocalDeck didn't publish this address, so it leaves it alone".into(),
                )
            })?;
        let provider = tunnel_provider(record.public);
        let remote = self.allow_on_remote(actor, id, super::permission(provider))?;
        let about = About {
            kind: RemoteActivityKind::SharingStopped,
            target: service::local_port(&record.service)
                .map_or_else(|| record.service.clone(), super::port_name),
            project_id: None,
        };
        let attempt = self.take_back(actor, &remote, &record, address, url, one_at_a_time);
        self.note(actor, id, about, attempt).map(|done| done.result)
    }

    fn take_back(
        &self,
        actor: Actor,
        remote: &Remote,
        record: &OwnAddress,
        id: &str,
        url: &str,
        one_at_a_time: MutexGuard<'_, ()>,
    ) -> Attempt {
        let permission = super::permission(tunnel_provider(record.public));
        self.allow_on_remote(actor, remote.id, permission)?;
        let mut seen = self.serve_config(remote)?;
        for _ in 0..TRIES {
            let entries = seen.config.entries();
            let mut entries = entries.iter().filter(|entry| !entry.foreground);
            let Some(entry) = entries.find(|entry| record.is_at(&entry.route.url)) else {
                lock(&self.db).forget_address(record)?;
                drop(one_at_a_time);
                let _ = self.refresh_remote(remote.id);
                return Ok(Done::well(id.to_string(), Some(url.to_string())));
            };
            if !record.is(&entry.route.url, &entry.route.service, entry.reach) {
                lock(&self.db).forget_address(record)?;
                return Err(AppError::InvalidInput(
                    "Something else has changed this address since, so LocalDeck leaves it alone"
                        .into(),
                )
                .into());
            }
            if let Some(said) = &seen.said {
                return Err(complaint(said, record.public).into());
            }
            let off = off_command(Path::new("tailscale"), entry).args;
            let off: Vec<String> = off
                .into_iter()
                .filter_map(|a| a.into_string().ok())
                .collect();
            // The actor may have lost permission while the configuration was read.
            self.allow_on_remote(actor, remote.id, permission)?;
            match self.change_serve(remote, &seen, &off)? {
                Change::Seen(now) => seen = now,
                Change::Lost(fresh) => {
                    let Some(now) = fresh else {
                        return Err(lost(
                            "The connection was lost. The address may still be published: look at the server's addresses.",
                        ));
                    };
                    // Whether the command applied is visible in the fresh configuration.
                    let entries = now.config.entries();
                    let entry = entries
                        .iter()
                        .find(|entry| !entry.foreground && record.is_at(&entry.route.url));
                    match entry {
                        None => {
                            lock(&self.db).forget_address(record)?;
                            drop(one_at_a_time);
                            let _ = self.refresh_remote(remote.id);
                            return Ok(Done::well(id.to_string(), Some(url.to_string())));
                        }
                        Some(entry)
                            if record.is(&entry.route.url, &entry.route.service, entry.reach) =>
                        {
                            return Err(lost(
                                "The connection was lost. The address may still be published: look at the server's addresses.",
                            ));
                        }
                        Some(_) => {
                            lock(&self.db).forget_address(record)?;
                            return Err(AppError::InvalidInput(
                                "Something else has changed this address since, so LocalDeck leaves it alone"
                                    .into(),
                            )
                            .into());
                        }
                    }
                }
            }
        }
        Err(busy())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::port;
    use super::*;
    use crate::engine::project_detector::DetectorConfig;
    use crate::engine::Engine;
    use crate::models::{
        ActionResult, AgentAccess, HostCapabilities, RemoteActivityEvent, RemoteAgentAccess,
        Settings, TunnelTool,
    };
    use crate::persistence::Database;
    use crate::services::remote::SshPaths;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Barrier;
    use std::thread;

    fn config(json: &str) -> ServeConfig {
        serde_json::from_str(json).unwrap()
    }

    const SERVED: &str = r#"{"TCP":{"443":{"HTTPS":true}},
        "Web":{"box.tail1.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:3000"}}}}}"#;

    #[test]
    fn a_free_https_port_is_chosen_and_a_conflict_is_found_before_anything_is_done() {
        let config = config(SERVED);
        let args = |ports: &[RemotePort], service, public| {
            publish_args(&config, ports, service, public).map(|(_, args)| args.join(" "))
        };
        assert_eq!(
            args(&[], "http://127.0.0.1:4000", false).unwrap(),
            "serve --bg --yes --https=8443 http://127.0.0.1:4000"
        );
        // A web server that is open to the network would get the visitors.
        let nginx = port(8443, &["0.0.0.0"]);
        let inner = port(10000, &["127.0.0.1", "::1"]);
        let busy = [nginx, inner];
        assert_eq!(
            args(&busy, "http://127.0.0.1:3000", true).unwrap(),
            "funnel --bg --yes --https=10000 http://127.0.0.1:3000"
        );
        let all = [port(8443, &["*"]), port(10000, &["10.0.0.1"])];
        let err = args(&all, "http://127.0.0.1:4000", true).unwrap_err();
        assert!(err.to_string().contains("10000"), "{err}");
        let err = args(&[], "http://127.0.0.1:3000", false).unwrap_err();
        assert!(err.to_string().contains("box.tail1.ts.net"), "{err}");
    }

    #[test]
    fn a_refusal_says_what_to_do() {
        let told = |text: &str| {
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            match complaint(&lines, true) {
                AppError::RemoteUnavailable {
                    message,
                    fix_command,
                } => (message, fix_command),
                err => (err.to_string(), None),
            }
        };
        // Recorded with Tailscale 1.106.
        let denied = told(
            "sending serve config: Access denied: serve config denied\n\n\
             Use 'sudo tailscale serve --bg --yes --https=18990 http://127.0.0.1:18991'.\n\
             To not require root, use 'sudo tailscale set --operator=$USER' once.\n",
        );
        let operator = "sudo tailscale set --operator=$USER";
        assert_eq!(denied, (DENIED.to_string(), Some(operator.to_string())));
        let setup = "https://login.tailscale.com/f/funnel?node=nABC";
        let (message, fix) = told(&format!(
            "\nFunnel is not enabled on your tailnet.\nTo enable, visit:\n\n         {setup}\n"
        ));
        assert!(message.contains("allow Tailscale Funnel"), "{message}");
        assert_eq!(fix.as_deref(), Some(setup));
        let (_, fix) = told("https://login.tailscale.com/$(reboot)");
        assert_eq!(fix, None, "nothing that a shell would run");
        let (message, _) = told("Warning: versions differ\n\n\u{1b}listener already exists\n");
        assert!(message.ends_with("reported: listener already exists"));
    }

    #[test]
    fn an_answer_that_is_no_configuration_is_never_taken_for_an_empty_one() {
        let read = |config: &str| {
            served(&Sections::parse(
                &format!("@@ld-1 sum abc\n@@ld-1 config\n{config}\n"),
                "1",
            ))
        };
        assert!(read("null").unwrap().config.used_ports().is_empty());
        assert!(read("{}").unwrap().said.is_none());
        let warned = read(&format!("Warning: versions differ\n{SERVED}")).unwrap();
        assert_eq!(warned.config.used_ports(), [443]);
        for bad in ["", "failed to connect to local tailscaled", "{\"TCP\":"] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_an_unchanged_address_on_the_same_machine_is_localdecks() {
        const PUBLISHED: i64 = 1_000;
        let later = PUBLISHED + SETTLED_MS + 1;
        let run = |identity: &str, addresses: &[(&str, TunnelReach)], read, at| {
            let mut db = Database::open_in_memory().unwrap();
            let id = db.insert_remote("box", "box", "m1", 1).unwrap().unwrap().id;
            db.keep_address(&OwnAddress {
                remote_id: id,
                identity: "m1".into(),
                https_port: 443,
                mount: "/".into(),
                service: "http://127.0.0.1:3000".into(),
                public: false,
                created_at: PUBLISHED,
            })
            .unwrap();
            let runtime = Runtime::new(db, Engine::new(DetectorConfig::default())).unwrap();
            let state = if read {
                ToolState::Ready
            } else {
                ToolState::NotReady
            };
            let address = |(service, reach): &(&str, TunnelReach)| RemoteAddress {
                id: "serve:x".into(),
                url: "https://box.tail1.ts.net/".into(),
                reach: *reach,
                service: service.to_string(),
                local_port: None,
                listening: None,
                project_id: None,
                managed: false,
            };
            let mut snapshot = RemoteSnapshot {
                remote_id: id,
                host_name: "box".into(),
                capabilities: HostCapabilities::default(),
                projects: Vec::new(),
                units: Vec::new(),
                ports: Vec::new(),
                addresses: addresses.iter().map(address).collect(),
                tunnels: Vec::new(),
                cloudflared: TunnelTool::default(),
                tailscale: TunnelTool {
                    state,
                    ..TunnelTool::default()
                },
                notes: Vec::new(),
                checked_at: at,
            };
            runtime.mark_own_addresses(&mut snapshot, identity);
            let known = lock(&runtime.db).own_addresses(id).unwrap().len() == 1;
            (snapshot.addresses.iter().any(|a| a.managed), known)
        };
        let own = ("http://127.0.0.1:3000", TunnelReach::Tailnet);
        assert_eq!(run("m1", &[own], true, later), (true, true));
        for changed in [
            ("http://127.0.0.1:4000", TunnelReach::Tailnet),
            ("http://127.0.0.1:3000", TunnelReach::Public),
        ] {
            assert_eq!(run("m1", &[changed], true, later), (false, false));
        }
        assert_eq!(run("m2", &[own], true, later), (false, false));
        assert_eq!(run("m1", &[], true, later), (false, false), "gone");
        assert_eq!(run("m1", &[], false, later), (false, true), "not read");
        assert_eq!(run("m1", &[], true, PUBLISHED + 1), (false, true), "early");
    }

    #[test]
    fn the_place_of_an_address_is_read_from_it() {
        for (url, expected) in [
            ("https://a.ts.net/", Some((443, "/"))),
            ("https://a.ts.net:8443/docs/", Some((8443, "/docs/"))),
            ("http://a.ts.net/", None),
            ("https://a.ts.net:x/", None),
            ("https://a.ts.net", None),
        ] {
            assert_eq!(place(url), expected, "{url}");
        }
    }

    const SOON: Duration = Duration::from_secs(10);

    const FAKE_SSH: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$*" in
*" -oControlMaster=yes "*)
    for arg; do case "$arg" in -oControlPath=*) socket=${arg#*=} ;; esac; done
    : >"$socket"; exit ;;
esac
for last; do :; done
case "$last" in
*"tailscale serve status --json"*) ;;
*) exit 1 ;;
esac
PATH="$here:$PATH" exec sh -c "$last"
"#;

    const FAKE_TIMEOUT: &str = "#!/bin/sh\nshift\nexec \"$@\"\n";

    /// Keeps its configuration in `state`, as `public|https_port|service` lines.
    const FAKE_TAILSCALE: &str = r#"#!/bin/sh
here=$(dirname "$0")
host=box.tail1.ts.net
state="$here/state"
mode=$(cat "$here/mode" 2>/dev/null)
printf '%s\n' "$*" >>"$here/calls"

status() {
  if [ ! -s "$state" ]; then
    echo null
    return
  fi
  printf '{"TCP":{'
  sep=
  while IFS='|' read -r public port service; do
    printf '%s"%s":{"HTTPS":true}' "$sep" "$port"
    sep=,
  done <"$state"
  printf '},"Web":{'
  sep=
  while IFS='|' read -r public port service; do
    printf '%s"%s:%s":{"Handlers":{"/":{"Proxy":"%s"}}}' "$sep" "$host" "$port" "$service"
    sep=,
  done <"$state"
  printf '}'
  if grep -q '^1|' "$state"; then
    printf ',"AllowFunnel":{'
    sep=
    while IFS='|' read -r public port service; do
      [ "$public" = 1 ] || continue
      printf '%s"%s:%s":true' "$sep" "$host" "$port"
      sep=,
    done <"$state"
    printf '}'
  fi
  printf '}\n'
}

case "$1" in
  serve)
    if [ "$2" = status ] && [ "$3" = --json ]; then
      if [ "$mode" = pause ]; then
        : >"$here/paused"
        while [ ! -e "$here/resume" ]; do sleep 0.02; done
      fi
      [ "$mode" = slow ] && sleep 0.25
      status
      exit 0
    fi
    ;;
  funnel) ;;
  *) exit 1 ;;
esac

port=; proxy=; off=no; public=0
[ "$1" = funnel ] && public=1
shift
for arg in "$@"; do
  case "$arg" in
    --https=*) port=${arg#--https=} ;;
    --set-path=*) ;;
    off) off=yes ;;
    http://*|https://*|unix:*) proxy=$arg ;;
  esac
done
case "$mode" in
  lost-before) kill -9 "$PPID"; exit 0 ;;
esac
if [ "$off" = yes ]; then
  grep -v "|$port|" "$state" >"$state.next" 2>/dev/null || true
  mv "$state.next" "$state"
else
  line="$public|$port|$proxy"
  if [ -s "$state" ]; then printf '%s\n' "$line" >>"$state"; else printf '%s\n' "$line" >"$state"; fi
fi
case "$mode" in
  lost-after) kill -9 "$PPID"; exit 0 ;;
  refuse) echo "Access denied: serve config denied" >&2; exit 1 ;;
esac
exit 0
"#;

    struct Harness {
        runtime: Runtime,
        remote: Remote,
        tmp: tempfile::TempDir,
    }

    impl Harness {
        fn mode(&self, mode: &str) {
            fs::write(self.tmp.path().join("mode"), mode).unwrap();
        }

        fn calls(&self) -> String {
            fs::read_to_string(self.tmp.path().join("calls")).unwrap_or_default()
        }

        fn own(&self) -> Vec<OwnAddress> {
            lock(&self.runtime.db)
                .own_addresses(self.remote.id)
                .unwrap()
        }

        fn wait_for(&self, name: &str) {
            let path = self.tmp.path().join(name);
            for _ in 0..500 {
                if path.exists() {
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            panic!("{} did not appear", path.display());
        }

        fn allow_private_tunnels(&self) {
            let settings = Settings {
                agent_access: AgentAccess::Control,
                ..self.runtime.settings()
            };
            self.runtime.update_settings(settings).unwrap();
            self.runtime
                .set_remote_agent_access(
                    self.remote.id,
                    RemoteAgentAccess {
                        private_tunnels: true,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
    }

    fn harness() -> Harness {
        let tmp = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("ssh", FAKE_SSH),
            ("timeout", FAKE_TIMEOUT),
            ("tailscale", FAKE_TAILSCALE),
        ] {
            let path = tmp.path().join(name);
            fs::write(&path, text).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let runtime = Runtime::new(
            Database::open_in_memory().unwrap(),
            Engine::new(DetectorConfig::default()),
        )
        .unwrap();
        runtime.set_ssh_paths(SshPaths {
            ssh: Some(tmp.path().join("ssh")),
            config: None,
        });
        let identity = runtime
            .ask_host(Host::Here, "identity", &[], SOON)
            .unwrap()
            .first("begin")
            .unwrap()
            .to_string();
        let remote = lock(&runtime.db)
            .insert_remote("box", "box", &identity, 1)
            .unwrap()
            .unwrap();
        Harness {
            runtime,
            remote,
            tmp,
        }
    }

    fn published_record(h: &Harness, number: u16) {
        let ports = [port_t(number)];
        if let Err(trouble) = h
            .runtime
            .publish(Actor::User, &h.remote, &ports[0], &ports, false)
        {
            panic!("publish failed: {}", trouble.error);
        }
    }

    fn port_t(number: u16) -> RemotePort {
        port(number, &["127.0.0.1"])
    }

    fn live_activity(h: &Harness) -> RemoteActivityEvent {
        h.runtime
            .list_remote_activity(h.remote.id)
            .unwrap()
            .into_iter()
            .next()
            .unwrap()
    }

    #[test]
    fn a_lost_publish_keeps_its_record_and_is_unconfirmed_not_a_refusal() {
        let h = harness();
        h.mode("lost-before");
        let ports = [port_t(3000)];
        let trouble = match h
            .runtime
            .publish(Actor::User, &h.remote, &ports[0], &ports, false)
        {
            Ok(_) => panic!("a lost publish reported done"),
            Err(trouble) => trouble,
        };
        assert_eq!(
            trouble.result,
            ActionResult::Unconfirmed,
            "{:?}",
            trouble.error
        );
        assert!(
            matches!(trouble.error, AppError::RemoteUnavailable { .. }),
            "{:?}",
            trouble.error
        );
        let own = h.own();
        assert_eq!(own.len(), 1);
        assert_eq!(
            (own[0].https_port, own[0].service.as_str()),
            (443, "http://127.0.0.1:3000")
        );
        assert!(h
            .calls()
            .contains("serve --bg --yes --https=443 http://127.0.0.1:3000"));
    }

    #[test]
    fn a_lost_publish_that_applied_is_found_in_the_fresh_read() {
        let h = harness();
        h.mode("lost-after");
        let ports = [port_t(3000)];
        let done = match h
            .runtime
            .publish(Actor::User, &h.remote, &ports[0], &ports, false)
        {
            Ok(done) => done,
            Err(trouble) => panic!("publish failed: {}", trouble.error),
        };
        assert_eq!(done.result, ActionResult::Done);
        assert_eq!(done.detail.as_deref(), Some("https://box.tail1.ts.net/"));
        assert_eq!(h.own().len(), 1);
    }

    #[test]
    fn a_lost_take_back_keeps_its_record_and_is_unconfirmed_not_a_refusal() {
        let h = harness();
        published_record(&h, 3000);
        h.mode("lost-before");
        let err = h
            .runtime
            .stop_address(Actor::User, h.remote.id, "serve:https://box.tail1.ts.net/")
            .unwrap_err();
        assert!(matches!(err, AppError::RemoteUnavailable { .. }), "{err:?}");
        assert_eq!(h.own().len(), 1);
        assert_eq!(live_activity(&h).result, ActionResult::Unconfirmed);
        assert!(h.calls().contains("--set-path=/ off"));
    }

    #[test]
    fn two_publishes_on_one_remote_take_turns_and_pick_different_ports() {
        let h = harness();
        h.mode("slow");
        let ports = [port_t(3000), port_t(4000)];
        let barrier = Barrier::new(2);
        let (first, second) = thread::scope(|scope| {
            let one = scope.spawn(|| {
                barrier.wait();
                h.runtime
                    .publish(Actor::User, &h.remote, &ports[0], &ports, false)
            });
            let two = scope.spawn(|| {
                barrier.wait();
                h.runtime
                    .publish(Actor::User, &h.remote, &ports[1], &ports, false)
            });
            (one.join().unwrap(), two.join().unwrap())
        });
        match (first, second) {
            (Ok(_), Ok(_)) => {}
            (Err(trouble), _) | (_, Err(trouble)) => {
                panic!("publish failed: {}", trouble.error)
            }
        }
        let mut used: Vec<u16> = h.own().iter().map(|own| own.https_port).collect();
        used.sort_unstable();
        assert_eq!(used, [443, 8443]);
        let calls = h.calls();
        let mutations: Vec<&str> = calls.lines().filter(|line| line.contains("--bg")).collect();
        assert_eq!(mutations.len(), 2, "{calls}");
        assert!(
            mutations.iter().any(|line| line.contains("--https=443 ")),
            "{calls}"
        );
        assert!(
            mutations.iter().any(|line| line.contains("--https=8443 ")),
            "{calls}"
        );
    }

    #[test]
    fn permission_is_checked_again_right_before_publish_changes_the_server() {
        let h = harness();
        h.allow_private_tunnels();
        h.mode("pause");
        let ports = [port_t(3000)];
        let result = thread::scope(|scope| {
            let call = scope.spawn(|| {
                h.runtime
                    .publish(Actor::Agent, &h.remote, &ports[0], &ports, false)
            });
            h.wait_for("paused");
            h.runtime
                .set_remote_agent_access(h.remote.id, RemoteAgentAccess::default())
                .unwrap();
            fs::write(h.tmp.path().join("resume"), b"").unwrap();
            call.join().unwrap()
        });
        let trouble = match result {
            Ok(_) => panic!("publish ran without permission"),
            Err(trouble) => trouble,
        };
        assert!(
            matches!(trouble.error, AppError::RemoteAccessDenied(_)),
            "{:?}",
            trouble.error
        );
        assert!(h.own().is_empty());
        assert!(
            !h.calls().lines().any(|line| line.contains("--bg")),
            "{}",
            h.calls()
        );
    }

    #[test]
    fn permission_is_checked_again_right_before_stop_address_changes_the_server() {
        let h = harness();
        published_record(&h, 3000);
        h.allow_private_tunnels();
        h.mode("pause");
        let result = thread::scope(|scope| {
            let call = scope.spawn(|| {
                h.runtime
                    .stop_address(Actor::Agent, h.remote.id, "serve:https://box.tail1.ts.net/")
            });
            h.wait_for("paused");
            h.runtime
                .set_remote_agent_access(h.remote.id, RemoteAgentAccess::default())
                .unwrap();
            fs::write(h.tmp.path().join("resume"), b"").unwrap();
            call.join().unwrap()
        });
        let err = result.unwrap_err();
        assert!(matches!(err, AppError::RemoteAccessDenied(_)), "{err:?}");
        assert_eq!(h.own().len(), 1);
        assert!(
            !h.calls().lines().any(|line| line.contains("--set-path=")),
            "{}",
            h.calls()
        );
    }
}
