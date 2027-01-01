use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum TunnelProvider {
    CloudflareQuick,
    CloudflareNamed,
    TailscaleServe,
    TailscaleFunnel,
    /// A port of a remote on this machine, through SSH.
    SshForward,
}

/// Who can open the address, as far as LocalDeck can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum TunnelReach {
    Public,
    /// Visitors confirm an invited email address first.
    Invited,
    Tailnet,
    /// Visitors sign in at Cloudflare Access first. Only said after it has been checked.
    Access,
    /// Nobody but this machine.
    ThisDevice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum TunnelStatus {
    /// Started, but the provider hasn't confirmed a connection (or has lost it).
    Connecting,
    Active,
    Stopping,
    /// A named tunnel that isn't running on this machine.
    Stopped,
    /// Ended without having been asked to; `Tunnel::error` says why.
    Failed,
}

/// One address of a tunnel and the local service behind it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TunnelRoute {
    pub url: String,
    /// Where it leads, such as `http://localhost:3000`.
    pub service: String,
    /// The port of `service`, when it is on this machine.
    pub local_port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Tunnel {
    pub id: String,
    /// The remote it runs on or leads to; `None` is this machine. Ports are those of that machine.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub remote_id: Option<super::RemoteId>,
    pub provider: TunnelProvider,
    /// Named tunnels only.
    pub name: Option<String>,
    pub status: TunnelStatus,
    pub reach: TunnelReach,
    /// Empty until an address is known.
    pub routes: Vec<TunnelRoute>,
    /// The shared local port, known before there is an address.
    pub local_port: Option<u16>,
    /// Started by this LocalDeck. Anything else is stopped only after asking.
    pub managed: bool,
    pub can_start: bool,
    pub can_stop: bool,
    /// Connected from another machine: running it here too would split its visitors.
    pub runs_elsewhere: bool,
    pub allowed_emails: Vec<String>,
    /// One sentence; set when `status` is `failed`.
    pub error: Option<String>,
    /// The tailnet has to allow this first; `open_tunnel_setup` opens the page.
    pub needs_setup: bool,
    #[cfg_attr(test, ts(type = "number | null"))]
    pub started_at: Option<i64>,
    pub has_log: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ToolState {
    /// Not looked for yet.
    Unknown,
    Missing,
    /// Installed, but signed out or switched off.
    NotReady,
    Ready,
}

/// Whether the browser can sign a tool in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum SignIn {
    /// Signed in already, or not something LocalDeck can start.
    #[default]
    NotNeeded,
    Possible,
    /// The user has the page open in the browser.
    Waiting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum TunnelToolId {
    Cloudflared,
    Tailscale,
}

/// A command-line tool LocalDeck uses but doesn't ship.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TunnelTool {
    pub state: ToolState,
    pub version: Option<String>,
    /// What is missing, in one sentence.
    pub message: Option<String>,
    /// A command the user can run to fix it. Shown, never run.
    pub fix_command: Option<String>,
    /// Of `cloudflared`: to the Cloudflare account, which only an own domain needs.
    pub sign_in: SignIn,
    /// Why the last sign-in did not work.
    pub sign_in_error: Option<String>,
}

impl Default for TunnelTool {
    fn default() -> Self {
        Self {
            state: ToolState::Unknown,
            version: None,
            message: None,
            fix_command: None,
            sign_in: SignIn::NotNeeded,
            sign_in_error: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TunnelOverview {
    /// Running ones first, then by name or port.
    pub tunnels: Vec<Tunnel>,
    pub cloudflared: TunnelTool,
    pub tailscale: TunnelTool,
    /// Whether named tunnels were looked up at the Cloudflare account; without that, only those with
    /// credentials on this machine are listed.
    pub account_checked: bool,
}

/// What the Share dialog asks for. The address to share comes from the port, never from the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ShareRequest {
    pub port_id: String,
    /// Any provider but `cloudflareNamed`.
    pub provider: TunnelProvider,
    /// Quick tunnels only; empty means public.
    pub allowed_emails: Vec<String>,
    /// Quick tunnels only: tell the server it was asked for under its local name.
    pub local_host_header: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TunnelLogLine {
    /// Grows by one per line of a tunnel, also across lines already dropped.
    pub number: u32,
    #[cfg_attr(test, ts(type = "number"))]
    pub at: i64,
    pub level: LogLevel,
    pub text: String,
}

/// An address on the user's own domain, before anything is connected to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DomainCheck {
    pub host_name: String,
    /// Opening it without signing in leads to Cloudflare Access.
    pub protected: bool,
    /// What the address answered instead, in one sentence.
    pub message: Option<String>,
    #[cfg_attr(test, ts(type = "number"))]
    pub checked_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DomainShareRequest {
    pub port_id: String,
    /// One that `prepare_domain` has reserved.
    pub host_name: String,
    /// Only share while Cloudflare Access protects it. `false` is for anyone with the link.
    pub protected: bool,
    pub local_host_header: bool,
}
