//! What can be controlled on a machine: systemd units and containers. The same for a remote and for
//! this machine on Linux.

use serde::{Deserialize, Serialize};

/// Whether something can be done, and if not, why.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Availability {
    pub available: bool,
    /// One sentence; set when it isn't available.
    pub reason: Option<String>,
    /// A command the user can run on that machine to change this. Shown, never run.
    pub fix_command: Option<String>,
}

impl Availability {
    pub fn yes() -> Self {
        Self {
            available: true,
            ..Self::default()
        }
    }

    pub fn no(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
            ..Self::default()
        }
    }

    pub fn fixed_by(mut self, command: impl Into<String>) -> Self {
        self.fix_command = Some(command.into());
        self
    }
}

/// What can be done with one project, container or unit right now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Controls {
    pub start: Availability,
    pub stop: Availability,
    pub restart: Availability,
    pub force_stop: Availability,
    pub logs: Availability,
}

/// What the account may use on the machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct HostCapabilities {
    pub user_units: Availability,
    /// Without a password, which only an administrator's rule allows.
    pub system_units: Availability,
    pub journal: Availability,
    pub docker: Availability,
    pub podman: Availability,
    /// Whether a command can be started so that it outlives the connection.
    pub start_commands: Availability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ContainerEngine {
    Docker,
    Podman,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContainerInfo {
    /// `<engine>:<container id>`, which [`ControlTarget::Container`] takes.
    pub id: String,
    pub engine: ContainerEngine,
    /// The Compose service, or else the container's name.
    pub name: String,
    pub image: String,
    pub state: ContainerState,
    /// In the engine's own words, such as `Up 9 days (healthy)`.
    pub status: String,
    /// Ports published on the machine, ascending.
    pub ports: Vec<u16>,
    /// Of one core; `None` until it has been looked at twice.
    pub cpu_percent: Option<f32>,
    /// `None` when its processes can't be seen.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub memory_bytes: Option<u64>,
    pub controls: Controls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum UnitScope {
    /// Of the account's own service manager.
    User,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum UnitState {
    Running,
    /// Starting, stopping or reloading.
    Changing,
    Stopped,
    Failed,
}

/// A systemd service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ServiceUnit {
    /// `user:web.service` or `system:nginx.service`, which [`ControlTarget::Unit`] takes.
    pub id: String,
    pub scope: UnitScope,
    /// `web.service`.
    pub name: String,
    pub description: String,
    pub state: UnitState,
    /// In systemd's own words, such as `active (running)`.
    pub status: String,
    /// Started by LocalDeck for a project.
    pub managed: bool,
    pub project_id: Option<String>,
    pub cpu_percent: Option<f32>,
    #[cfg_attr(test, ts(type = "number | null"))]
    pub memory_bytes: Option<u64>,
    pub controls: Controls,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", content = "id", rename_all = "camelCase")]
pub enum ControlTarget {
    /// Everything of a project that LocalDeck may control. Remotes only.
    Project(String),
    Container(String),
    Unit(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ControlAction {
    Start,
    Stop,
    Restart,
    /// Ends it at once. Never follows a stop by itself.
    ForceStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ActionResult {
    /// The machine showed the wanted state afterwards.
    Done,
    /// It was asked, but the wanted state wasn't seen: it takes longer, or the connection was lost.
    Unconfirmed,
    Failed,
}

/// How an action went. One that failed is an error instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ActionOutcome {
    pub result: ActionResult,
    /// One sentence.
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ServiceLogLine {
    /// Epoch milliseconds, when the log says.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub at: Option<i64>,
    /// Which part of a project said it; `None` when there is only one.
    pub source: Option<String>,
    pub text: String,
}

/// The end of a log. Known credentials are removed, which can't catch every secret.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ServiceLog {
    /// Oldest first.
    pub lines: Vec<ServiceLogLine>,
    /// There are older lines than these.
    pub more: bool,
}

/// The units and containers of this machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LocalServices {
    pub capabilities: HostCapabilities,
    pub units: Vec<ServiceUnit>,
    pub containers: Vec<ContainerInfo>,
    pub notes: Vec<String>,
    #[cfg_attr(test, ts(type = "number"))]
    pub checked_at: i64,
}
