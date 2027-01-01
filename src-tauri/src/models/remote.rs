//! What LocalDeck knows about another machine. Kept apart from the local models on purpose: a remote
//! process id must never be mistaken for one of this machine.

use super::{
    ContainerInfo, Controls, HostCapabilities, LaunchProfile, PrimaryCommand, RemoteAgentAccess,
    RuntimeStatus, ServiceUnit, Tunnel, TunnelProvider, TunnelReach, TunnelTool,
};
use serde::{Deserialize, Serialize};

/// Database identity of a remote.
pub type RemoteId = i64;

/// A server the user added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    #[cfg_attr(test, ts(type = "number"))]
    pub id: RemoteId,
    /// What `ssh` is called with: an alias from its config, or `user@host`.
    pub target: String,
    /// The server's own host name, as it was when it was added.
    pub name: String,
    /// What the user calls it; shown instead of `name`.
    pub alias: Option<String>,
    pub agent_access: RemoteAgentAccess,
}

/// A host from the user's SSH config that could be added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteCandidate {
    pub target: String,
    pub host_name: String,
    pub user: Option<String>,
    /// What Tailscale says; `None` for a host outside the tailnet.
    pub online: Option<bool>,
    pub added: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteProcess {
    pub pid: u32,
    pub name: String,
    /// The systemd service it belongs to, such as `web.service`.
    pub service: Option<String>,
    #[cfg_attr(test, ts(type = "number"))]
    pub memory_bytes: u64,
    /// Of one core; `None` until it has been looked at twice.
    pub cpu_percent: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteProject {
    /// Stable while the project stays where it is.
    pub id: String,
    /// The user's name for it, or else the detected one.
    pub name: String,
    pub detected_name: String,
    pub favorite: bool,
    /// `None` for a container without a known folder.
    pub root_path: Option<String>,
    /// `stopped` for one that is remembered, or whose containers and units all rest.
    pub status: RuntimeStatus,
    /// Listening on the server, ascending.
    pub ports: Vec<u16>,
    /// The address to open: published, with something listening behind it.
    pub url: Option<String>,
    pub processes: Vec<RemoteProcess>,
    pub containers: Vec<ContainerInfo>,
    pub units: Vec<ServiceUnit>,
    /// Of its processes and of the containers that can be seen.
    #[cfg_attr(test, ts(type = "number"))]
    pub memory_bytes: u64,
    /// Of one core; `None` until it has been looked at twice.
    pub cpu_percent: Option<f32>,
    /// For the project as a whole.
    pub controls: Controls,
    /// What `start` runs for a project without containers and units.
    pub primary_command: Option<PrimaryCommand>,
    pub launch_profiles: Vec<LaunchProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemotePort {
    pub id: String,
    pub port: u16,
    pub addresses: Vec<String>,
    /// Name of the process or container; `None` when the account may not see it.
    pub owner: Option<String>,
    pub project_id: Option<String>,
    /// Answers on the server's loopback, where tunnels look for it.
    pub on_loopback: bool,
}

/// An address published with Tailscale Serve or Funnel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteAddress {
    pub id: String,
    pub url: String,
    pub reach: TunnelReach,
    /// Where it leads on the server, such as `http://127.0.0.1:3000`.
    pub service: String,
    pub local_port: Option<u16>,
    /// Whether something listens on `local_port`; `None` when that can't be told.
    pub listening: Option<bool>,
    pub project_id: Option<String>,
    /// Published by LocalDeck, which can take it back. Anyone else's is left alone.
    pub managed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteSnapshot {
    #[cfg_attr(test, ts(type = "number"))]
    pub remote_id: RemoteId,
    pub host_name: String,
    pub capabilities: HostCapabilities,
    /// Favourites first, then what runs, then by name.
    pub projects: Vec<RemoteProject>,
    /// Every service that belongs to a project, that the user set up, or that holds a port.
    pub units: Vec<ServiceUnit>,
    /// Ascending.
    pub ports: Vec<RemotePort>,
    /// Kept by Tailscale on the server.
    pub addresses: Vec<RemoteAddress>,
    /// Named tunnels set up on the server, and those that someone else runs there. What LocalDeck
    /// runs is in `AppSnapshot::tunnels`, with this remote's id.
    pub tunnels: Vec<Tunnel>,
    pub cloudflared: TunnelTool,
    pub tailscale: TunnelTool,
    /// What could not be read, one sentence each.
    pub notes: Vec<String>,
    /// Epoch milliseconds.
    #[cfg_attr(test, ts(type = "number"))]
    pub checked_at: i64,
}

/// What the Share dialog asks for on a remote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteShareRequest {
    pub port_id: String,
    /// Any provider but `cloudflareNamed`.
    pub provider: TunnelProvider,
    /// Quick tunnels only; empty means public.
    pub allowed_emails: Vec<String>,
    /// Quick tunnels only.
    pub local_host_header: bool,
    /// SSH only: the port to open here. Without one, the same number if it is free, or the next.
    pub local_port: Option<u16>,
}
