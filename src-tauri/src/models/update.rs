use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum UpdatePhase {
    /// Not looked yet since LocalDeck started.
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Verifying,
    /// Downloaded and verified; installed by the restart.
    Ready,
    /// `UpdateStatus::error` says why. A version found before stays in `version`.
    Failed,
}

/// What this installation can do with a new version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum UpdateInstall {
    /// Replaces itself: the macOS app, or an AppImage.
    SelfInstall,
    /// Installed by the package manager or built from source: only leads to the release.
    Manual,
}

/// Emitted as a whole whenever it changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub phase: UpdatePhase,
    pub install: UpdateInstall,
    pub current_version: String,
    /// The newer version, once one is known.
    pub version: Option<String>,
    /// Release notes as plain text, shortened.
    pub notes: Option<String>,
    /// The user doesn't want to hear about `version`. Checking by hand still shows it.
    pub skipped: bool,
    #[cfg_attr(test, ts(type = "number"))]
    pub downloaded_bytes: u64,
    /// `None` while the server hasn't said.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub total_bytes: Option<u64>,
    /// Epoch milliseconds of the last check that got an answer.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub last_checked_at: Option<i64>,
    /// One sentence; set when `phase` is `failed`.
    pub error: Option<String>,
}
