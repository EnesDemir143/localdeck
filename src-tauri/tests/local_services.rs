//! The systemd units and containers of this machine through the core, with `tests/stand-ins/services`
//! linked into the test's own bin folder as the systemctl, journalctl, docker, podman, ss, uname and
//! loginctl that the scripts find on the PATH they are run with.

use localdeck_lib::engine::project_detector::DetectorConfig;
use localdeck_lib::engine::Engine;
use localdeck_lib::error::AppError;
use localdeck_lib::models::{ActionResult, ControlAction, ControlTarget, ServiceLog};
use localdeck_lib::persistence::Database;
use localdeck_lib::services::remote::Waits;
use localdeck_lib::services::runtime::Runtime;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const WEB: &str = "user:web.service";
const PORTS: &str = "user:ports.service";
/// 64 hex digits, as the container tools give ids.
const DB: &str = "4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d";
const JOB: &str = "4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a";

/// Every command the shell scripts and the stand-ins call. `timeout` is left out on purpose so the
/// script's `limit` is empty and calls cannot outlive the test.
const CORE: [&str; 15] = [
    "basename", "cat", "cut", "date", "dirname", "getconf", "grep", "head", "id", "ls", "sed",
    "sort", "tail", "tr", "wc",
];

fn waits() -> Waits {
    Waits {
        stop: Duration::from_millis(300),
        start: Duration::from_millis(600),
        settle: Duration::from_millis(80),
        pause: Duration::from_millis(20),
    }
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// Copies no tools, only links the core ones the scripts need from the machine running the tests.
fn link_core(bin: &Path) {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for name in CORE {
        let found = std::env::split_paths(&path)
            .map(|dir| dir.join(name))
            .find(|candidate| is_executable(candidate));
        if let Some(found) = found {
            symlink(found, bin.join(name)).unwrap();
        }
    }
}

struct Harness {
    runtime: Arc<Runtime>,
    _tmp: TempDir,
    bin: PathBuf,
}

/// `tools` are the stand-ins on the script's PATH besides `uname`, which answers Linux.
fn harness(tools: &[&str]) -> Harness {
    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    link_core(&bin);
    let stand_in = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins/services");
    for tool in std::iter::once(&"uname").chain(tools) {
        symlink(&stand_in, bin.join(tool)).unwrap();
    }
    let runtime = Runtime::new(
        Database::open_in_memory().unwrap(),
        Engine::new(DetectorConfig::default()),
    )
    .unwrap();
    runtime.set_local_script_path(bin.clone());
    runtime.set_remote_waits(waits());
    Harness {
        runtime: Arc::new(runtime),
        _tmp: tmp,
        bin,
    }
}

impl Harness {
    fn write(&self, name: &str, text: &str) {
        fs::write(self.bin.join(name), text).unwrap();
    }

    fn unit(&self, scope: &str, name: &str, state: &str, run: u32) {
        self.write(
            &format!("unit.{scope}.{name}"),
            &format!("state={state}\nrun={run}\ncode=0\n"),
        );
    }

    fn container(&self, engine: &str, id: &str, fields: &[(&str, &str)]) {
        let text: String = fields
            .iter()
            .map(|(key, value)| format!("{key}={value}\n"))
            .collect();
        self.write(&format!("container.{engine}.{id}"), &text);
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.bin.join("calls")).unwrap_or_default()
    }

    /// Calls that change something.
    fn changes(&self) -> Vec<String> {
        let verbs = [" start ", " stop ", " restart ", " kill "];
        self.calls()
            .lines()
            .filter(|line| verbs.iter().any(|verb| line.contains(verb)))
            .map(str::to_string)
            .collect()
    }

    fn services(&self) -> localdeck_lib::models::LocalServices {
        self.runtime.local_services().unwrap()
    }

    fn wait_until_told(&self, needle: &str, after: usize) {
        let begun = Instant::now();
        loop {
            if self
                .changes()
                .iter()
                .filter(|call| call.contains(needle))
                .count()
                > after
            {
                return;
            }
            assert!(
                begun.elapsed() < Duration::from_secs(10),
                "never asked for {needle}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn unit_target() -> ControlTarget {
    ControlTarget::Unit(WEB.into())
}

fn container_target() -> ControlTarget {
    ControlTarget::Container(format!("podman:{DB}"))
}

/// What a stand-in unit with the usual two user units and three containers looks like.
fn populated() -> Harness {
    let h = harness(&[
        "ss",
        "loginctl",
        "systemctl",
        "journalctl",
        "docker",
        "podman",
    ]);
    h.unit("user", "web.service", "up", 1);
    h.unit("user", "ports.service", "up", 1);
    h.unit("user", "dbus.service", "up", 1);
    h.write(
        "fragment.user.ports.service",
        "/usr/lib/systemd/user/ports.service\n",
    );
    h.write(
        "fragment.user.dbus.service",
        "/usr/lib/systemd/user/dbus.service\n",
    );
    // `ports.service` is not set up by hand; it holds the port that makes it shown.
    let uid = unsafe { libc::geteuid() };
    h.write(
        "ss.out",
        &format!(
            "LISTEN 0 5 127.0.0.1:3000 0.0.0.0:* users:((\"node\",pid=700,fd=3)) uid:{uid} ino:1 sk:1 cgroup:/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/ports.service <->\n"
        ),
    );
    h.container(
        "podman",
        DB,
        &[
            ("name", "db"),
            ("image", "postgres:18"),
            ("state", "up"),
            ("run", "1"),
            ("code", "0"),
            ("ports", "0.0.0.0:5432->5432/tcp"),
            ("project", ""),
            ("service", ""),
            ("folder", ""),
            ("unit", ""),
        ],
    );
    h.container(
        "podman",
        JOB,
        &[
            ("name", "job"),
            ("image", "worker:1"),
            ("state", "up"),
            ("run", "1"),
            ("code", "0"),
            ("project", "shop"),
            ("service", "worker"),
            ("folder", ""),
            ("unit", "web.service"),
        ],
    );
    h.container(
        "docker",
        "c3",
        &[
            ("name", "cache"),
            ("image", "redis:7"),
            ("state", "down"),
            ("run", "2"),
            ("code", "0"),
            ("project", ""),
            ("service", ""),
            ("folder", ""),
            ("unit", ""),
        ],
    );
    h
}

#[test]
fn list_units_and_containers_with_capabilities_and_controls() {
    let h = populated();
    let services = h.services();

    assert!(services.capabilities.user_units.available);
    assert!(services.capabilities.docker.available);
    assert!(services.capabilities.podman.available);
    assert!(services.capabilities.journal.available);
    assert!(services.capabilities.start_commands.available);
    assert!(services.notes.is_empty(), "{:?}", services.notes);
    assert!(services.checked_at > 0);

    // Set up by hand or holding a port; never a distribution service nor a project's.
    let units: Vec<&str> = services.units.iter().map(|u| u.id.as_str()).collect();
    assert_eq!(units, [PORTS, WEB]);
    assert!(services.units.iter().all(|u| u.project_id.is_none()));
    let web = services.units.iter().find(|u| u.id == WEB).unwrap();
    assert!(web.controls.stop.available && web.controls.restart.available);
    assert!(!web.controls.start.available);
    assert_eq!(
        web.controls.start.reason.as_deref(),
        Some("It is running already.")
    );
    assert!(web.controls.logs.available);

    let containers: Vec<&str> = services
        .containers
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(containers, ["cache", "db", "worker"]);
    let cache = services
        .containers
        .iter()
        .find(|c| c.name == "cache")
        .unwrap();
    assert_eq!(cache.id, "docker:c3");
    assert!(cache.controls.start.available && !cache.controls.stop.available);
    let db = services.containers.iter().find(|c| c.name == "db").unwrap();
    assert_eq!(db.id, format!("podman:{DB}"));
    assert_eq!(db.ports, [5432]);
    assert!(db.controls.stop.available && !db.controls.start.available);
    // A unit runs `worker`: the container itself is not controlled, its service is.
    let worker = services
        .containers
        .iter()
        .find(|c| c.name == "worker")
        .unwrap();
    assert_eq!(worker.id, format!("podman:{JOB}"));
    if unsafe { libc::geteuid() } != 0 {
        assert!(!worker.controls.stop.available);
        assert!(worker
            .controls
            .stop
            .reason
            .as_deref()
            .unwrap()
            .contains("web.service runs it"));
    }
    assert!(worker.controls.logs.available);
    assert!(h.changes().is_empty(), "{:?}", h.changes());
}

#[test]
fn start_stop_restart_and_force_stop_a_unit_and_a_container() {
    let h = harness(&["ss", "loginctl", "systemctl", "podman"]);
    h.unit("user", "web.service", "down", 0);
    h.container(
        "podman",
        DB,
        &[
            ("name", "db"),
            ("image", "postgres:18"),
            ("state", "up"),
            ("run", "1"),
            ("code", "0"),
            ("ports", "5432"),
        ],
    );

    let started = h
        .runtime
        .control_local_service(&unit_target(), ControlAction::Start)
        .unwrap();
    assert_eq!(started.result, ActionResult::Done);
    assert_eq!(started.message, "web.service is running.");
    let services = h.services();
    let web = services.units.iter().find(|u| u.id == WEB).unwrap();
    assert_eq!(web.state, localdeck_lib::models::UnitState::Running);
    assert!(web.controls.stop.available && !web.controls.start.available);

    let refused = h
        .runtime
        .control_local_service(&unit_target(), ControlAction::Start)
        .unwrap_err();
    assert!(matches!(&refused, AppError::Unsupported(why) if why == "It is running already."));
    assert_eq!(h.changes().len(), 1, "{:?}", h.changes());

    let restarted = h
        .runtime
        .control_local_service(&unit_target(), ControlAction::Restart)
        .unwrap();
    assert_eq!(restarted.result, ActionResult::Done);
    assert_eq!(restarted.message, "web.service was restarted.");
    assert_eq!(h.changes().len(), 2);

    let stopped = h
        .runtime
        .control_local_service(&unit_target(), ControlAction::Stop)
        .unwrap();
    assert_eq!(stopped.result, ActionResult::Done);
    assert_eq!(stopped.message, "web.service has stopped.");
    let services = h.services();
    let web = services.units.iter().find(|u| u.id == WEB).unwrap();
    assert_eq!(web.state, localdeck_lib::models::UnitState::Stopped);
    assert!(web.controls.start.available && !web.controls.stop.available);
}

#[test]
fn containers_are_started_stopped_and_force_stopped() {
    let h = harness(&["ss", "loginctl", "podman"]);
    h.container(
        "podman",
        DB,
        &[
            ("name", "db"),
            ("image", "postgres:18"),
            ("state", "up"),
            ("run", "1"),
            ("code", "0"),
            ("ports", "5432"),
        ],
    );
    let target = container_target();
    let stopped = h
        .runtime
        .control_local_service(&target, ControlAction::Stop)
        .unwrap();
    assert_eq!(stopped.result, ActionResult::Done);
    assert_eq!(stopped.message, "db has stopped.");
    let db = h
        .services()
        .containers
        .into_iter()
        .find(|c| c.name == "db")
        .unwrap();
    assert!(db.controls.start.available && !db.controls.stop.available);

    let started = h
        .runtime
        .control_local_service(&target, ControlAction::Start)
        .unwrap();
    assert_eq!(started.result, ActionResult::Done);
    let ended = h
        .runtime
        .control_local_service(&target, ControlAction::ForceStop)
        .unwrap();
    assert_eq!(ended.result, ActionResult::Done);
    assert_eq!(ended.message, "db was ended.");
    assert!(h
        .changes()
        .iter()
        .any(|call| call.starts_with("podman kill ")));
}

#[test]
fn a_stop_that_does_not_happen_is_unconfirmed_and_a_wait_can_be_cancelled() {
    let h = harness(&["ss", "loginctl", "systemctl"]);
    h.unit("user", "web.service", "up", 1);
    h.write("stubborn.web.service", "");
    let target = unit_target();

    let unconfirmed = h
        .runtime
        .control_local_service(&target, ControlAction::Stop)
        .unwrap();
    assert_eq!(unconfirmed.result, ActionResult::Unconfirmed);
    assert!(
        unconfirmed.message.contains("still runs"),
        "{}",
        unconfirmed.message
    );
    assert_eq!(
        h.services().units[0].state,
        localdeck_lib::models::UnitState::Running
    );

    let already = h
        .changes()
        .iter()
        .filter(|call| call.contains(" stop "))
        .count();
    h.runtime.set_remote_waits(Waits {
        stop: Duration::from_secs(30),
        ..waits()
    });
    let waiting = {
        let (runtime, target) = (h.runtime.clone(), target.clone());
        std::thread::spawn(move || runtime.control_local_service(&target, ControlAction::Stop))
    };
    h.wait_until_told(" stop ", already);
    let busy = h
        .runtime
        .control_local_service(&target, ControlAction::ForceStop)
        .unwrap_err();
    assert!(matches!(&busy, AppError::InvalidInput(why) if why.contains("still busy")));
    let asked = Instant::now();
    h.runtime.cancel_local_service_action(&target).unwrap();
    assert!(matches!(waiting.join().unwrap(), Err(AppError::Cancelled)));
    assert!(asked.elapsed() < Duration::from_secs(2));

    // The target is free again: force stop ends it although it ignores stop.
    h.runtime.set_remote_waits(waits());
    let ended = h
        .runtime
        .control_local_service(&target, ControlAction::ForceStop)
        .unwrap();
    assert_eq!(ended.result, ActionResult::Done);
}

fn texts(log: &ServiceLog) -> Vec<&str> {
    log.lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn logs_of_a_unit_and_a_container_are_read_here() {
    let h = harness(&["ss", "loginctl", "systemctl", "journalctl", "podman"]);
    h.unit("user", "web.service", "up", 1);
    h.write(
        "journal.web.service",
        r#"{"MESSAGE":"started","__REALTIME_TIMESTAMP":"1798822226100000"}
{"MESSAGE":"ready on 3000","__REALTIME_TIMESTAMP":"1798822226200000"}
"#,
    );
    h.container(
        "podman",
        DB,
        &[
            ("name", "db"),
            ("image", "postgres:18"),
            ("state", "up"),
            ("run", "1"),
            ("code", "0"),
            ("ports", "5432"),
        ],
    );
    h.write(
        &format!("log.{DB}"),
        "2027-01-01T16:50:26Z hello\n2027-01-01T16:50:27Z token=abc\n",
    );

    let log = h
        .runtime
        .read_local_service_log(&unit_target(), 100)
        .unwrap();
    assert_eq!(texts(&log), ["started", "ready on 3000"]);
    assert_eq!(log.lines[0].at, Some(1_798_822_226_100));
    assert!(!log.more);

    let log = h
        .runtime
        .read_local_service_log(&container_target(), 10)
        .unwrap();
    let texts = texts(&log);
    assert_eq!(texts.len(), 2);
    assert_eq!(texts[0], "hello");
    assert!(texts[1].contains("[redacted]"), "{:?}", texts[1]);
    assert!(log.lines[0].at.is_some());
    assert!(h.calls().contains("--user-unit=web.service"));
    assert!(h.calls().contains("podman logs --timestamps --tail 11"));
}

#[test]
fn a_project_is_not_a_target_here_and_nothing_is_run_for_one() {
    let h = populated();
    let project = ControlTarget::Project("dir:/srv/web".into());
    for result in [
        h.runtime
            .control_local_service(&project, ControlAction::Stop)
            .map(|_| ()),
        h.runtime.cancel_local_service_action(&project),
        h.runtime.read_local_service_log(&project, 10).map(|_| ()),
    ] {
        let err = result.unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
        assert!(err.to_string().contains("remote"), "{err}");
    }
    assert!(h.changes().is_empty(), "{:?}", h.changes());

    let gone = h
        .runtime
        .control_local_service(
            &ControlTarget::Unit("user:gone.service".into()),
            ControlAction::Stop,
        )
        .unwrap_err();
    assert!(matches!(&gone, AppError::InvalidInput(why) if why.contains("no longer here")));
    assert!(h.changes().is_empty(), "{:?}", h.changes());
}

#[test]
fn without_systemd_or_engines_capabilities_are_honest_and_lists_are_empty() {
    let h = harness(&["ss"]);
    let services = h.services();
    assert!(!services.capabilities.user_units.available);
    assert!(services
        .capabilities
        .user_units
        .reason
        .as_deref()
        .unwrap()
        .contains("systemd"));
    assert!(!services.capabilities.system_units.available);
    assert!(!services.capabilities.journal.available);
    assert!(!services.capabilities.docker.available);
    assert!(services
        .capabilities
        .docker
        .reason
        .as_deref()
        .unwrap()
        .contains("Docker isn't installed"));
    assert!(!services.capabilities.podman.available);
    assert!(!services.capabilities.start_commands.available);
    assert!(services.units.is_empty());
    assert!(services.containers.is_empty());
    assert!(services.notes.is_empty(), "{:?}", services.notes);

    // An engine alone still shows its containers, without systemd.
    let h = harness(&["ss", "docker"]);
    h.container(
        "docker",
        "c3",
        &[
            ("name", "cache"),
            ("image", "redis:7"),
            ("state", "up"),
            ("run", "1"),
            ("code", "0"),
        ],
    );
    let services = h.services();
    assert!(!services.capabilities.user_units.available);
    assert!(services.capabilities.docker.available);
    assert_eq!(services.containers.len(), 1);
    assert_eq!(services.containers[0].name, "cache");
}

#[cfg(target_os = "macos")]
#[test]
fn on_macos_without_stand_ins_it_says_linux_only() {
    let runtime = Runtime::new(
        Database::open_in_memory().unwrap(),
        Engine::new(DetectorConfig::default()),
    )
    .unwrap();
    let err = runtime.local_services().unwrap_err();
    assert!(
        matches!(&err, AppError::Unsupported(message) if message.contains("Linux")),
        "{err:?}"
    );
}
