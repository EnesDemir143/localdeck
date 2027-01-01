//! Serialisable runtime/domain models shared with the React frontend.
//!
//! These are LocalDeck's own types. Third-party structs (sysinfo, netstat2)
//! never leak past the providers in `engine::providers`.

mod action;
mod activity;
mod agent;
mod component;
mod port;
mod process;
mod project;
mod remote;
mod settings;
mod snapshot;
mod transfer;
mod tunnel;
mod update;

pub use action::{ProcessFailure, StopReport};
pub use activity::{ActivityEvent, ActivityKind, ActivityMetadata};
pub use agent::{AgentAccess, AgentSetup};
pub use component::{Component, ComponentKind, ComponentStatus, Metrics};
pub use port::{HttpState, PortInfo, PortOwnership, PortProcess, Transport};
pub use process::{AccessLevel, ProcessInfo, ProcessOrigin};
pub use project::{
    AttentionItem, AttentionKind, LaunchProfile, LaunchProfileInput, PackageManager, PackageScript,
    PrimaryCommand, PrimaryUrl, PrimaryUrlSource, Project, ProjectOverrides, ProjectScripts,
    RootKind, RuntimeStatus, StackTag, StartOption, StartSource,
};
pub use remote::{
    ContainerState, Remote, RemoteAddress, RemoteCandidate, RemoteContainer, RemoteId, RemotePort,
    RemoteProcess, RemoteProject, RemoteSnapshot,
};
pub use settings::{EditorInfo, Settings, TerminalInfo, Theme};
pub use snapshot::{AccessSummary, AppSnapshot, Platform, ScannerStatus};
pub use transfer::{ImportReport, ImportSkip};
pub use tunnel::{
    LogLevel, ShareRequest, ToolState, Tunnel, TunnelLogLine, TunnelOverview, TunnelProvider,
    TunnelReach, TunnelRoute, TunnelStatus, TunnelTool,
};
pub use update::{UpdateInstall, UpdatePhase, UpdateStatus};

/// Database identity of a project (stable across restarts).
pub type ProjectId = i64;
