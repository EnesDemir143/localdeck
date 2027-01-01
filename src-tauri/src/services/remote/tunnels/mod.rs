//! Sharing a port of a remote, and opening one on this machine.
//!
//! `forward` and `cloudflared` are runs of the local supervisor: a child `ssh` that ends with
//! LocalDeck. What `serve` publishes stays on the server until it is taken back, so LocalDeck keeps a
//! record of it there. This file decides who may do it, and notes how it went.

mod cloudflared;
mod forward;
mod serve;

use super::access::{Actor, Permission};
use super::activity::NewRemoteActivity;
use crate::error::{AppError, AppResult};
use crate::models::{
    ActionResult, Remote, RemoteActivityKind, RemoteId, RemotePort, RemoteShareRequest, Tunnel,
    TunnelProvider, TunnelStatus,
};
use crate::services::runtime::{lock, unix_ms, Runtime};
use crate::services::tunnels::cloudflared::clean_emails;
use crate::services::tunnels::qr;
use crate::services::tunnels::run::Run;
use crate::services::tunnels::types::ToolCommand;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// Longer than the supervisor waits before it kills a child.
const STOP_TIMEOUT: Duration = Duration::from_secs(8);

/// How something went that was tried on the server.
#[derive(Debug)]
pub struct Done {
    /// Of the tunnel or address.
    pub id: String,
    pub result: ActionResult,
    pub detail: Option<String>,
}

impl Done {
    fn well(id: String, detail: Option<String>) -> Self {
        Self {
            id,
            result: ActionResult::Done,
            detail,
        }
    }
}

struct Trouble {
    /// `Failed`, or `Unconfirmed` when nobody knows.
    result: ActionResult,
    error: AppError,
}

impl From<AppError> for Trouble {
    fn from(error: AppError) -> Self {
        Self {
            result: ActionResult::Failed,
            error,
        }
    }
}

type Attempt = Result<Done, Trouble>;

/// What the activity says an attempt was about.
struct About {
    kind: RemoteActivityKind,
    target: String,
    project_id: Option<String>,
}

/// As in the table of the design: a named tunnel was set up by the user, for whom it is meant.
fn permission(provider: TunnelProvider) -> Permission {
    match provider {
        TunnelProvider::SshForward => Permission::ForwardPorts,
        TunnelProvider::TailscaleServe | TunnelProvider::CloudflareNamed => {
            Permission::PrivateTunnels
        }
        TunnelProvider::TailscaleFunnel | TunnelProvider::CloudflareQuick => {
            Permission::PublicTunnels
        }
    }
}

fn kind(provider: TunnelProvider, opens: bool) -> RemoteActivityKind {
    match (provider, opens) {
        (TunnelProvider::SshForward, true) => RemoteActivityKind::PortOpened,
        (TunnelProvider::SshForward, false) => RemoteActivityKind::PortClosed,
        (_, true) => RemoteActivityKind::Shared,
        (_, false) => RemoteActivityKind::SharingStopped,
    }
}

fn port_name(port: u16) -> String {
    format!("Port {port}")
}

/// The name under which `port` answers on the server itself: the address most programs use, or
/// `localhost` for one that only listens on IPv6.
fn loopback_host(port: &RemotePort) -> Option<&'static str> {
    let mut only_v6 = None;
    for address in &port.addresses {
        // `ss` prints `*` for both families.
        if address == "*" {
            return Some("127.0.0.1");
        }
        match address.parse().map(|ip: IpAddr| ip.to_canonical()) {
            Ok(IpAddr::V4(ip)) if ip == Ipv4Addr::LOCALHOST || ip.is_unspecified() => {
                return Some("127.0.0.1");
            }
            Ok(IpAddr::V6(ip)) if ip.is_loopback() || ip.is_unspecified() => {
                only_v6 = Some("localhost");
            }
            _ => {}
        }
    }
    only_v6
}

/// For the tools that run on the server.
fn needs_loopback(port: &RemotePort) -> AppResult<&'static str> {
    loopback_host(port).ok_or_else(|| {
        AppError::InvalidInput(format!(
            "Port {} doesn't answer on the server itself, so it can only be opened on this computer",
            port.port
        ))
    })
}

impl Runtime {
    /// Returns the id of the new tunnel, or of the address for Serve and Funnel, once it works. One
    /// that takes longer stays in the list.
    pub fn share_remote_port(
        &self,
        actor: Actor,
        id: RemoteId,
        request: RemoteShareRequest,
    ) -> AppResult<Done> {
        let provider = request.provider;
        if provider == TunnelProvider::CloudflareNamed {
            return Err(AppError::InvalidInput(
                "A port can't be shared with a named tunnel".into(),
            ));
        }
        self.allow_on_remote(actor, id, permission(provider))?;
        let emails = clean_emails(&request.allowed_emails)?;
        // Ignoring them would show the page to more people than intended.
        if !emails.is_empty() && provider != TunnelProvider::CloudflareQuick {
            return Err(AppError::InvalidInput(
                "Only a Quick Tunnel can be limited to invited emails".into(),
            ));
        }
        let snapshot = self.refresh_remote(id)?;
        let port = snapshot.ports.iter().find(|p| p.id == request.port_id);
        let port = port.ok_or_else(|| AppError::PortNotFound {
            id: request.port_id.clone(),
        })?;
        let remote = self.allow_on_remote(actor, id, permission(provider))?;
        let attempt = match provider {
            TunnelProvider::SshForward => self.forward_port(&remote, port, request.local_port),
            TunnelProvider::TailscaleServe | TunnelProvider::TailscaleFunnel => {
                let public = provider == TunnelProvider::TailscaleFunnel;
                self.publish(actor, &remote, port, &snapshot.ports, public)
            }
            TunnelProvider::CloudflareQuick | TunnelProvider::CloudflareNamed => {
                self.quick_tunnel(&remote, port, emails, request.local_host_header)
            }
        };
        let about = About {
            kind: kind(provider, true),
            target: port_name(port.port),
            project_id: port.project_id.clone(),
        };
        self.note(actor, id, about, attempt)
    }

    /// Runs a named tunnel that is set up on the server.
    pub fn run_remote_tunnel(&self, actor: Actor, id: RemoteId, tunnel: &str) -> AppResult<()> {
        let provider = TunnelProvider::CloudflareNamed;
        self.allow_on_remote(actor, id, permission(provider))?;
        let snapshot = self.refresh_remote(id)?;
        let remote = self.allow_on_remote(actor, id, permission(provider))?;
        let found = snapshot.tunnels.iter();
        let mut found = found.filter(|t| t.provider == provider && t.id == tunnel);
        let tunnel = found.next().ok_or_else(|| AppError::TunnelNotFound {
            id: tunnel.to_string(),
        })?;
        let about = About {
            kind: kind(provider, true),
            target: tunnel.name.clone().unwrap_or_else(|| tunnel.id.clone()),
            project_id: None,
        };
        let attempt = self.named_tunnel(&remote, tunnel);
        self.note(actor, id, about, attempt).map(drop)
    }

    /// Stops a tunnel or takes back an address that LocalDeck published there.
    pub fn stop_remote_tunnel(
        &self,
        actor: Actor,
        id: RemoteId,
        tunnel: &str,
    ) -> AppResult<ActionResult> {
        // Where there is nothing, an agent only learns that.
        self.remote(id)?;
        let run = {
            let state = lock(&self.tunnels.state);
            let mut runs = state.runs.iter();
            let run = runs.find(|run| run.remote_id == Some(id) && run.id == tunnel);
            run.map(|run| {
                let port = || run.local_port.map(port_name);
                let target = run.name.clone().or_else(port);
                (
                    run.serial,
                    run.provider,
                    run.has_failed(),
                    target.unwrap_or_default(),
                )
            })
        };
        let Some((serial, provider, has_failed, target)) = run else {
            return self.stop_address(actor, id, tunnel);
        };
        self.allow_on_remote(actor, id, permission(provider))?;
        self.tunnels.discard(serial);
        if has_failed {
            return Ok(ActionResult::Done);
        }
        let gone = self.tunnels.wait_for(STOP_TIMEOUT, |state| {
            let there = state.runs.iter().any(|run| run.serial == serial);
            (!there).then_some(())
        });
        let about = About {
            kind: kind(provider, false),
            target,
            project_id: None,
        };
        let attempt = Ok(Done {
            id: tunnel.to_string(),
            result: match gone {
                Some(()) => ActionResult::Done,
                None => ActionResult::Unconfirmed,
            },
            detail: None,
        });
        self.note(actor, id, about, attempt).map(|done| done.result)
    }

    /// An address of the last snapshot as a QR code: an SVG `data:` URL.
    pub fn remote_address_qr(&self, id: RemoteId, address: &str) -> AppResult<String> {
        let visit = lock(&self.remotes.visits).get(&id).cloned();
        let visit = visit.ok_or(AppError::RemoteNotFound { id })?;
        let snapshot = lock(&visit.state).snapshot.clone();
        let mut known = snapshot.iter().flat_map(|snapshot| &snapshot.addresses);
        let known = known
            .find(|known| known.id == address)
            .ok_or_else(|| AppError::InvalidInput("This address is no longer published".into()))?;
        qr::data_url(&known.url)
    }

    /// One of the last snapshots' own tunnels, by its id.
    pub(crate) fn tunnel_seen_on_remote(&self, id: &str) -> Option<Tunnel> {
        let visits: Vec<_> = lock(&self.remotes.visits).values().cloned().collect();
        visits.iter().find_map(|visit| {
            let snapshot = lock(&visit.state).snapshot.clone()?;
            snapshot.tunnels.iter().find(|t| t.id == id).cloned()
        })
    }

    fn note(&self, actor: Actor, id: RemoteId, about: About, attempt: Attempt) -> AppResult<Done> {
        let (result, detail, answer) = match attempt {
            Ok(done) => (done.result, done.detail.clone(), Ok(done)),
            Err(trouble) => {
                let detail = Some(trouble.error.to_string());
                (trouble.result, detail, Err(trouble.error))
            }
        };
        let activity = NewRemoteActivity {
            actor,
            kind: about.kind,
            target: about.target,
            project_id: about.project_id,
            result,
            detail,
        };
        self.record_remote_activity(id, activity);
        answer
    }

    /// Lists a run on or to `remote` in place of a failed one like it. With an `id` there can be one
    /// run with that, otherwise one for each port and provider. Returns its serial number and id.
    fn list_run(
        &self,
        remote: &Remote,
        provider: TunnelProvider,
        id: Option<&str>,
        fill: impl FnOnce(&mut Run),
    ) -> AppResult<(u64, String)> {
        let mut state = lock(&self.tunnels.state);
        let serial = state.next_serial();
        let new_id = id.map_or_else(|| format!("share:{serial}"), str::to_string);
        let mut run = Run::new(serial, new_id.clone(), provider, unix_ms());
        run.remote_id = Some(remote.id);
        fill(&mut run);
        let port = run.local_port;
        let same = |other: &Run| match (id, port) {
            (None, Some(port)) => other.is_share_of(Some(remote.id), provider, port),
            _ => other.id == new_id,
        };
        if state.runs.iter().any(|run| same(run) && !run.has_failed()) {
            return Err(AppError::InvalidInput(match (provider, port) {
                (TunnelProvider::SshForward, Some(port)) => {
                    format!("Port {port} of this server is already open on this computer")
                }
                (_, Some(port)) => format!("Port {port} is already shared this way"),
                _ => "This tunnel already runs on the server".to_string(),
            }));
        }
        state.runs.retain(|run| !same(run));
        state.add(run)?;
        Ok((serial, new_id))
    }

    /// Starts the tool of a listed run and waits until it is connected. One that fails right away is
    /// taken off the list again, as the caller gets the reason.
    fn run_tool(
        &self,
        (serial, id): (u64, String),
        command: &ToolCommand,
        timeout: Duration,
    ) -> Attempt {
        self.tunnels.start(serial, command)?;
        let settled = self.tunnels.wait_for(timeout, |state| {
            let Some(run) = state.runs.iter().find(|run| run.serial == serial) else {
                return Some(Err(AppError::Cancelled));
            };
            match run.status() {
                TunnelStatus::Connecting => None,
                TunnelStatus::Stopping => Some(Err(AppError::Cancelled)),
                TunnelStatus::Failed => Some(Err(failure(run))),
                _ => Some(Ok(run.routes.first().map(|route| route.url.clone()))),
            }
        });
        match settled {
            Some(Ok(url)) => Ok(Done::well(id, url)),
            Some(Err(error)) => {
                self.tunnels.discard(serial);
                Err(error.into())
            }
            None => Ok(Done {
                id,
                result: ActionResult::Unconfirmed,
                detail: Some("It is still connecting".into()),
            }),
        }
    }
}

fn failure(run: &Run) -> AppError {
    AppError::ToolUnavailable(run.error().unwrap_or("This tunnel has ended").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::project_detector::DetectorConfig;
    use crate::engine::Engine;
    use crate::persistence::Database;

    pub fn port(port: u16, addresses: &[&str]) -> RemotePort {
        RemotePort {
            id: format!("tcp:{port}::"),
            port,
            addresses: addresses.iter().map(|a| a.to_string()).collect(),
            owner: None,
            project_id: None,
            on_loopback: true,
        }
    }

    #[test]
    fn a_port_is_reached_where_it_really_answers() {
        for (addresses, host) in [
            (&["127.0.0.1"][..], Some("127.0.0.1")),
            (&["10.0.0.5", "0.0.0.0"], Some("127.0.0.1")),
            (&["*"], Some("127.0.0.1")),
            (&["::ffff:127.0.0.1"], Some("127.0.0.1")),
            (&["::1", "127.0.0.1"], Some("127.0.0.1")),
            (&["::1"], Some("localhost")),
            (&["::"], Some("localhost")),
            // The resolver of systemd: a loopback address, but not the one tools try.
            (&["127.0.0.53"], None),
            (&["100.64.0.1", "nonsense"], None),
        ] {
            assert_eq!(loopback_host(&port(80, addresses)), host, "{addresses:?}");
        }
    }

    #[test]
    fn the_same_port_here_and_on_two_remotes_is_three_ports() {
        let mut db = Database::open_in_memory().unwrap();
        let mut add = |target| db.insert_remote(target, target, "m", 1).unwrap().unwrap();
        let (one, two) = (add("one"), add("two"));
        let runtime = Runtime::new(db, Engine::new(DetectorConfig::default())).unwrap();
        let quick = TunnelProvider::CloudflareQuick;
        {
            let mut state = lock(&runtime.tunnels.state);
            let serial = state.next_serial();
            let mut local = Run::new(serial, "share:1".into(), quick, 1);
            local.local_port = Some(3000);
            state.add(local).unwrap();
        }
        let list = |remote, provider| {
            runtime.list_run(remote, provider, None, |run| run.local_port = Some(3000))
        };
        let (_, first) = list(&one, quick).unwrap();
        list(&two, quick).unwrap();
        list(&one, TunnelProvider::SshForward).unwrap();
        assert!(matches!(list(&one, quick), Err(AppError::InvalidInput(_))));

        runtime.tunnels.end_remote(one.id);
        let state = lock(&runtime.tunnels.state);
        for run in &state.runs {
            assert_eq!(run.stop_requested, run.remote_id == Some(one.id));
        }
        assert!(state.runs.iter().any(|run| run.id == first));
    }
}
