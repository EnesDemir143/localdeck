//! What agents may do on one remote, and what was done there.

use super::ActionResult;
use serde::{Deserialize, Serialize};

/// Switches for agents only; the user's own actions are never limited by them. They narrow
/// `Settings::agent_access`, which has to be `control` as well.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", default)]
pub struct RemoteAgentAccess {
    pub read_logs: bool,
    /// Start, stop and restart.
    pub control: bool,
    /// Open a port of the remote on this machine through SSH.
    pub forward_ports: bool,
    /// Tailscale Serve, and named tunnels that are set up on the server.
    pub private_tunnels: bool,
    /// Tailscale Funnel and quick tunnels.
    pub public_tunnels: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum RemoteActivityKind {
    Started,
    Stopped,
    Restarted,
    ForceStopped,
    Shared,
    SharingStopped,
    PortOpened,
    PortClosed,
}

/// One action LocalDeck took on a remote. No command lines, environment or output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemoteActivityEvent {
    #[cfg_attr(test, ts(type = "number"))]
    pub id: i64,
    pub kind: RemoteActivityKind,
    /// Name of the project, container, unit or address.
    pub target: String,
    pub project_id: Option<String>,
    pub result: ActionResult,
    /// One sentence, when there is more to say.
    pub detail: Option<String>,
    /// Asked for by an agent through MCP.
    pub by_agent: bool,
    #[cfg_attr(test, ts(type = "number"))]
    pub created_at: i64,
}
