//! What the supervisor and the two providers share.

use crate::models::{TunnelReach, TunnelRoute, TunnelTool};
use std::ffi::OsString;
use std::path::PathBuf;

/// Where the tools and their files are. Replaced in tests.
#[derive(Debug, Clone, Default)]
pub struct ToolPaths {
    pub cloudflared: Option<PathBuf>,
    pub tailscale: Option<PathBuf>,
    /// `~/.cloudflared`.
    pub cloudflared_dir: Option<PathBuf>,
}

/// A tool invocation: never through a shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCommand {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(&'static str, &'static str)>,
    /// For a tool on a remote: what its script reads first. The input stays open after that, and
    /// the script ends the tool when it closes.
    pub input: Option<Vec<u8>>,
}

/// What one line of a tool's output means for its tunnel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// The address, before or after the connection is up.
    Url(String),
    /// The connection with this index came up / went away. Either may be said twice in a row.
    Connected(u8),
    Disconnected(u8),
    /// The routes as configured at the provider; replaces the known ones.
    Routes(Vec<TunnelRoute>),
    /// The tailnet has to allow this first, at this address.
    Setup(String),
}

/// A named tunnel as far as files and the account tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedTunnel {
    /// UUID.
    pub id: String,
    pub name: String,
    /// From the local config; empty when it is configured at Cloudflare.
    pub routes: Vec<TunnelRoute>,
    /// The local `config.yml` is about this tunnel.
    pub in_local_config: bool,
    /// Its credentials file is on this machine; it can't be run without one.
    pub has_credentials: bool,
    /// Connections Cloudflare reports, from any machine.
    pub edge_connections: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudflaredFacts {
    pub tool: TunnelTool,
    pub named: Vec<NamedTunnel>,
    pub account_checked: bool,
}

/// A running `cloudflared tunnel` that LocalDeck didn't start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudflaredProcess {
    pub pid: u32,
    pub started_at: Option<i64>,
    pub kind: CloudflaredKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudflaredKind {
    /// `--url <service>`.
    Quick { service: String },
    /// `run <name or UUID>`; `None` when the name comes from the config.
    Named { tunnel: Option<String> },
    /// `run --token …`. The token itself is never kept.
    Token,
}

/// What a running cloudflared says about itself on its loopback metrics port.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudflaredMetrics {
    pub quick_hostname: Option<String>,
    pub ready_connections: Option<u32>,
}

/// One web address in the Serve configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServeEntry {
    /// `host.tailnet.ts.net`.
    pub host: String,
    pub port: u16,
    /// `/` or the configured path.
    pub mount: String,
    pub reach: TunnelReach,
    pub route: TunnelRoute,
    /// Held by a running `tailscale serve`; gone when that ends, and can't be switched off.
    pub foreground: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TailscaleFacts {
    pub tool: TunnelTool,
    pub entries: Vec<ServeEntry>,
    /// HTTPS and HTTP ports in use by anything in the configuration, TCP forwards included.
    pub used_ports: Vec<u16>,
}
