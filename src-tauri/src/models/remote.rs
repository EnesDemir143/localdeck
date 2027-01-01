//! What LocalDeck knows about another machine. Kept apart from the local models on purpose: a remote
//! process id must never be mistaken for one of this machine.

use super::{RuntimeStatus, TunnelReach};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteProcess {
    pub pid: u32,
    pub name: String,
    /// The systemd service it belongs to, such as `web.service`.
    pub service: Option<String>,
    #[cfg_attr(test, ts(type = "number"))]
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ContainerState {
    Running,
    /// Running, but its health check fails.
    Unhealthy,
    /// Ended with 0.
    Finished,
    /// Ended otherwise, or restarting.
    Failed,
    /// Created or paused.
    Idle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteContainer {
    pub id: String,
    /// The Compose service, or else the container's name.
    pub name: String,
    pub image: String,
    pub state: ContainerState,
    /// In the engine's own words, such as `Up 9 days (healthy)`.
    pub status: String,
    /// Ports published on the server, ascending.
    pub ports: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteProject {
    /// Stable while the project stays where it is.
    pub id: String,
    pub name: String,
    /// `None` for a container without a known folder.
    pub root_path: Option<String>,
    /// Never `stopped`: what doesn't run is not known.
    pub status: RuntimeStatus,
    /// Listening on the server, ascending.
    pub ports: Vec<u16>,
    /// The address to open: published, with something listening behind it.
    pub url: Option<String>,
    pub processes: Vec<RemoteProcess>,
    pub containers: Vec<RemoteContainer>,
    /// Of `processes`; what containers use is not known.
    #[cfg_attr(test, ts(type = "number"))]
    pub memory_bytes: u64,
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteSnapshot {
    #[cfg_attr(test, ts(type = "number"))]
    pub remote_id: RemoteId,
    pub host_name: String,
    /// By name.
    pub projects: Vec<RemoteProject>,
    /// Ascending.
    pub ports: Vec<RemotePort>,
    pub addresses: Vec<RemoteAddress>,
    /// What could not be read, one sentence each.
    pub notes: Vec<String>,
    /// Epoch milliseconds.
    #[cfg_attr(test, ts(type = "number"))]
    pub checked_at: i64,
}
