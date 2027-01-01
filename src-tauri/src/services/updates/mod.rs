//! LocalDeck's own updates: look for a release, download it when the user agrees, and install it on
//! a restart.
//!
//! The updater plugin fetches, checks the signature and replaces the app. This module decides when
//! and from where, and keeps the one [`UpdateStatus`] that the UI shows.

mod place;
mod rules;

use super::runtime::{lock, unix_ms, Runtime, UserNotification};
use crate::error::{AppError, AppResult};
use crate::models::{UpdateInstall, UpdatePhase, UpdateStatus};
use crate::persistence::UpdateMemory;
use crate::{notify, platform};
use reqwest::redirect::Policy;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime as TauriRuntime, Url};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

/// Whole `UpdateStatus` payload, emitted at every change.
pub const UPDATE_EVENT: &str = "update://changed";

const FIRST_LOOK_AFTER: Duration = Duration::from_secs(30);
/// How often the clock and the setting are looked at. Asking GitHub is far rarer.
const LOOK_EVERY: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Without a single byte arriving.
const SILENCE_TIMEOUT: Duration = Duration::from_secs(30);
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60 * 60);
const PROGRESS_EVERY: Duration = Duration::from_millis(100);
const MAX_REDIRECTS: usize = 5;
/// The entry of the manifest a manual installation reads. Each has the same version and notes, and
/// it downloads none; its own bundle may have no entry.
const ANY_ENTRY: &str = "darwin-aarch64";

/// What an installation may replace and whom it trusts. Tests use their own.
#[derive(Clone)]
pub struct Setup {
    /// `None` when LocalDeck can't replace itself.
    pub executable: Option<PathBuf>,
    pub may_redirect_to: fn(&Url) -> bool,
    /// Whether a URL belongs to the release of this version.
    pub may_download: fn(&Url, &str) -> bool,
}

impl Setup {
    /// The real rules, for an installation at `executable`.
    pub fn new(executable: Option<PathBuf>) -> Self {
        Self {
            executable,
            may_redirect_to: rules::is_github,
            may_download: rules::is_release_file,
        }
    }
}

/// Managed by the app.
#[derive(Default)]
pub struct Updates {
    setup: OnceLock<Setup>,
    state: Mutex<State>,
}

impl Updates {
    /// Replaces what would be found out about this installation (tests). Only before the first use.
    pub fn set_up(&self, setup: Setup) {
        let _ = self.setup.set(setup);
    }
}

struct Found {
    update: Update,
    notes: Option<String>,
}

struct State {
    phase: UpdatePhase,
    /// Set exactly while `phase` is `Failed`.
    error: Option<String>,
    found: Option<Found>,
    /// The verified download, while `phase` is `Ready`.
    package: Vec<u8>,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    installing: bool,
    /// When a check got no answer, if the last one didn't.
    unanswered_at: Option<i64>,
    /// Read from the database on first use.
    memory: Option<UpdateMemory>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            error: None,
            found: None,
            package: Vec::new(),
            downloaded_bytes: 0,
            total_bytes: None,
            installing: false,
            unanswered_at: None,
            memory: None,
        }
    }
}

impl State {
    fn enter(&mut self, phase: UpdatePhase) {
        self.phase = phase;
        self.error = None;
    }

    fn fail(&mut self, reason: impl Into<String>) {
        self.phase = UpdatePhase::Failed;
        self.error = Some(reason.into());
    }

    /// The version on offer, if it is the one the user saw.
    fn offered(&self, version: &str) -> AppResult<&Update> {
        self.found
            .as_ref()
            .map(|found| &found.update)
            .filter(|update| update.version == version)
            .ok_or_else(|| {
                AppError::InvalidInput(
                    "This version is no longer on offer. Check for updates again.".into(),
                )
            })
    }

    fn memory<R: TauriRuntime>(&mut self, app: &AppHandle<R>) -> &mut UpdateMemory {
        self.memory.get_or_insert_with(|| {
            let runtime = app.state::<Arc<Runtime>>();
            let stored = lock(&runtime.db).load_update_memory();
            stored.unwrap_or_else(|err| {
                tracing::warn!(%err, "could not read what is known about updates");
                UpdateMemory::default()
            })
        })
    }

    /// Nothing changes here when it can't be stored.
    fn remember<R: TauriRuntime>(
        &mut self,
        app: &AppHandle<R>,
        change: impl FnOnce(&mut UpdateMemory),
    ) -> AppResult<()> {
        let mut memory = self.memory(app).clone();
        change(&mut memory);
        lock(&app.state::<Arc<Runtime>>().db).save_update_memory(&memory)?;
        self.memory = Some(memory);
        Ok(())
    }

    fn status<R: TauriRuntime>(&mut self, app: &AppHandle<R>) -> UpdateStatus {
        let version = self
            .found
            .as_ref()
            .map(|found| found.update.version.clone());
        let memory = self.memory(app);
        let skipped = version.is_some() && memory.skipped_version == version;
        let last_checked_at = memory.checked_at;
        UpdateStatus {
            phase: self.phase,
            install: match setup(app).executable {
                Some(_) => UpdateInstall::SelfInstall,
                None => UpdateInstall::Manual,
            },
            current_version: app.package_info().version.to_string(),
            version,
            notes: self.found.as_ref().and_then(|found| found.notes.clone()),
            skipped,
            downloaded_bytes: self.downloaded_bytes,
            total_bytes: self.total_bytes,
            last_checked_at,
            error: self.error.clone(),
        }
    }

    /// Tells the UI. Called with the state locked, so that events arrive in the order of changes.
    fn publish<R: TauriRuntime>(&mut self, app: &AppHandle<R>) -> UpdateStatus {
        let status = self.status(app);
        if let Err(err) = app.emit(UPDATE_EVENT, &status) {
            tracing::warn!(%err, "could not emit the update status");
        }
        status
    }
}

/// Lock order: this state, then the database.
fn with<R: TauriRuntime, T>(app: &AppHandle<R>, work: impl FnOnce(&mut State) -> T) -> T {
    work(&mut lock(&app.state::<Updates>().state))
}

fn setup<R: TauriRuntime>(app: &AppHandle<R>) -> Setup {
    let updates = app.state::<Updates>();
    let detect = || Setup::new(place::self_updating_executable(app));
    updates.setup.get_or_init(detect).clone()
}

pub fn status<R: TauriRuntime>(app: &AppHandle<R>) -> UpdateStatus {
    with(app, |state| state.status(app))
}

/// Asks GitHub for a newer version. While something else is going on, or a download waits for the
/// restart, it only returns the status.
pub async fn check<R: TauriRuntime>(app: &AppHandle<R>) -> UpdateStatus {
    let busy = with(app, |state| match state.phase {
        UpdatePhase::Checking
        | UpdatePhase::Downloading
        | UpdatePhase::Verifying
        | UpdatePhase::Ready => Some(state.status(app)),
        _ if state.installing => Some(state.status(app)),
        _ => {
            state.enter(UpdatePhase::Checking);
            state.publish(app);
            None
        }
    });
    if let Some(status) = busy {
        return status;
    }
    let answer = find(app).await;
    with(app, |state| {
        match answer {
            Ok(found) => {
                state.enter(match found {
                    Some(_) => UpdatePhase::Available,
                    None => UpdatePhase::UpToDate,
                });
                state.found = found;
                state.unanswered_at = None;
                let now = unix_ms();
                if let Err(err) = state.remember(app, |memory| memory.checked_at = Some(now)) {
                    tracing::warn!(%err, "could not store the time of the update check");
                }
            }
            Err(reason) => {
                state.unanswered_at = Some(unix_ms());
                // A version that is known already is still there to be had.
                if state.found.is_some() {
                    state.enter(UpdatePhase::Available);
                } else {
                    state.fail(reason);
                }
            }
        }
        state.publish(app)
    })
}

async fn find<R: TauriRuntime>(app: &AppHandle<R>) -> Result<Option<Found>, String> {
    let setup = setup(app);
    let Some(mut update) = ask(app, &setup).await.map_err(|err| {
        tracing::info!(%err, "could not check for updates");
        reason(&err)
    })?
    else {
        return Ok(None);
    };
    if !rules::is_release_version(&update.version)
        || !(setup.may_download)(&update.download_url, &update.version)
    {
        tracing::warn!(version = %update.version, url = %update.download_url, "refused a release");
        return Err("The release doesn't look like one of LocalDeck's.".into());
    }
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let notes = update.body.as_deref().and_then(rules::plain_notes);
    Ok(Some(Found { update, notes }))
}

/// `None` when the newest release isn't newer than this version.
async fn ask<R: TauriRuntime>(
    app: &AppHandle<R>,
    setup: &Setup,
) -> Result<Option<Update>, UpdaterError> {
    let allowed = setup.may_redirect_to;
    let mut builder = app
        .updater_builder()
        .timeout(CHECK_TIMEOUT)
        .configure_client(move |client| {
            client
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(SILENCE_TIMEOUT)
                .redirect(redirects(allowed))
        });
    builder = match &setup.executable {
        Some(executable) => builder.executable_path(executable),
        None => builder.target(ANY_ENTRY),
    };
    // The manifest isn't signed, only the package is. `requireSignedVersion` in the config makes the
    // signature cover the version too, so that an old package can't pass as a new one.
    builder.build()?.check().await
}

fn redirects(allowed: fn(&Url) -> bool) -> Policy {
    Policy::custom(move |attempt| {
        if attempt.previous().len() > MAX_REDIRECTS {
            attempt.error("too many redirects")
        } else if allowed(attempt.url()) {
            attempt.follow()
        } else {
            attempt.error("redirected away from GitHub")
        }
    })
}

/// Why it failed, as a sentence for the user.
fn reason(err: &UpdaterError) -> String {
    let text = match err {
        UpdaterError::Reqwest(err) if err.is_timeout() => "GitHub took too long to answer.",
        UpdaterError::Reqwest(err) if err.is_redirect() => {
            "GitHub pointed to an address LocalDeck doesn't trust."
        }
        UpdaterError::Reqwest(err) if err.is_connect() => "GitHub couldn't be reached.",
        UpdaterError::Reqwest(err) if !err.is_decode() => "The connection to GitHub broke off.",
        UpdaterError::Reqwest(_)
        | UpdaterError::ReleaseNotFound
        | UpdaterError::Serialization(_) => "GitHub has no readable release information.",
        UpdaterError::TargetNotFound(_) | UpdaterError::TargetsNotFound(_) => {
            "The new release has no file for this computer."
        }
        UpdaterError::Network(_) => "GitHub didn't send the file.",
        UpdaterError::Minisign(_)
        | UpdaterError::Base64(_)
        | UpdaterError::SignatureUtf8(_)
        | UpdaterError::SignedVersionMismatch { .. }
        | UpdaterError::MissingSignedVersion => {
            "The download isn't signed as this version of LocalDeck, so it was thrown away."
        }
        UpdaterError::PreviousAppNotRestored(path) => {
            return format!(
                "The new version couldn't be put in place. The previous one is now at {}.",
                path.display()
            );
        }
        UpdaterError::Io(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            "LocalDeck isn't allowed to replace itself."
        }
        UpdaterError::Io(err) if err.kind() == std::io::ErrorKind::StorageFull => {
            "There isn't enough free disk space."
        }
        _ => "The new version couldn't be put in place.",
    };
    text.to_string()
}

fn only_manual() -> AppError {
    AppError::Unsupported(
        "This installation can't update itself. Get the new version from the release page.".into(),
    )
}

fn not_replaceable() -> &'static str {
    if cfg!(target_os = "macos") {
        "LocalDeck can't replace itself where it is now. Move it to the Applications folder, open it from there and try again."
    } else {
        "LocalDeck can't replace itself where it is now. Move it to a folder you can write to, open it from there and try again."
    }
}

/// Downloads `version` and checks its signature. An error means it could not start; what goes wrong
/// later is in the status.
pub async fn download<R: TauriRuntime>(app: &AppHandle<R>, version: &str) -> AppResult<()> {
    let executable = setup(app).executable;
    let update = with(app, |state| {
        let update = state.offered(version)?.clone();
        let executable = executable.as_deref().ok_or_else(only_manual)?;
        match state.phase {
            UpdatePhase::Downloading | UpdatePhase::Verifying | UpdatePhase::Ready => {
                return Ok(None)
            }
            UpdatePhase::Checking => {
                return Err(AppError::InvalidInput(
                    "LocalDeck is checking for updates. Try again in a moment.".into(),
                ))
            }
            _ if state.installing => return Ok(None),
            _ => {}
        }
        if !place::is_replaceable(executable) {
            state.fail(not_replaceable());
            state.publish(app);
            return Ok(None);
        }
        // Whoever downloads a version has changed their mind about skipping it.
        state.remember(app, |memory| {
            memory.skipped_version.take_if(|skipped| skipped == version);
        })?;
        state.downloaded_bytes = 0;
        state.total_bytes = None;
        state.enter(UpdatePhase::Downloading);
        state.publish(app);
        Ok(Some(update))
    })?;
    let Some(update) = update else {
        return Ok(());
    };

    let mut published = Instant::now();
    let package = update
        .download(
            |bytes, total| {
                with(app, |state| {
                    state.downloaded_bytes += bytes as u64;
                    state.total_bytes = total;
                    if published.elapsed() >= PROGRESS_EVERY {
                        published = Instant::now();
                        state.publish(app);
                    }
                })
            },
            || {
                with(app, |state| {
                    state.enter(UpdatePhase::Verifying);
                    state.publish(app);
                })
            },
        )
        .await;
    with(app, |state| {
        match package {
            Ok(package) => {
                state.package = package;
                state.enter(UpdatePhase::Ready);
            }
            Err(err) => {
                tracing::warn!(%err, "could not download the update");
                state.fail(reason(&err));
            }
        }
        state.publish(app);
    });
    Ok(())
}

/// Puts the downloaded version in place and starts it. When that fails, this one runs on and the
/// status says why.
pub async fn restart<R: TauriRuntime>(app: &AppHandle<R>) -> AppResult<()> {
    let executable = setup(app).executable.ok_or_else(only_manual)?;
    let (update, package) = with(app, |state| {
        let update = match &state.found {
            Some(found) if state.phase == UpdatePhase::Ready && !state.installing => {
                found.update.clone()
            }
            _ => {
                return Err(AppError::InvalidInput(
                    "There is no downloaded update to install.".into(),
                ))
            }
        };
        state.installing = true;
        Ok((update, std::mem::take(&mut state.package)))
    })?;

    let install = move || {
        if !place::is_replaceable(&executable) {
            return Err(not_replaceable().to_string());
        }
        // Checks the signature again.
        update.install(package).map_err(|err| {
            tracing::error!(%err, "could not install the update");
            reason(&err)
        })
    };
    let installed = tauri::async_runtime::spawn_blocking(install)
        .await
        .unwrap_or_else(|err| {
            tracing::error!(%err, "the installation of the update broke off");
            Err("The new version couldn't be put in place.".into())
        });
    with(app, |state| match installed {
        Ok(()) => {
            if let Err(err) = state.remember(app, |memory| memory.restarting = true) {
                tracing::warn!(%err, "could not store that LocalDeck restarts");
            }
            // Unlike `restart`, this always goes through `RunEvent::Exit`, which closes the tunnels
            // and the agents' socket.
            app.request_restart();
        }
        Err(reason) => {
            state.installing = false;
            state.fail(reason);
            state.publish(app);
        }
    });
    Ok(())
}

/// The user doesn't want to hear about `version` again.
pub fn skip<R: TauriRuntime>(app: &AppHandle<R>, version: &str) -> AppResult<UpdateStatus> {
    with(app, |state| {
        state.offered(version)?;
        state.remember(app, |memory| {
            memory.skipped_version = Some(version.to_string());
        })?;
        Ok(state.publish(app))
    })
}

/// Opens the page of the version on offer in the browser.
pub fn open_release<R: TauriRuntime>(app: &AppHandle<R>) -> AppResult<()> {
    let url = with(app, |state| {
        let found = state.found.as_ref()?;
        rules::release_url(&found.update.version)
    });
    let url = url.ok_or_else(|| {
        AppError::InvalidInput("No new version is known. Check for updates first.".into())
    })?;
    platform::open_url(&url)
}

/// Checks unasked when it is time to. Returns the notification to show, if this found something the
/// user hasn't heard of.
pub async fn check_if_due<R: TauriRuntime>(app: &AppHandle<R>) -> Option<UserNotification> {
    let runtime = app.state::<Arc<Runtime>>().inner().clone();
    let due = runtime.settings().check_for_updates
        && with(app, |state| {
            let answered_at = state.memory(app).checked_at;
            rules::check_is_due(unix_ms(), answered_at, state.unanswered_at)
        });
    if !due {
        return None;
    }
    check(app).await;
    let enabled = runtime.settings().notifications_enabled;
    with(app, |state| {
        if state.phase != UpdatePhase::Available || state.unanswered_at.is_some() {
            return None;
        }
        let version = state.found.as_ref()?.update.version.clone();
        if !rules::should_notify(enabled, &version, state.memory(app)) {
            return None;
        }
        // Stored first: rather none than the same one every day.
        let notified = Some(version.clone());
        state
            .remember(app, |memory| memory.notified_version = notified)
            .map_err(|err| tracing::warn!(%err, "could not store the update notification"))
            .ok()?;
        Some(UserNotification {
            project_id: 0,
            title: format!("LocalDeck {version} is available"),
            body: "Open LocalDeck to see what is new.".into(),
        })
    })
}

/// Checks once a day for as long as LocalDeck runs, while the setting is on.
pub fn schedule<R: TauriRuntime>(app: AppHandle<R>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_LOOK_AFTER).await;
        loop {
            if let Some(note) = check_if_due(&app).await {
                notify::deliver(&app, &[note]);
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

/// Whether this launch is the restart into a new version. True once.
pub fn restarted_to_update(runtime: &Runtime) -> bool {
    let mut db = lock(&runtime.db);
    let forget = db.load_update_memory().and_then(|mut memory| {
        let restarting = std::mem::take(&mut memory.restarting);
        if restarting {
            db.save_update_memory(&memory)?;
        }
        Ok(restarting)
    });
    forget.unwrap_or_else(|err| {
        tracing::warn!(%err, "could not read whether LocalDeck was updated");
        false
    })
}
