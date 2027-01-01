//! Tools that change something on a remote server. Every one calls the same `Runtime` methods as
//! the app, as [`Actor::Agent`], so the per-server switches are enforced there on every call.

use super::{
    find_remote, find_remote_port, find_remote_project, find_remote_service, listed, same_name,
    Tools, FRESH,
};
use crate::error::{AppError, AppResult};
use crate::mcp::view::{RemoteAction, RemoteOutcome};
use crate::models::{
    ActionResult, ControlAction, ControlTarget, RemoteProject, RemoteShareRequest, Tunnel,
    TunnelProvider,
};
use crate::services::remote::{Actor, Permission, TunnelOutcome};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::{self, JsonSchema};
use rmcp::{tool, tool_router, Json};
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
struct StartRemoteProject {
    /// Id, alias, name or SSH target of the saved remote.
    remote: String,
    /// Id, name, or absolute folder of a project on the server.
    project: String,
    /// Name of a launch profile. Default: the project's start command.
    profile: Option<String>,
    /// Port to start it on. Default: what the project itself uses.
    port: Option<u16>,
}

#[derive(Deserialize, JsonSchema)]
struct RemoteProjectRef {
    /// Id, alias, name or SSH target of the saved remote.
    remote: String,
    /// Id, name, or absolute folder of a project on the server.
    project: String,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum ServiceAction {
    Start,
    Stop,
    Restart,
}

impl From<ServiceAction> for ControlAction {
    fn from(action: ServiceAction) -> Self {
        match action {
            ServiceAction::Start => Self::Start,
            ServiceAction::Stop => Self::Stop,
            ServiceAction::Restart => Self::Restart,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct ControlRemoteService {
    /// Id, alias, name or SSH target of the saved remote.
    remote: String,
    /// Id or unambiguous name of a container or systemd service.
    service: String,
    /// Start, stop or restart it. Force stop is not offered.
    action: ServiceAction,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
enum ShareProvider {
    /// Tailscale Serve: reachable on the user's tailnet only.
    Serve,
    /// Tailscale Funnel: reachable by anyone on the internet.
    Funnel,
    /// Cloudflare Quick Tunnel: reachable by anyone on the internet, and lives while LocalDeck does.
    Quick,
}

impl ShareProvider {
    fn provider(self) -> TunnelProvider {
        match self {
            Self::Serve => TunnelProvider::TailscaleServe,
            Self::Funnel => TunnelProvider::TailscaleFunnel,
            Self::Quick => TunnelProvider::CloudflareQuick,
        }
    }

    fn permission(self) -> Permission {
        match self {
            Self::Serve => Permission::PrivateTunnels,
            Self::Funnel | Self::Quick => Permission::PublicTunnels,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct ShareRemotePort {
    /// Id, alias, name or SSH target of the saved remote.
    remote: String,
    /// The port on the server to share.
    port: u16,
    /// `serve` is for the user's tailnet; `funnel` and `quick` are reachable by anyone on the internet.
    provider: ShareProvider,
    /// Quick tunnels only: visitors with these email addresses confirm one first. Empty means anyone
    /// with the link.
    invited_emails: Option<Vec<String>>,
    /// Quick tunnels only: tell the server it was asked for under its local name.
    local_host_header: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
struct StopRemoteTunnel {
    /// Id, alias, name or SSH target of the saved remote.
    remote: String,
    /// The tunnel's id from `list_remote_tunnels` or an address id from `get_remote`.
    tunnel: String,
}

#[derive(Deserialize, JsonSchema)]
struct ForwardRemotePort {
    /// Id, alias, name or SSH target of the saved remote.
    remote: String,
    /// The port on the server to open on this computer.
    port: u16,
    /// Port to open on this computer. Default: the same number if it is free, or the next.
    local_port: Option<u16>,
}

#[derive(Deserialize, JsonSchema)]
struct StopRemoteForward {
    /// Id, alias, name or SSH target of the saved remote.
    remote: String,
    /// The port on the server whose forward to close. Pass this or `tunnel`.
    port: Option<u16>,
    /// The tunnel id returned by `forward_remote_port`. Pass this or `port`.
    tunnel: Option<String>,
}

#[tool_router(router = remote_control_tools, vis = "pub(super)")]
impl Tools {
    /// Start a project on a remote server and wait until the server shows it running, ended, or
    /// the wait times out. Requires the server's "Start, stop and restart" permission for agents.
    /// Nothing is forced.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = false,
        open_world_hint = true
    ))]
    async fn start_remote_project(
        &self,
        Parameters(wanted): Parameters<StartRemoteProject>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &wanted.remote)?;
            runtime.allow_on_remote(Actor::Agent, remote.id, Permission::Control)?;
            let snapshot = runtime.refresh_remote(remote.id)?;
            let project = find_remote_project(&snapshot, &wanted.project)?;
            let profile = remote_profile_id(project, wanted.profile.as_deref())?;
            let outcome = runtime.start_remote_project(
                Actor::Agent,
                remote.id,
                &project.id,
                profile,
                wanted.port,
            )?;
            Ok(RemoteAction::from_outcome(outcome))
        })
        .await
    }

    /// Stop a project on a remote server, start it again, and wait until the server shows it
    /// running, ended, or the wait times out. Requires the server's "Start, stop and restart"
    /// permission for agents. Nothing is forced.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        open_world_hint = true
    ))]
    async fn restart_remote_project(
        &self,
        Parameters(RemoteProjectRef { remote, project }): Parameters<RemoteProjectRef>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &remote)?;
            runtime.allow_on_remote(Actor::Agent, remote.id, Permission::Control)?;
            let snapshot = runtime.refresh_remote(remote.id)?;
            let project = find_remote_project(&snapshot, &project)?;
            let target = ControlTarget::Project(project.id.clone());
            let outcome =
                runtime.control_remote(Actor::Agent, remote.id, &target, ControlAction::Restart)?;
            Ok(RemoteAction::from_outcome(outcome))
        })
        .await
    }

    /// Ask a project on a remote server to stop and wait for the server to show it stopped.
    /// Requires the server's "Start, stop and restart" permission for agents. Nothing is forced;
    /// a part that ignores the request stays and the outcome is `unconfirmed`.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        idempotent_hint = true,
        open_world_hint = true
    ))]
    async fn stop_remote_project(
        &self,
        Parameters(RemoteProjectRef { remote, project }): Parameters<RemoteProjectRef>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &remote)?;
            runtime.allow_on_remote(Actor::Agent, remote.id, Permission::Control)?;
            let snapshot = runtime.refresh_remote(remote.id)?;
            let project = find_remote_project(&snapshot, &project)?;
            let target = ControlTarget::Project(project.id.clone());
            let outcome =
                runtime.control_remote(Actor::Agent, remote.id, &target, ControlAction::Stop)?;
            Ok(RemoteAction::from_outcome(outcome))
        })
        .await
    }

    /// Start, stop or restart one container or systemd service on a remote server. Requires the
    /// server's "Start, stop and restart" permission for agents. Force stop is not offered, and
    /// nothing is forced.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        open_world_hint = true
    ))]
    async fn control_remote_service(
        &self,
        Parameters(ControlRemoteService {
            remote,
            service,
            action,
        }): Parameters<ControlRemoteService>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &remote)?;
            runtime.allow_on_remote(Actor::Agent, remote.id, Permission::Control)?;
            let snapshot = runtime.refresh_remote(remote.id)?;
            let target = find_remote_service(&snapshot, &service)?;
            let outcome =
                runtime.control_remote(Actor::Agent, remote.id, &target, action.into())?;
            Ok(RemoteAction::from_outcome(outcome))
        })
        .await
    }

    /// Share a port of a remote server. `serve` is reachable on the user's tailnet only; `funnel`
    /// and `quick` are reachable by anyone on the internet. A quick tunnel lives only while
    /// LocalDeck runs; `invited_emails` limits who can open it, otherwise anyone with the link can.
    /// Requires the server's "Private tunnels" permission for `serve`, and "Public exposure" for
    /// `funnel` and `quick`.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        open_world_hint = true
    ))]
    async fn share_remote_port(
        &self,
        Parameters(ShareRemotePort {
            remote,
            port,
            provider,
            invited_emails,
            local_host_header,
        }): Parameters<ShareRemotePort>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &remote)?;
            runtime.allow_on_remote(Actor::Agent, remote.id, provider.permission())?;
            let snapshot = runtime.refresh_remote(remote.id)?;
            let found = find_remote_port(&snapshot, port)?;
            let port_id = found.id.clone();
            let tunnel = runtime.share_remote_port(
                Actor::Agent,
                remote.id,
                RemoteShareRequest {
                    port_id,
                    provider: provider.provider(),
                    allowed_emails: invited_emails.unwrap_or_default(),
                    local_host_header: local_host_header.unwrap_or(false),
                    local_port: None,
                },
            )?;
            Ok(shared(tunnel, port, false))
        })
        .await
    }

    /// Stop a tunnel LocalDeck started for a remote server, or take back an address it published
    /// there. Needs the permission of what was shared: "Private tunnels" for Serve and named
    /// tunnels, "Public exposure" for Funnel and quick tunnels, "SSH port forwarding" for a forward.
    /// LocalDeck leaves addresses and tunnels it did not start alone. When it cannot confirm the
    /// stop, the outcome is `unconfirmed`.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        idempotent_hint = true,
        open_world_hint = true
    ))]
    async fn stop_remote_tunnel(
        &self,
        Parameters(StopRemoteTunnel { remote, tunnel }): Parameters<StopRemoteTunnel>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &remote)?;
            let result = runtime.stop_remote_tunnel(Actor::Agent, remote.id, &tunnel)?;
            Ok(stopped(result))
        })
        .await
    }

    /// Open a port of a remote server on this computer's loopback only (127.0.0.1), through SSH.
    /// Nothing is published to the network; only this computer can reach it. Requires the server's
    /// "SSH port forwarding" permission for agents.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = false,
        open_world_hint = true
    ))]
    async fn forward_remote_port(
        &self,
        Parameters(ForwardRemotePort {
            remote,
            port,
            local_port,
        }): Parameters<ForwardRemotePort>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &remote)?;
            runtime.allow_on_remote(Actor::Agent, remote.id, Permission::ForwardPorts)?;
            let snapshot = runtime.refresh_remote(remote.id)?;
            let found = find_remote_port(&snapshot, port)?;
            let port_id = found.id.clone();
            let tunnel = runtime.share_remote_port(
                Actor::Agent,
                remote.id,
                RemoteShareRequest {
                    port_id,
                    provider: TunnelProvider::SshForward,
                    allowed_emails: Vec::new(),
                    local_host_header: false,
                    local_port,
                },
            )?;
            Ok(shared(tunnel, port, true))
        })
        .await
    }

    /// Close an SSH forward opened for a port of a remote server. Pass `port` (the server's port)
    /// or `tunnel` (the id returned by `forward_remote_port`). Requires the server's "SSH port
    /// forwarding" permission for agents.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        idempotent_hint = true,
        open_world_hint = true
    ))]
    async fn stop_remote_forward(
        &self,
        Parameters(StopRemoteForward {
            remote,
            port,
            tunnel,
        }): Parameters<StopRemoteForward>,
    ) -> Result<Json<RemoteAction>, String> {
        self.run(move |runtime| {
            let remote = find_remote(runtime, &remote)?;
            runtime.allow_on_remote(Actor::Agent, remote.id, Permission::ForwardPorts)?;
            let snapshot = runtime.fresh_snapshot(FRESH);
            let forwards: Vec<&Tunnel> = snapshot
                .tunnels
                .tunnels
                .iter()
                .filter(|tunnel| {
                    tunnel.remote_id == Some(remote.id)
                        && tunnel.provider == TunnelProvider::SshForward
                })
                .collect();
            let found = match (port, tunnel.as_deref()) {
                (Some(_), Some(_)) => {
                    return Err(AppError::InvalidInput(
                        "Pass either port or tunnel, not both.".into(),
                    ))
                }
                (None, None) => {
                    return Err(AppError::InvalidInput(
                        "Pass the server port or the tunnel id of the forward to stop.".into(),
                    ))
                }
                (Some(port), None) => forwards
                    .iter()
                    .find(|tunnel| tunnel.local_port == Some(port)),
                (None, Some(tunnel)) => forwards.iter().find(|found| found.id == tunnel),
            };
            let Some(found) = found else {
                let open = forwards
                    .iter()
                    .filter_map(|tunnel| tunnel.local_port)
                    .map(|port| port.to_string());
                return Err(AppError::InvalidInput(format!(
                    "No forward of this server matches. Open ports: {}",
                    listed(open)
                )));
            };
            let id = found.id.clone();
            let result = runtime.stop_remote_tunnel(Actor::Agent, remote.id, &id)?;
            Ok(stopped(result))
        })
        .await
    }
}

fn remote_profile_id(project: &RemoteProject, wanted: Option<&str>) -> AppResult<Option<String>> {
    let Some(wanted) = wanted else {
        return Ok(None);
    };
    let profiles = &project.launch_profiles;
    let found = profiles.iter().find(|p| same_name(&p.name, wanted));
    found.map(|p| Some(p.id.clone())).ok_or_else(|| {
        let names = listed(profiles.iter().map(|p| p.name.clone()));
        AppError::InvalidInput(format!(
            "{} has no launch profile \"{wanted}\". Its profiles: {names}",
            project.name
        ))
    })
}

fn shared(tunnel: TunnelOutcome, port: u16, forward: bool) -> RemoteAction {
    let confirmed = tunnel.result == ActionResult::Done;
    let message = if !confirmed {
        format!("Port {port} is not confirmed yet. Check `list_remote_tunnels`.")
    } else if forward {
        format!("Port {port} of the server is open on this computer.")
    } else {
        format!("Port {port} of the server is shared.")
    };
    RemoteAction {
        outcome: if confirmed {
            RemoteOutcome::Done
        } else {
            RemoteOutcome::Unconfirmed
        },
        message,
        tunnel: Some(tunnel.id),
        url: tunnel.detail.filter(|_| confirmed),
    }
}

fn stopped(result: ActionResult) -> RemoteAction {
    let (outcome, message) = match result {
        ActionResult::Done => (RemoteOutcome::Done, "The tunnel is stopped."),
        _ => (
            RemoteOutcome::Unconfirmed,
            "The tunnel may still be there. Check `list_remote_tunnels`.",
        ),
    };
    RemoteAction {
        outcome,
        message: message.into(),
        tunnel: None,
        url: None,
    }
}
