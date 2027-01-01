//! Actions that return when they have taken effect, for callers that can't watch the snapshot.
//!
//! All of them follow the scanner: they ask for a scan, sleep until its snapshot is there, and look
//! at it. Callers at the same time share scans, and the scanner keeps its distance between two.

use super::process_service::still_alive;
use super::runtime::{lock, Runtime};
use crate::error::{AppError, AppResult};
use crate::models::{AppSnapshot, Project, ProjectId};
use std::collections::HashSet;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// How long an action waits to learn the current state before it acts on the last known one.
const FIRST_LOOK: Duration = Duration::from_secs(3);
/// How often to look again when there is no scanner to wait for.
const NO_SCANNER_PAUSE: Duration = Duration::from_millis(500);
/// Log lines that explain why a command has ended.
const LAST_LINES: usize = 20;

/// A process id can be given out again; with its start time it can't be mistaken.
type ProcessKey = (u32, Option<i64>);

#[derive(Debug, Clone, PartialEq)]
pub enum StartOutcome {
    /// It listens on at least one port.
    Listening(Box<Project>),
    /// It runs, but has opened no port in the given time. Normal for a worker.
    Running(Box<Project>),
    /// Everything that was started has ended; the last lines it wrote.
    Ended { log: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopOutcome {
    Stopped,
    /// These ignored the graceful request. Nothing was forced.
    StillRunning {
        processes: u32,
    },
}

#[derive(Default)]
struct Counts {
    begun: u64,
    /// The last scan that is in the snapshot.
    shown: u64,
}

/// Tells who waits that a scan which began late enough is in the snapshot.
#[derive(Default)]
pub(super) struct ScanCount {
    counts: Mutex<Counts>,
    changed: Condvar,
}

impl ScanCount {
    /// Before anything is read from the system.
    pub fn begin(&self) {
        lock(&self.counts).begun += 1;
    }

    /// The snapshot of the scan that began last can be read.
    pub fn shown(&self) {
        let mut counts = lock(&self.counts);
        counts.shown = counts.begun;
        drop(counts);
        self.changed.notify_all();
    }
}

fn keys(project: &Project) -> impl Iterator<Item = ProcessKey> + '_ {
    project.processes.iter().map(|p| (p.pid, p.started_at))
}

fn is_alive((pid, started_at): &ProcessKey) -> bool {
    still_alive(*pid, *started_at)
}

impl Runtime {
    /// Waits for the snapshot of a scan that begins after this call. False when there is none in
    /// time, or nobody scans.
    fn wait_for_scan(&self, deadline: Instant) -> bool {
        let wanted = lock(&self.scans.counts).begun + 1;
        if !self.scan_trigger.request() {
            return false;
        }
        let time = deadline.saturating_duration_since(Instant::now());
        let (counts, _) = self
            .scans
            .changed
            .wait_timeout_while(lock(&self.scans.counts), time, |c| c.shown < wanted)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        counts.shown >= wanted
    }

    /// A snapshot from a scan that began after this call, or the last one if there is none in time.
    pub fn fresh_snapshot(&self, timeout: Duration) -> Arc<AppSnapshot> {
        self.wait_for_scan(Instant::now() + timeout);
        self.snapshot()
    }

    pub fn start_and_wait(
        &self,
        id: ProjectId,
        profile_id: Option<String>,
        port: Option<u16>,
        timeout: Duration,
    ) -> AppResult<StartOutcome> {
        let deadline = Instant::now() + timeout;
        // It may run already, started in a terminal since the last scan.
        let old = self.processes_now(id, timeout)?;
        self.start_project(id, profile_id, port)?;
        self.follow_start(id, &old, deadline)
    }

    /// The project as it is now or, while LocalDeck is starting it, once that start has led somewhere.
    pub fn started_by_then(&self, id: ProjectId, timeout: Duration) -> AppResult<Project> {
        let project = self.find_project(id)?;
        if project.ports.is_empty() && !self.live_managed(id).is_empty() {
            self.follow_start(id, &HashSet::new(), Instant::now() + timeout)?;
            return self.find_project(id);
        }
        Ok(project)
    }

    pub fn restart_and_wait(
        &self,
        id: ProjectId,
        profile_id: Option<String>,
        port: Option<u16>,
        timeout: Duration,
    ) -> AppResult<StartOutcome> {
        let deadline = Instant::now() + timeout;
        let old = self.processes_now(id, timeout)?;
        self.restart_project(id, profile_id, port)?;
        self.follow_start(id, &old, deadline)
    }

    fn processes_now(&self, id: ProjectId, timeout: Duration) -> AppResult<HashSet<ProcessKey>> {
        self.fresh_snapshot(timeout.min(FIRST_LOOK));
        Ok(keys(&self.find_project(id)?).collect())
    }

    /// Watches what was just started. `old` are the processes from before: some may take longer to
    /// end, and neither they nor their ports say anything about the new ones.
    fn follow_start(
        &self,
        id: ProjectId,
        old: &HashSet<ProcessKey>,
        deadline: Instant,
    ) -> AppResult<StartOutcome> {
        loop {
            // Before the scan: what a command leaves running when it ends is in the snapshot then.
            let mut alive = !self.live_managed(id).is_empty();
            let scanned = self.wait_for_scan(deadline);
            let snapshot = self.snapshot();
            let project = snapshot.projects.iter().find(|p| p.id == id);
            let project = project.ok_or(AppError::ProjectNotFound { id })?;
            let own_ports = snapshot.ports.iter().filter(|p| p.project_id == Some(id));
            if own_ports
                .flat_map(|port| &port.processes)
                .any(|p| !old.contains(&(p.pid, p.started_at)))
            {
                return Ok(StartOutcome::Listening(Box::new(project.clone())));
            }
            let late = Instant::now() >= deadline;
            if late {
                alive = !self.live_managed(id).is_empty();
            }
            if !alive && keys(project).all(|key| old.contains(&key)) {
                return Ok(StartOutcome::Ended {
                    log: self.last_words(id),
                });
            }
            if late {
                return Ok(StartOutcome::Running(Box::new(project.clone())));
            }
            if !scanned {
                self.pause(deadline);
            }
        }
    }

    fn last_words(&self, id: ProjectId) -> Vec<String> {
        match self.project_log(id, LAST_LINES) {
            Ok(log) => log.map(|log| log.lines).unwrap_or_default(),
            Err(err) => {
                tracing::warn!(project = id, %err, "no log of a command that has ended");
                Vec::new()
            }
        }
    }

    fn pause(&self, deadline: Instant) {
        let left = deadline.saturating_duration_since(Instant::now());
        std::thread::sleep(left.min(NO_SCANNER_PAUSE));
    }

    pub fn stop_and_wait(&self, id: ProjectId, timeout: Duration) -> AppResult<StopOutcome> {
        let deadline = Instant::now() + timeout;
        let asked = self.processes_now(id, timeout)?;
        let commands = self.live_managed(id);
        let report = self.stop_project(id, false)?;
        self.terminate_managed(id, &report.signaled);
        if asked.is_empty() && commands.is_empty() {
            return Ok(StopOutcome::Stopped);
        }
        loop {
            let scanned = self.wait_for_scan(deadline);
            let late = Instant::now() >= deadline;
            let processes = self.still_running(id, &asked, &commands);
            if processes == 0 && (scanned || late) {
                // A process can exit between sampling it and checking liveness. Publish its
                // disappearance before returning, without waiting on a concurrent new start.
                if !late && keys(&self.find_project(id)?).any(|key| asked.contains(&key)) {
                    self.wait_for_scan(deadline);
                }
                return Ok(StopOutcome::Stopped);
            }
            if late {
                return Ok(StopOutcome::StillRunning { processes });
            }
            if !scanned {
                self.pause(deadline);
            }
        }
    }

    /// How many of the processes `asked` to end and of LocalDeck's `commands` are left, with what
    /// they have started since.
    fn still_running(&self, id: ProjectId, asked: &HashSet<ProcessKey>, commands: &[u32]) -> u32 {
        let live = self.live_managed(id);
        let mut left: HashSet<u32> = asked.iter().filter(|p| is_alive(p)).map(|p| p.0).collect();
        // When someone has started the project again meanwhile, the new processes weren't asked.
        if live.iter().all(|pid| commands.contains(pid)) {
            if let Ok(project) = self.find_project(id) {
                left.extend(keys(&project).filter(is_alive).map(|p| p.0));
            }
        }
        left.extend(live.iter().filter(|pid| commands.contains(pid)));
        left.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::http_probe::{HttpProber, ProbeKey, ProbeResult};
    use crate::engine::providers::SysinfoProcessProvider;
    use crate::engine::raw::{ProcessProvider, SocketScan};
    use crate::engine::Engine;
    use crate::error::ErrorCode;
    use crate::models::{PrimaryCommand, RuntimeStatus};
    use crate::persistence::Database;
    use crate::platform::{send_signal, Signal};
    use crate::services::runtime::ScanResult;
    use crate::services::scanner::{spawn_scanner, Scanner};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc::channel;
    use std::thread;
    use tempfile::TempDir;

    /// Enough for a busy machine. Nothing waits this long when all is well.
    const PLENTY: Duration = Duration::from_secs(20);
    const LISTEN: &str = r#"exec perl -MIO::Socket::INET -e '
        my $socket = IO::Socket::INET->new(Listen => 1, LocalAddr => "127.0.0.1", LocalPort => $ENV{PORT} || 0)
            or die "no port: $!";
        sleep 60'"#;
    const IGNORE_TERM: &str =
        r#"exec perl -e '$SIG{TERM} = "IGNORE"; $| = 1; print "up\n"; sleep 60'"#;

    struct NoProbe;
    impl HttpProber for NoProbe {
        fn probe(&mut self, _k: &ProbeKey, _t: std::net::SocketAddr, _n: Instant) -> ProbeResult {
            ProbeResult::NotHttp
        }
        fn retain(&mut self, _l: &HashSet<ProbeKey>) {}
    }

    /// A project with `script` as its command, in a runtime with a real scanner.
    struct Deck {
        runtime: Arc<Runtime>,
        id: ProjectId,
        root: PathBuf,
        _tmp: TempDir,
    }

    impl Drop for Deck {
        fn drop(&mut self) {
            // The scanner ends when nobody can wake it any more.
            self.runtime.set_scan_trigger(channel().0);
            for process in SysinfoProcessProvider::new().snapshot().unwrap() {
                if process.cwd.is_some_and(|cwd| cwd.starts_with(&self.root)) {
                    let _ = send_signal(process.pid, Signal::Kill);
                }
            }
            for entry in lock(&self.runtime.state).managed.values_mut().flatten() {
                // A shell without a known folder isn't in the list above.
                let _ = entry.child.kill();
                let _ = entry.child.wait();
            }
        }
    }

    fn runtime(script: &str) -> Deck {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().join("project");
        fs::create_dir_all(root.join(".git")).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let folder = root.to_string_lossy().to_string();
        let mut db = Database::open_in_memory().unwrap();
        let id = db.upsert_project(&folder, 1).unwrap().id;
        let command = PrimaryCommand {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            cwd: folder,
            label: "test".into(),
            script: None,
        };
        db.set_primary_command(id, Some(&command)).unwrap();
        let engine = Engine::with_prober(None, Box::new(NoProbe));
        let runtime = Arc::new(Runtime::new(db, engine).unwrap());
        runtime.set_log_dir(tmp.path().join("logs"));
        // No scan comes by itself soon enough for these tests.
        runtime.pacing.set_window_active(false);
        Deck {
            runtime,
            id,
            root,
            _tmp: tmp,
        }
    }

    fn deck(script: &str) -> Deck {
        let deck = runtime(script);
        let mut scanner = Scanner::new();
        scanner.scan_once(&deck.runtime);
        spawn_scanner(deck.runtime.clone(), scanner, |_| {}).unwrap();
        deck
    }

    impl Deck {
        fn start(&self, timeout: Duration) -> StartOutcome {
            self.runtime
                .start_and_wait(self.id, None, None, timeout)
                .unwrap()
        }

        fn stop(&self, timeout: Duration) -> StopOutcome {
            self.runtime.stop_and_wait(self.id, timeout).unwrap()
        }

        fn wait_for_output(&self) {
            let deadline = Instant::now() + PLENTY;
            let has_output = || {
                let log = self.runtime.project_log(self.id, 1).unwrap();
                log.is_some_and(|log| !log.lines.is_empty())
            };
            while !has_output() {
                assert!(Instant::now() < deadline, "no output");
                thread::sleep(Duration::from_millis(10));
            }
        }
    }

    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    }

    #[test]
    fn a_start_returns_when_the_project_listens_and_a_restart_when_it_does_so_again() {
        let deck = deck(LISTEN);
        let (first, second) = (free_port(), free_port());
        let outcome = deck
            .runtime
            .start_and_wait(deck.id, None, Some(first), PLENTY);
        let Ok(StartOutcome::Listening(project)) = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(project.ports, [first]);
        let again = deck.runtime.start_and_wait(deck.id, None, None, PLENTY);
        assert_eq!(again.unwrap_err().code(), ErrorCode::ProjectAlreadyRunning);

        let outcome = deck
            .runtime
            .restart_and_wait(deck.id, None, Some(second), PLENTY);
        let Ok(StartOutcome::Listening(project)) = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(project.ports, [second]);

        assert_eq!(deck.stop(PLENTY), StopOutcome::Stopped);
        let project = deck.runtime.find_project(deck.id).unwrap();
        assert_eq!(project.runtime_status, RuntimeStatus::Stopped);
    }

    #[test]
    fn a_port_that_the_old_instance_left_open_does_not_count() {
        // The first run leaves a child that listens on; the second one is a worker.
        let listen = LISTEN.replace("exec perl", "perl").replace(
            "sleep 60'",
            r#"$SIG{TERM} = "IGNORE"; $| = 1; print "up\n"; sleep 60'"#,
        );
        let deck = deck(&format!(
            "if [ -e again ]; then exec sleep 60; fi; touch again; {listen} & wait"
        ));
        assert!(matches!(deck.start(PLENTY), StartOutcome::Listening(_)));
        deck.wait_for_output();
        let time = Duration::from_secs(3);
        let outcome = deck.runtime.restart_and_wait(deck.id, None, None, time);
        let Ok(StartOutcome::Running(project)) = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(project.ports.len(), 1, "it is still there");
    }

    #[test]
    fn a_command_that_fails_at_once_is_reported_with_its_last_lines() {
        let deck =
            deck("i=0; while [ $i -lt 30 ]; do echo $i; i=$((i+1)); done; echo no >&2; exit 3");
        let StartOutcome::Ended { log } = deck.start(PLENTY) else {
            panic!("it has ended");
        };
        assert_eq!(log.len(), LAST_LINES);
        assert_eq!((log[0].as_str(), log[19].as_str()), ("11", "no"));
    }

    #[test]
    fn what_a_command_leaves_running_counts_as_started() {
        let deck = deck(&format!("({LISTEN}) & exit 0"));
        assert!(matches!(deck.start(PLENTY), StartOutcome::Listening(_)));
    }

    #[test]
    fn a_worker_without_a_port_is_running_when_the_time_is_over() {
        let deck = deck("exec sleep 60");
        let StartOutcome::Running(project) = deck.start(Duration::from_secs(2)) else {
            panic!("it runs");
        };
        assert_eq!(project.processes.len(), 1);
    }

    #[test]
    fn a_process_that_ignores_the_request_is_counted_and_not_killed() {
        let deck = deck(IGNORE_TERM);
        assert_eq!(deck.stop(PLENTY), StopOutcome::Stopped, "not started yet");
        deck.runtime.start_project(deck.id, None, None).unwrap();
        deck.wait_for_output();
        assert_eq!(
            deck.stop(Duration::from_secs(2)),
            StopOutcome::StillRunning { processes: 1 }
        );
        assert_eq!(deck.runtime.live_managed(deck.id).len(), 1);
    }

    #[test]
    fn callers_at_the_same_time_get_one_start_and_one_stop() {
        let deck = deck(LISTEN);
        let start = || deck.runtime.start_and_wait(deck.id, None, None, PLENTY);
        let (a, b) = thread::scope(|scope| {
            let other = scope.spawn(start);
            (start(), other.join().unwrap())
        });
        let (started, refused) = if a.is_ok() { (a, b) } else { (b, a) };
        assert!(matches!(started, Ok(StartOutcome::Listening(_))));
        assert_eq!(
            refused.unwrap_err().code(),
            ErrorCode::ProjectAlreadyRunning
        );
        assert_eq!(deck.runtime.live_managed(deck.id).len(), 1);

        let stop = || deck.stop(PLENTY);
        let (a, b) = thread::scope(|scope| {
            let other = scope.spawn(stop);
            (stop(), other.join().unwrap())
        });
        assert_eq!((a, b), (StopOutcome::Stopped, StopOutcome::Stopped));
    }

    #[test]
    fn a_scan_that_had_begun_before_the_call_is_not_fresh() {
        let deck = runtime("");
        let runtime = &deck.runtime;
        let show = || {
            runtime.apply_scan(ScanResult {
                processes: Vec::new(),
                sockets: Ok(SocketScan::default()),
                duration_ms: 1,
            })
        };
        // Nobody scans: there is nothing to wait for.
        assert_eq!(runtime.fresh_snapshot(PLENTY).scanner.scan_count, 0);

        let (trigger, requests) = channel();
        runtime.set_scan_trigger(trigger);
        runtime.scans.begin();
        thread::scope(|scope| {
            let caller = scope.spawn(|| runtime.fresh_snapshot(PLENTY));
            requests.recv().unwrap();
            show();
            runtime.scans.begin();
            show();
            assert_eq!(caller.join().unwrap().scanner.scan_count, 2);
        });
        let last = runtime.fresh_snapshot(Duration::from_millis(20));
        assert_eq!(last.scanner.scan_count, 2, "the last one when time is over");
    }

    #[test]
    fn someone_else_who_asks_meanwhile_learns_where_it_listens_in_the_end() {
        let deck = deck(&format!("sleep 1; {LISTEN}"));
        deck.runtime.start_project(deck.id, None, None).unwrap();
        let project = deck.runtime.started_by_then(deck.id, PLENTY).unwrap();
        assert_eq!(project.ports.len(), 1);
        let again = deck.runtime.started_by_then(deck.id, PLENTY).unwrap();
        assert_eq!(again.ports, project.ports);
    }

    #[test]
    fn output_of_an_earlier_run_is_not_shown_for_one_started_elsewhere() {
        let deck = deck("echo mine");
        assert!(matches!(deck.start(PLENTY), StartOutcome::Ended { .. }));
        let log = || deck.runtime.project_log(deck.id, 10).unwrap();
        assert_eq!(
            log().unwrap().lines,
            ["mine"],
            "it has ended, so this is its last output"
        );

        // Start times have whole seconds.
        let file = deck._tmp.path().join(format!("logs/{}.log", deck.id));
        let before = std::time::SystemTime::now() - Duration::from_secs(5);
        fs::File::options()
            .append(true)
            .open(file)
            .unwrap()
            .set_modified(before)
            .unwrap();
        let mut elsewhere = std::process::Command::new("sleep")
            .arg("60")
            .current_dir(&deck.root)
            .spawn()
            .unwrap();
        let shown = deck.runtime.fresh_snapshot(PLENTY);
        assert_eq!(shown.projects[0].processes.len(), 1);
        assert_eq!(log(), None);
        elsewhere.kill().unwrap();
        elsewhere.wait().unwrap();
    }
}
