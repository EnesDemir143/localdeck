//! Servers reached with the user's own `ssh`.
//! See `docs/superpowers/specs/2027-01-01-remotes-design.md` for reading them, and
//! `2027-01-01-remote-control-and-updates-design.md` next to it for changing something there.
//!
//! `script` runs LocalDeck's fixed scripts over the shared `connection`; `ssh` knows how to call it.
//! `probe` and `containers` read what `probe.sh` printed, and `compose` turns that into what the page
//! shows. `access` decides who may change something, and `actions`, `logs` and `tunnels` do it.
//! What was done is in `activity`, what the user decided about a project in `projects`.

pub mod access;
mod actions;
mod activity;
mod candidates;
mod compose;
mod connection;
mod containers;
mod logs;
mod probe;
mod projects;
// Until every slice that uses it is there.
#[allow(dead_code)]
mod script;
mod ssh;
mod tunnels;
#[allow(dead_code)]
mod units;

pub use access::{Actor, Permission};
pub use activity::NewRemoteActivity;
#[allow(unused_imports)]
pub(crate) use script::{Answer, Host, Sections};

use super::runtime::{lock, unix_ms, Runtime};
use crate::error::{AppError, AppResult};
use crate::models::{Remote, RemoteCandidate, RemoteId, RemoteSnapshot};
use crate::platform;
use ssh::{checked_target, Failure};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Where `ssh` and its config are. Replaced in tests.
#[derive(Debug, Clone, Default)]
pub struct SshPaths {
    pub ssh: Option<PathBuf>,
    pub config: Option<PathBuf>,
}

const PROBE: &str = include_str!("probe.sh");
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(super) struct Remotes {
    paths: Mutex<Option<SshPaths>>,
    visits: Mutex<HashMap<RemoteId, Arc<Visit>>>,
    connections: connection::Connections,
}

type Look = Result<Arc<RemoteSnapshot>, Failure>;

/// Reading one server. Whoever asks while that goes on gets the same answer.
#[derive(Default)]
struct Visit {
    state: Mutex<VisitState>,
    ended: Condvar,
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

    /// Over the shared connection if `id` names a remote.
    fn read(&self, id: Option<RemoteId>, target: &str) -> AppResult<probe::Facts> {
        let script = script::read_only(PROBE);
        let never = AtomicBool::new(false);
        match self.run(id, target, &script, b"", PROBE_TIMEOUT, &never)? {
            Answer::Complete(sections) | Answer::Lost(sections) if sections.has("system") => {
                Ok(probe::parse(&sections)?)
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
        let facts = self.remotes.read(None, target)?;
        let name = match facts.host_name.as_str() {
            "" => target,
            name => name,
        };
        let remote = lock(&self.db)
            .insert_remote(target, name, &facts.identity, unix_ms())?
            .ok_or_else(taken)?;
        let snapshot = compose::snapshot(remote.id, &facts, unix_ms());
        lock(&self.remotes.visit(remote.id).state).snapshot = Some(Arc::new(snapshot));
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
            let facts = self.remotes.read(Some(id), &target)?;
            self.check_identity(id, &facts.identity)?;
            let mut snapshot = compose::snapshot(id, &facts, unix_ms());
            self.mark_own_addresses(&mut snapshot, &facts.identity);
            Ok(Arc::new(snapshot))
        };
        let answer = visit.share(|| read().map_err(Failure::from));
        Ok(Arc::unwrap_or_clone(answer?))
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
