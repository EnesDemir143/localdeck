//! Servers reached with the user's own `ssh`.
//! See `docs/superpowers/specs/2027-01-01-remotes-design.md` for reading them, and
//! `2027-01-01-remote-control-and-updates-design.md` next to it for changing something there.
//!
//! `script` runs LocalDeck's fixed scripts over the shared `connection`; `ssh` knows how to call it.
//! `probe`, `containers`, `units`, `capabilities` and `sharing` read what `probe.sh` printed, `usage`
//! compares it with the look before, and `compose` turns that into what the page shows. `access` decides who may change something, and `actions`, `logs` and `tunnels` do it.
//! What was done is in `activity`, what the user decided about a project in `projects`.

pub mod access;
mod actions;
mod activity;
mod candidates;
mod capabilities;
mod compose;
mod connection;
mod containers;
#[cfg(test)]
mod discovery_tests;
mod logs;
mod probe;
mod projects;
mod script;
mod sharing;
mod ssh;
mod tunnels;
mod units;
mod usage;

pub use access::{Actor, Permission};
pub use actions::Waits;
pub(crate) use actions::{allowed, control, Job, Part, Turn};
pub use activity::NewRemoteActivity;
pub(crate) use script::{Answer, Host, Sections};
pub use tunnels::Done as TunnelOutcome;

use super::runtime::{lock, unix_ms, Runtime};
use crate::error::{AppError, AppResult};
use crate::models::{LocalServices, Remote, RemoteCandidate, RemoteId, RemoteSnapshot};
use crate::platform;
use ssh::{checked_target, Failure};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Where `ssh` and its config are. Replaced in tests.
#[derive(Debug, Clone, Default)]
pub struct SshPaths {
    pub ssh: Option<PathBuf>,
    pub config: Option<PathBuf>,
}

const PROBE: &str = concat!(include_str!("probe_shared.sh"), include_str!("probe.sh"));
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(super) struct Remotes {
    paths: Mutex<Option<SshPaths>>,
    /// `PATH` for scripts that run on this machine. `None` uses the user's own. Set in tests.
    local_path: Mutex<Option<OsString>>,
    visits: Mutex<HashMap<RemoteId, Arc<Visit>>>,
    /// How busy this machine was between two looks, only in memory.
    samples_here: Mutex<usage::Samples>,
    connections: connection::Connections,
    actions: actions::Actions,
}

type Look = Result<Arc<RemoteSnapshot>, Failure>;

/// Reading one server. Whoever asks while that goes on gets the same answer.
#[derive(Default)]
struct Visit {
    /// Serialize changes to this server's persistent Serve configuration.
    preparing: Mutex<()>,
    state: Mutex<VisitState>,
    ended: Condvar,
    samples: Mutex<usage::Samples>,
}

#[derive(Default)]
struct VisitState {
    running: bool,
    /// How many have ended.
    count: u64,
    answer: Option<Look>,
    /// The last one that succeeded.
    snapshot: Option<Arc<RemoteSnapshot>>,
}

impl Visit {
    fn share(&self, read: impl FnOnce() -> Look) -> Look {
        let mut state = lock(&self.state);
        if state.running {
            let current = state.count;
            state = self
                .ended
                .wait_while(state, |state| state.count == current)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            return state.answer.clone().unwrap_or_else(|| Err(stopped()));
        }
        state.running = true;
        drop(state);

        let mut ending = Ending {
            visit: self,
            answer: Err(stopped()),
        };
        ending.answer = read();
        ending.answer.clone()
    }
}

fn stopped() -> Failure {
    Failure::new("Reading the server was interrupted.")
}

/// Lets the others go on even if reading panics.
struct Ending<'a> {
    visit: &'a Visit,
    answer: Look,
}

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        let mut state = lock(&self.visit.state);
        if let Ok(snapshot) = &self.answer {
            state.snapshot = Some(snapshot.clone());
        }
        state.answer = Some(self.answer.clone());
        state.running = false;
        state.count += 1;
        self.visit.ended.notify_all();
    }
}

impl Remotes {
    fn paths(&self) -> SshPaths {
        let replaced = lock(&self.paths).clone();
        replaced.unwrap_or_else(|| SshPaths {
            ssh: platform::find_program("ssh"),
            config: std::env::home_dir().map(|home| home.join(".ssh/config")),
        })
    }

    fn visit(&self, id: RemoteId) -> Arc<Visit> {
        lock(&self.visits).entry(id).or_default().clone()
    }

    fn local_path(&self) -> Option<OsString> {
        lock(&self.local_path).clone()
    }

    /// Over the shared connection if `id` names a remote.
    /// `folders` are asked about.
    fn read(
        &self,
        id: Option<RemoteId>,
        target: &str,
        folders: &[&str],
    ) -> AppResult<probe::Facts> {
        let script = script::read_only(PROBE);
        let lines = folders.iter().filter(|folder| !folder.contains('\n'));
        let input: String = lines.flat_map(|folder| [folder, "\n"]).collect();
        match self.run(
            id,
            target,
            &script,
            input.as_bytes(),
            PROBE_TIMEOUT,
            script::Operation::Read,
        )? {
            Answer::Complete(sections) | Answer::Lost(sections) if sections.has("system") => {
                Ok(probe::parse_remote(&sections)?)
            }
            _ => Err(ssh::no_answer(target).into()),
        }
    }
}

impl Runtime {
    /// Use these instead of the user's own (tests).
    pub fn set_ssh_paths(&self, paths: SshPaths) {
        *lock(&self.remotes.paths) = Some(paths);
    }

    /// Use this `PATH` for scripts that run on this machine instead of the user's (tests).
    pub fn set_local_script_path(&self, path: impl Into<OsString>) {
        *lock(&self.remotes.local_path) = Some(path.into());
    }

    /// What the shared probe sections say about this machine, as `local_services` shows it.
    pub(super) fn local_look(&self, script: &'static str) -> AppResult<LocalServices> {
        let sections = self.ask_host(Host::Here, script, &[], PROBE_TIMEOUT)?;
        let facts = probe::parse(&sections).map_err(|failure| {
            if failure.message.contains("Linux") {
                super::local_services::only_linux()
            } else {
                AppError::ToolUnavailable(failure.message)
            }
        })?;
        let usage = lock(&self.remotes.samples_here).add(&facts);
        let (units, containers) = compose::local(&facts, &usage);
        let notes = facts
            .notes
            .into_iter()
            .map(|note| note.replace("The server needs", "This computer needs"))
            .collect();
        Ok(LocalServices {
            checked_at: unix_ms(),
            capabilities: facts.capabilities,
            units,
            containers,
            notes,
        })
    }

    /// In the user's order.
    pub fn list_remotes(&self) -> AppResult<Vec<Remote>> {
        lock(&self.db).list_remotes()
    }

    pub fn remote_candidates(&self) -> AppResult<Vec<RemoteCandidate>> {
        let paths = self.remotes.paths();
        let (Some(ssh), Some(config)) = (paths.ssh, paths.config) else {
            return Ok(Vec::new());
        };
        let added = self.list_remotes()?.into_iter().map(|r| r.target).collect();
        let tailscale = self.tunnels.tool_paths().tailscale;
        Ok(candidates::find(
            &ssh,
            &config,
            tailscale.as_deref(),
            &added,
        ))
    }

    /// Reads the server once; only one that can be read is added.
    pub fn add_remote(&self, target: &str) -> AppResult<Remote> {
        let target = checked_target(target)?;
        let taken = || AppError::InvalidInput(format!("`{target}` has been added already"));
        if self.list_remotes()?.iter().any(|r| r.target == target) {
            return Err(taken());
        }
        let facts = self.remotes.read(None, target, &[])?;
        let name = match facts.host_name.as_str() {
            "" => target,
            name => name,
        };
        let remote = lock(&self.db)
            .insert_remote(target, name, &facts.identity, unix_ms())?
            .ok_or_else(taken)?;
        let visit = self.remotes.visit(remote.id);
        let snapshot = self.look(remote.id, &facts, &visit)?;
        lock(&visit.state).snapshot = Some(Arc::new(snapshot));
        Ok(remote)
    }

    /// Forgets the server here. Nothing changes on it.
    pub fn remove_remote(&self, id: RemoteId) -> AppResult<()> {
        if !lock(&self.db).delete_remote(id)? {
            return Err(AppError::RemoteNotFound { id });
        }
        self.tunnels.end_remote(id);
        lock(&self.remotes.visits).remove(&id);
        self.remotes.connections.close(id);
        Ok(())
    }

    /// Reads the server now. Callers at the same time share one connection.
    pub fn refresh_remote(&self, id: RemoteId) -> AppResult<RemoteSnapshot> {
        let target = self.remote(id)?.target;
        let visit = self.remotes.visit(id);
        let read = || -> AppResult<Arc<RemoteSnapshot>> {
            let known = lock(&self.db).list_remote_projects(id)?;
            let folders = known.iter().filter_map(|known| known.root_path.as_deref());
            let folders: Vec<&str> = folders.collect();
            let facts = self.remotes.read(Some(id), &target, &folders)?;
            self.check_identity(id, &facts.identity)?;
            let mut snapshot = self.look(id, &facts, &visit)?;
            self.mark_own_addresses(&mut snapshot, &facts.identity);
            Ok(Arc::new(snapshot))
        };
        let answer = visit.share(|| read().map_err(Failure::from));
        Ok(Arc::unwrap_or_clone(answer?))
    }

    /// What `facts` mean, with what is known from before. Remembers the projects in them.
    fn look(&self, id: RemoteId, facts: &probe::Facts, visit: &Visit) -> AppResult<RemoteSnapshot> {
        // Again, as the user may have decided something while the server was read.
        let known = lock(&self.db).list_remote_projects(id)?;
        let usage = lock(&visit.samples).add(facts);
        let snapshot = compose::snapshot(id, facts, &known, &usage, unix_ms());
        self.remember_seen(&snapshot, &known)?;
        Ok(snapshot)
    }

    /// The last one that succeeded. Never good enough to act on.
    fn last_look_at(&self, id: RemoteId) -> Option<Arc<RemoteSnapshot>> {
        let visit = lock(&self.remotes.visits).get(&id).cloned()?;
        let snapshot = lock(&visit.state).snapshot.clone();
        snapshot
    }

    /// LocalDeck is quitting.
    pub fn close_remotes(&self) {
        self.remotes.connections.close_all();
    }

    /// Opens an address of the last answer, so that the page can't open anything else.
    pub fn open_remote_address(&self, id: RemoteId, address_id: &str) -> AppResult<()> {
        let visit = lock(&self.remotes.visits).get(&id).cloned();
        let visit = visit.ok_or(AppError::RemoteNotFound { id })?;
        let snapshot = lock(&visit.state).snapshot.clone();
        let address = snapshot
            .iter()
            .flat_map(|snapshot| &snapshot.addresses)
            .find(|address| address.id == address_id)
            .ok_or_else(|| AppError::InvalidInput("This address is no longer published".into()))?;
        platform::open_url(&address.url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;

    #[test]
    fn callers_at_the_same_time_share_one_answer_and_a_panic_frees_them() {
        let visit = Arc::new(Visit::default());
        let reads = Arc::new(AtomicUsize::new(0));
        let (started, has_started) = channel();
        let (go_on, may_go_on) = channel::<()>();
        let first = {
            let (visit, reads) = (visit.clone(), reads.clone());
            std::thread::spawn(move || {
                visit.share(|| {
                    reads.fetch_add(1, Ordering::SeqCst);
                    started.send(()).unwrap();
                    may_go_on.recv().unwrap();
                    Err(Failure::new("first"))
                })
            })
        };
        has_started.recv().unwrap();
        let second = {
            let (visit, reads) = (visit.clone(), reads.clone());
            std::thread::spawn(move || {
                visit.share(|| {
                    reads.fetch_add(1, Ordering::SeqCst);
                    Err(Failure::new("second"))
                })
            })
        };
        // Whether the second one is waiting yet can't be seen; if not, it reads on its own.
        std::thread::sleep(std::time::Duration::from_millis(50));
        go_on.send(()).unwrap();
        let first = first.join().unwrap().unwrap_err();
        let second = second.join().unwrap().unwrap_err();
        assert_eq!(first.message, "first");
        let shared = reads.load(Ordering::SeqCst) == 1;
        assert_eq!(second.message, if shared { "first" } else { "second" });

        let panicking = {
            let visit = visit.clone();
            std::thread::spawn(move || visit.share(|| panic!("while reading")))
        };
        assert!(panicking.join().is_err());
        let after = visit.share(|| Err(Failure::new("after")));
        assert_eq!(after.unwrap_err().message, "after");
    }
}
