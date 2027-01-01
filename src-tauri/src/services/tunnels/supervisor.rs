//! The tunnels' state, and the child processes LocalDeck runs for its own.
//!
//! Lock order: `Tunnels::state` is never held together with another lock of the runtime, and never
//! while a process is started or waited for, a tool is asked or a port is read. What a call finds
//! out without the lock has to be checked again once it is taken.

use super::discovery::Lookups;
use super::log::{read_lines, Source};
use super::outside::Outside;
use super::overview::{overview, Known, Stranger};
use super::run::Run;
use super::sign_in::SignIns;
use super::types::{CloudflaredFacts, TailscaleFacts, ToolCommand, ToolPaths, Update};
use crate::error::{AppError, AppResult};
use crate::models::{RemoteId, TunnelOverview};
use crate::persistence::DomainShare;
use crate::platform::{self, Signal};
use crate::services::runtime::{lock, unix_ms, ScanTrigger};
use std::collections::HashSet;
use std::convert::Infallible;
use std::io::{BufReader, Read};
use std::process::Child;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

const STOP_GRACE: Duration = Duration::from_secs(5);
const QUIT_GRACE: Duration = Duration::from_secs(2);
/// How long a child that has ended may keep its output open before the rest is given up.
const LAST_WORDS: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct State {
    /// Replaces looking for the tools.
    pub paths: Option<ToolPaths>,
    pub runs: Vec<Run>,
    last_serial: u64,
    quitting: bool,
    /// Children of LocalDeck, kept until a scan no longer sees them.
    pub own_pids: HashSet<u32>,
    pub cloudflared: CloudflaredFacts,
    pub tailscale: TailscaleFacts,
    pub strangers: Vec<Stranger>,
    /// The addresses LocalDeck made, as stored.
    pub domains: Vec<DomainShare>,
}

impl State {
    pub fn next_serial(&mut self) -> u64 {
        self.last_serial += 1;
        self.last_serial
    }

    pub fn overview(&self) -> TunnelOverview {
        overview(&Known {
            runs: &self.runs,
            cloudflared: &self.cloudflared,
            strangers: &self.strangers,
            tailscale: &self.tailscale,
            domains: &self.domains,
        })
    }

    /// Lists a run whose child is about to be started.
    pub fn add(&mut self, run: Run) -> AppResult<()> {
        if self.quitting {
            return Err(AppError::Unsupported("LocalDeck is quitting".to_string()));
        }
        self.runs.push(run);
        Ok(())
    }

    fn run_mut(&mut self, serial: u64) -> Option<&mut Run> {
        self.runs.iter_mut().find(|run| run.serial == serial)
    }

    /// The child of `serial`, unless it has been collected already.
    fn child_of(&self, serial: u64) -> Option<u32> {
        self.runs.iter().find(|run| run.serial == serial)?.pid
    }

    /// Some run has a child, or is about to get one.
    fn is_running(&self) -> bool {
        self.runs.iter().any(|run| !run.has_failed())
    }

    fn signal_all(&self, signal: Signal) {
        for pid in self.runs.iter().filter_map(|run| run.pid) {
            platform::signal_tool(pid, signal);
        }
    }

    /// The child has ended. One that was asked to leaves the list.
    fn ended(&mut self, serial: u64, exit_code: Option<i32>) {
        if let Some(run) = self.run_mut(serial) {
            run.pid = None;
            if run.stop_requested && run.end_reason.is_none() {
                self.runs.retain(|run| run.serial != serial);
            } else {
                run.fail(exit_code);
            }
        }
    }
}

pub struct Tunnels {
    pub state: Mutex<State>,
    /// Notified with `state` whenever a run looks different or has ended.
    pub changed: Condvar,
    pub lookups: Lookups,
    pub sign_ins: SignIns,
    pub outside: Mutex<Arc<Outside>>,
    /// Held while an address is made: twice at once would make two tunnels.
    pub preparing: Mutex<()>,
    pub scans: ScanTrigger,
}

impl Tunnels {
    pub fn new(scans: ScanTrigger) -> Self {
        Self {
            state: Mutex::default(),
            changed: Condvar::new(),
            lookups: Lookups::default(),
            sign_ins: SignIns::default(),
            outside: Mutex::default(),
            preparing: Mutex::default(),
            scans,
        }
    }

    /// Starts the tool of the listed run `serial`. It may have been asked to stop since.
    pub fn start(self: &Arc<Self>, serial: u64, command: &ToolCommand) -> AppResult<()> {
        let ToolCommand {
            program,
            args,
            env,
            input,
        } = command;
        let started = match input {
            Some(input) => platform::spawn_tool_with_input(program, args, env, input),
            None => platform::spawn_tool(program, args, env),
        };
        let mut state = lock(&self.state);
        let mut child = match started {
            Ok(child) => child,
            Err(err) => {
                state.runs.retain(|run| run.serial != serial);
                self.changed.notify_all();
                drop(state);
                self.scans.request();
                return Err(err);
            }
        };
        state.own_pids.insert(child.id());
        if let Some(run) = state.run_mut(serial) {
            run.pid = Some(child.id());
            if run.stop_requested {
                self.end(run);
            }
        }
        drop(state);

        let (open, closed) = channel();
        self.listen(serial, child.stdout.take(), Source::Stdout, open.clone());
        self.listen(serial, child.stderr.take(), Source::Stderr, open);
        let tunnels = self.clone();
        thread::spawn(move || tunnels.supervise(serial, child, closed));
        self.scans.request();
        Ok(())
    }

    /// Reads one of the child's outputs to its end. `open` is dropped there.
    fn listen(
        self: &Arc<Self>,
        serial: u64,
        pipe: Option<impl Read + Send + 'static>,
        source: Source,
        open: Sender<Infallible>,
    ) {
        let Some(pipe) = pipe else { return };
        let tunnels = self.clone();
        thread::spawn(move || {
            let _open = open;
            let read = read_lines(BufReader::new(pipe), |line| {
                let mut state = lock(&tunnels.state);
                let run = state.run_mut(serial);
                let changed = run.is_some_and(|run| run.hear(line, source, unix_ms()));
                drop(state);
                if changed {
                    tunnels.changed.notify_all();
                    tunnels.scans.request();
                }
            });
            if let Err(err) = read {
                tracing::warn!(%err, "could not read a tunnel's output");
            }
        });
    }

    /// Waits for the child and takes note of its end.
    fn supervise(&self, serial: u64, mut child: Child, closed: Receiver<Infallible>) {
        platform::await_exit(&child);
        // Its last lines say why. Whatever it leaves behind may hold on to the output forever.
        let _ = closed.recv_timeout(LAST_WORDS);
        platform::signal_tool(child.id(), Signal::Kill);

        // Collected under the lock, so that nobody signals a process id that is free again. It has
        // ended, so this doesn't block.
        let mut state = lock(&self.state);
        let exit_code = child.wait().ok().and_then(|status| status.code());
        state.ended(serial, exit_code);
        self.changed.notify_all();
        drop(state);
        self.scans.request();
    }

    /// Asks a run to end, and makes it after [`STOP_GRACE`]. One without a child yet is asked again
    /// as soon as it has one.
    pub fn end(self: &Arc<Self>, run: &mut Run) {
        run.stop_requested = true;
        let Some(pid) = run.pid else { return };
        platform::signal_tool(pid, Signal::Terminate);
        let (tunnels, serial) = (self.clone(), run.serial);
        thread::spawn(move || {
            let (state, _) = tunnels
                .changed
                .wait_timeout_while(lock(&tunnels.state), STOP_GRACE, |state| {
                    state.child_of(serial).is_some()
                })
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(pid) = state.child_of(serial) {
                platform::signal_tool(pid, Signal::Kill);
            }
        });
    }

    /// Takes a run off the list, and ends it first if it still runs.
    pub fn discard(self: &Arc<Self>, serial: u64) {
        self.discard_if(|run| run.serial == serial);
    }

    /// The remote is no longer one of the user's.
    pub fn end_remote(self: &Arc<Self>, id: RemoteId) {
        self.discard_if(|run| run.remote_id == Some(id));
    }

    fn discard_if(self: &Arc<Self>, unwanted: impl Fn(&Run) -> bool) {
        let mut state = lock(&self.state);
        state
            .runs
            .retain(|run| !(run.has_failed() && unwanted(run)));
        let asked = |run: &&mut Run| unwanted(run) && !run.stop_requested;
        for run in state.runs.iter_mut().filter(asked) {
            self.end(run);
        }
        self.changed.notify_all();
        drop(state);
        self.scans.request();
    }

    /// Takes note of what LocalDeck found out about a run by itself.
    pub fn tell(&self, serial: u64, updates: impl IntoIterator<Item = Update>) {
        let mut state = lock(&self.state);
        if let Some(run) = state.run_mut(serial) {
            for update in updates {
                run.apply(update);
            }
        }
        self.changed.notify_all();
        drop(state);
        self.scans.request();
    }

    /// Waits until `see` finds what it looks for in the state.
    pub fn wait_for<T>(&self, timeout: Duration, see: impl Fn(&State) -> Option<T>) -> Option<T> {
        let mut seen = None;
        let waiting = |state: &mut State| {
            seen = see(state);
            seen.is_none()
        };
        let state = lock(&self.state);
        drop(
            self.changed
                .wait_timeout_while(state, timeout, waiting)
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        seen
    }

    /// Ends every child and refuses new ones. Returns once they are gone or had to be killed.
    pub fn end_all(&self) {
        let mut state = lock(&self.state);
        state.quitting = true;
        for run in &mut state.runs {
            run.stop_requested = true;
        }
        state.signal_all(Signal::Terminate);
        let (state, late) = self
            .changed
            .wait_timeout_while(state, QUIT_GRACE, |state| state.is_running())
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if late.timed_out() {
            state.signal_all(Signal::Kill);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TunnelProvider;

    #[test]
    fn a_run_stopped_before_it_has_a_child_ends_as_soon_as_it_has_one() {
        let tunnels = Arc::new(Tunnels::new(ScanTrigger::default()));
        let mut state = lock(&tunnels.state);
        let serial = state.next_serial();
        let provider = TunnelProvider::CloudflareQuick;
        state
            .add(Run::new(serial, "share:1".into(), provider, 1))
            .unwrap();
        tunnels.end(&mut state.runs[0]);
        drop(state);

        let command = ToolCommand {
            program: "/bin/sleep".into(),
            args: vec!["60".into()],
            env: Vec::new(),
            input: None,
        };
        tunnels.start(serial, &command).unwrap();
        let wait = Duration::from_secs(10);
        let (state, late) = tunnels
            .changed
            .wait_timeout_while(lock(&tunnels.state), wait, |state| !state.runs.is_empty())
            .unwrap();
        assert!(!late.timed_out(), "{} left", state.runs.len());
    }

    #[test]
    fn input_the_tool_does_not_read_yet_does_not_hold_up_starting_or_quitting() {
        let tunnels = Arc::new(Tunnels::new(ScanTrigger::default()));
        let mut state = lock(&tunnels.state);
        let serial = state.next_serial();
        let provider = TunnelProvider::CloudflareQuick;
        state
            .add(Run::new(serial, "share:1".into(), provider, 1))
            .unwrap();
        drop(state);

        let command = ToolCommand {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), "sleep 1; head -c 1048576 >/dev/null".into()],
            env: Vec::new(),
            input: Some(vec![b'x'; 1 << 20]),
        };
        let started = std::time::Instant::now();
        tunnels.start(serial, &command).unwrap();
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "starting waited for the input"
        );
        let started = std::time::Instant::now();
        tunnels.end_all();
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "quitting waited for the input"
        );
    }

    #[test]
    fn a_tool_that_cannot_be_started_leaves_nothing_behind() {
        let tunnels = Arc::new(Tunnels::new(ScanTrigger::default()));
        let run = Run::new(1, "share:1".into(), TunnelProvider::CloudflareQuick, 1);
        lock(&tunnels.state).add(run).unwrap();
        let command = ToolCommand {
            program: "/nowhere/cloudflared".into(),
            args: Vec::new(),
            env: Vec::new(),
            input: None,
        };
        let err = tunnels.start(1, &command).unwrap_err();
        assert!(matches!(err, AppError::CommandSpawnFailed(_)), "{err:?}");
        assert!(lock(&tunnels.state).runs.is_empty());
    }
}
