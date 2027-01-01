use serde::{Deserialize, Serialize};

/// What coding agents may do through MCP.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum AgentAccess {
    #[default]
    Off,
    /// Look at projects, ports, logs and remotes.
    Read,
    /// Also start, restart and stop projects on this machine.
    Control,
}

/// What a user needs to connect an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AgentSetup {
    /// The program an agent's application starts.
    pub program: String,
    pub args: Vec<String>,
    /// Agents can connect right now.
    pub listening: bool,
    /// Why they can't although access is on.
    pub error: Option<String>,
}
