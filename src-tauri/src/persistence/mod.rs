//! Rust-owned SQLite persistence.
//!
//! The database stores only user intent and history: project identity, user
//! overrides, bounded activity and settings. It never stores process, CPU,
//! RAM or socket data, and never stores environment variables.

mod activity;
mod database;
mod domain_shares;
mod projects;
mod remote_activity;
mod remote_addresses;
mod remote_projects;
mod remotes;
mod settings;
mod updates;

pub use activity::{NewActivity, ACTIVITY_LIMIT};
pub use database::Database;
pub use domain_shares::DomainShare;
pub use projects::ProjectRecord;
pub use remote_addresses::OwnAddress;
pub use remote_projects::{LastStart, RememberedProject};
pub use updates::UpdateMemory;
