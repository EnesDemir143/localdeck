//! One action at a time for everything that an action touches.

use crate::error::{AppError, AppResult};
use crate::models::{ControlTarget, RemoteId};
use crate::services::runtime::lock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Turns(Mutex<Vec<Running>>);

struct Running {
    remote: RemoteId,
    /// The target first, then what belongs to it.
    touches: Vec<ControlTarget>,
    cancelled: Arc<AtomicBool>,
}

/// Given back when dropped.
pub struct Turn<'a> {
    turns: &'a Turns,
    pub cancelled: Arc<AtomicBool>,
}

fn busy() -> AppError {
    AppError::InvalidInput(
        "LocalDeck is still busy with this. Wait until that is done, or cancel it.".into(),
    )
}

impl Turns {
    pub fn begin(&self, remote: RemoteId, target: &ControlTarget) -> AppResult<Turn<'_>> {
        let mut running = lock(&self.0);
        let taken = |other: &Running| other.remote == remote && other.touches.contains(target);
        if running.iter().any(taken) {
            return Err(busy());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        running.push(Running {
            remote,
            touches: vec![target.clone()],
            cancelled: cancelled.clone(),
        });
        Ok(Turn {
            turns: self,
            cancelled,
        })
    }

    /// Nothing happens if the action has just ended.
    pub fn cancel(&self, remote: RemoteId, target: &ControlTarget) {
        for running in lock(&self.0).iter() {
            if running.remote == remote && running.touches.first() == Some(target) {
                running.cancelled.store(true, Ordering::Relaxed);
            }
        }
    }
}

impl Turn<'_> {
    /// Adds what the target turned out to consist of, unless another action touches some of it.
    pub fn claim(&self, more: impl IntoIterator<Item = ControlTarget>) -> AppResult<()> {
        let more: Vec<ControlTarget> = more.into_iter().collect();
        let mut running = lock(&self.turns.0);
        let own = |one: &Running| Arc::ptr_eq(&one.cancelled, &self.cancelled);
        let Some(at) = running.iter().position(own) else {
            return Ok(());
        };
        let remote = running[at].remote;
        let taken = |other: &Running| {
            other.remote == remote
                && !own(other)
                && other.touches.iter().any(|touched| more.contains(touched))
        };
        if running.iter().any(taken) {
            return Err(busy());
        }
        running[at].touches.extend(more);
        Ok(())
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        lock(&self.turns.0).retain(|one| !Arc::ptr_eq(&one.cancelled, &self.cancelled));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> ControlTarget {
        ControlTarget::Project("dir:/srv/web".into())
    }

    fn container() -> ControlTarget {
        ControlTarget::Container("podman:abc".into())
    }

    #[test]
    fn a_project_and_its_container_exclude_each_other_whichever_comes_first() {
        let turns = Turns::default();
        let first = turns.begin(1, &project()).unwrap();
        first.claim([container()]).unwrap();
        assert!(turns.begin(1, &container()).is_err());
        assert!(turns.begin(1, &project()).is_err());
        assert!(turns.begin(2, &container()).is_ok(), "another server");
        drop(first);

        let first = turns.begin(1, &container()).unwrap();
        let second = turns.begin(1, &project()).unwrap();
        assert!(second.claim([container()]).is_err());
        drop(first);
        second.claim([container()]).unwrap();
    }

    #[test]
    fn cancelling_reaches_only_the_action_on_that_target() {
        let turns = Turns::default();
        let running = turns.begin(1, &project()).unwrap();
        running.claim([container()]).unwrap();
        turns.cancel(1, &container());
        turns.cancel(2, &project());
        assert!(!running.cancelled.load(Ordering::Relaxed));
        turns.cancel(1, &project());
        assert!(running.cancelled.load(Ordering::Relaxed));
        drop(running);
        let next = turns.begin(1, &project()).unwrap();
        assert!(!next.cancelled.load(Ordering::Relaxed));
    }
}
