//! Actions on a remote from the IPC commands down to the scripts, which run here as they would on a
//! server: one stand-in is `ssh`, another one is the server's systemd and Podman.

use localdeck_lib::engine::project_detector::DetectorConfig;
use localdeck_lib::engine::Engine;
use localdeck_lib::error::AppError;
use localdeck_lib::models::{
    AgentAccess, ControlAction, ControlTarget, RemoteAgentAccess, RemoteId, Settings,
};
use localdeck_lib::persistence::Database;
use localdeck_lib::register_commands;
use localdeck_lib::services::remote::{Actor, SshPaths, Waits};
use localdeck_lib::services::runtime::Runtime;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::WebviewWindow;
use tempfile::TempDir;

const DEADLINE: Duration = Duration::from_secs(20);
/// Long enough that a test which has to wait for it fails.
const LONG: Duration = Duration::from_secs(60);

/// What `ssh` does: answers the big look from what the stand-in of the server knows, and runs
/// everything else. `cut` is a connection that breaks when something is changed, and `down` one that
/// can't be opened any more.
const SSH: &str = r#"
say() { echo "@@ld-$mark $*"; }
server=$here/server
case "$arg" in
*"/proc/[0-9]*/status"*)
	if [ -e "$here/block" ]; then
		touch "$here/blocked"
		while [ -e "$here/block" ]; do sleep 0.01; done
	fi
	say begin
	say system; echo Linux; echo home-server
	say identity; cat "$here/identity"; echo
	say account; echo 1000; echo dev; echo /home/dev
	say systemd
	say user-units-exit 0
	say user-units
	for file in "$server"/part.*.service; do
		[ -f "$file" ] || continue
		. "$file"
		case "$state$code" in up*) word=active ;; down0) word=inactive ;; *) word=failed ;; esac
		name=${file##*/part.}
		echo "Id=$name"; echo LoadState=loaded; echo "ActiveState=$word"; echo SubState=running
		echo Type=simple; echo CanStart=yes; echo CanStop=yes; echo MainPID=0
		echo "FragmentPath=/home/dev/.config/systemd/user/$name"
		echo
	done
	say linger; echo Linger=yes
	say journal; echo user
	say present; cat "$here/present"
	say ports; say ports-exit 0
	say podman
	for file in "$server"/labels.*; do
		[ -f "$file" ] || continue
		id=${file##*/labels.}
		. "$server/part.$id"
		case "$state" in up) word=running status="Up 1 minute" ;; *) word=exited status="Exited ($code) 1 minute ago" ;; esac
		read -r project service _ <"$file"
		printf "%s\t%s\timage\t%s\t%s\t\t%s\t%s\t\"/srv/shop\"\t\"\"\n" "$id" "c-$id" "$word" "$status" "$project" "$service"
	done
	say podman-exit 0
	say end
	;;
*" /proc/net/tcp "*)
	say begin; say listening
	cat "$here/listening"
	[ ! -f "$here/listening.next" ] || mv "$here/listening.next" "$here/listening"
	say end
	;;
*)
	[ ! -e "$here/down" ] || exit 255
	export HOME="$here/home" SHELL=/bin/sh PATH="$server:$PATH"
	case "$arg" in
	*"read -r verb"* | *systemd-run*)
		if [ -e "$here/cut" ]; then
			sh -c "$arg" | grep -v " end$"
			exit 255
		fi
		;;
	esac
	sh -c "$arg"
	;;
esac
"#;

const WEB: &str = "user:web.service";

struct Harness {
    webview: WebviewWindow<tauri::test::MockRuntime>,
    runtime: Arc<Runtime>,
    id: RemoteId,
    /// Of `dir:<folder>`, a project with a `package.json` that the remote was seen to have.
    folder: PathBuf,
    tmp: TempDir,
}

fn waits() -> Waits {
    Waits {
        stop: Duration::from_millis(400),
        start: Duration::from_millis(1_500),
        settle: Duration::from_millis(300),
        pause: Duration::from_millis(50),
    }
}

/// As the scripts find out which machine this is.
fn identity() -> String {
    let script =
        "{ [ -s /etc/machine-id ] && cat /etc/machine-id || uname -n; } | sha256sum | cut -c1-32 | tr -d '\\n'";
    let output = Command::new("sh").args(["-c", script]).output().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

fn harness() -> Harness {
    harness_of(&identity())
}

fn harness_of(machine: &str) -> Harness {
    harness_at(machine, "web shop")
}

fn harness_at(machine: &str, folder_at: &str) -> Harness {
    let tmp = TempDir::new().unwrap();
    let at = |path: &str| tmp.path().join(path);
    let stand_ins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins");
    symlink(stand_ins.join("ssh"), at("ssh")).unwrap();
    fs::create_dir(at("server")).unwrap();
    for tool in ["systemctl", "systemd-run", "journalctl", "podman"] {
        symlink(stand_ins.join("server"), at("server").join(tool)).unwrap();
    }
    fs::write(at("ssh.sh"), SSH).unwrap();
    fs::write(at("identity"), machine).unwrap();

    // `bun` is only found by a login shell, whose files talk and fail.
    fs::create_dir_all(at("home/tools")).unwrap();
    let profile = "echo Welcome\nexport PORT=1\nPATH=\"$HOME/tools:$PATH\"\nfalse\n";
    fs::write(at("home/.profile"), profile).unwrap();

    let folder = at(folder_at);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("package.json"),
        r#"{"scripts":{"dev":"vite","worker":"bun w.ts"},"devDependencies":{"vite":"8"}}"#,
    )
    .unwrap();
    fs::write(folder.join("bun.lock"), "").unwrap();
    fs::write(folder.join(".env"), "SECRET=1").unwrap();

    let mut db = Database::open_in_memory().unwrap();
    let remote = db.insert_remote("box", "box", machine, 1).unwrap().unwrap();
    let root = folder.to_str().unwrap();
    fs::write(at("present"), format!("{root}\n")).unwrap();
    db.touch_remote_projects(
        remote.id,
        &[(&format!("dir:{root}"), "Web Shop", Some(root))],
        1,
    )
    .unwrap();
    let runtime = Runtime::new(db, Engine::new(DetectorConfig::default())).unwrap();
    runtime.set_ssh_paths(SshPaths {
        ssh: Some(at("ssh")),
        config: None,
    });
    runtime.set_remote_waits(waits());
    let runtime = Arc::new(runtime);
    let app = register_commands(mock_builder())
        .manage(runtime.clone())
        .build(mock_context(noop_assets()))
        .unwrap();
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    // The app must outlive the webview handle used by the test.
    std::mem::forget(app);
    let h = Harness {
        webview,
        runtime,
        id: remote.id,
        folder,
        tmp,
    };
    h.bun("echo \"$* in $(pwd) on $PORT\"; exec sleep 60");
    h
}

impl Harness {
    fn call(&self, cmd: &str, body: Value) -> Result<Value, Value> {
        let response = get_ipc_response(
            &self.webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )?;
        match response {
            InvokeResponseBody::Json(text) => Ok(serde_json::from_str(&text).unwrap()),
            InvokeResponseBody::Raw(_) => panic!("unexpected raw response"),
        }
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.tmp.path().join(path), text).unwrap();
    }

    /// What the program of the project does.
    fn bun(&self, script: &str) {
        self.write("home/tools/bun", &format!("#!/bin/sh\n{script}\n"));
        let bun = self.tmp.path().join("home/tools/bun");
        fs::set_permissions(bun, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn project(&self) -> String {
        format!("dir:{}", self.folder.display())
    }

    fn choose(&self, option: &str) {
        let args = json!({ "remoteId": self.id, "projectId": self.project(), "optionId": option });
        self.call("set_remote_primary_command", args).unwrap();
    }

    fn start(&self, profile: Option<&str>, port: Option<u16>) -> Result<Value, Value> {
        let args = json!({
            "remoteId": self.id, "projectId": self.project(), "profileId": profile, "port": port,
        });
        self.call("start_remote_project", args)
    }

    fn control(&self, kind: &str, id: &str, action: &str) -> Result<Value, Value> {
        let target = json!({ "kind": kind, "id": id });
        let args = json!({ "remoteId": self.id, "target": target, "action": action });
        self.call("control_remote", args)
    }

    fn web(&self, state: &str) {
        self.write("server/part.web.service", state);
    }

    /// Of Compose project `shop`, called `c-<id>` outside it.
    fn container(&self, letter: char, state: &str, service: &str, needs: &str) -> String {
        let id = letter.to_string().repeat(64);
        self.write(&format!("server/part.{id}"), state);
        let labels = format!("\"shop\" \"{service}\" \"{needs}\"\n");
        self.write(&format!("server/labels.{id}"), &labels);
        id
    }

    /// Waits until `path` is there, or fails the test.
    fn wait_for(&self, path: &str) {
        let begun = Instant::now();
        while !self.tmp.path().join(path).exists() {
            assert!(begun.elapsed() < DEADLINE, "never wrote {path}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Calls of the server's tools that change something.
    fn changes(&self) -> Vec<String> {
        let calls = fs::read_to_string(self.tmp.path().join("server/calls")).unwrap_or_default();
        let reads = [
            " show ",
            "podman inspect",
            "podman logs",
            "journalctl",
            "reset-failed",
        ];
        calls
            .lines()
            .filter(|call| !reads.iter().any(|read| call.contains(read)))
            .map(str::to_string)
            .collect()
    }

    /// What the program of each of the project's units has printed, in the order of the units.
    fn logs(&self) -> Vec<String> {
        let files = fs::read_dir(self.tmp.path().join("server")).unwrap();
        let mut logs: Vec<PathBuf> = files
            .map(|file| file.unwrap().path())
            .filter(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("log.")
            })
            .collect();
        logs.sort();
        let read = |path: &PathBuf| fs::read_to_string(path).unwrap();
        logs.iter().map(read).collect()
    }
}

/// Commands that a failed test leaves behind end here too.
impl Drop for Harness {
    fn drop(&mut self) {
        for file in fs::read_dir(self.tmp.path().join("server")).unwrap() {
            let path = file.unwrap().path();
            if path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("pid.")
            {
                if let Ok(pid) = fs::read_to_string(path) {
                    let _ = Command::new("kill").arg(pid.trim()).output();
                }
            }
        }
    }
}

#[test]
fn a_command_runs_in_the_login_shell_and_a_restart_repeats_its_port() {
    let h = harness();
    let args = json!({ "remoteId": h.id, "projectId": h.project() });
    let scripts = h.call("list_remote_project_scripts", args).unwrap();
    assert_eq!(scripts["packageManager"], "bun");
    assert_eq!(scripts["suggestedOption"], "pkg:dev");
    h.choose("pkg:dev");

    let started = h.start(None, Some(4123)).unwrap();
    assert_eq!(started["result"], "done", "{started}");
    let folder = fs::canonicalize(&h.folder).unwrap();
    // The port wins over what the login files say.
    let said = format!("run dev --port 4123 in {} on 4123\n", folder.display());
    assert_eq!(h.logs(), [format!("Welcome\n{said}")]);

    let again = h.start(None, None).unwrap_err();
    assert_eq!(again["message"], "It is running already.");

    let restarted = h.control("project", &h.project(), "restart").unwrap();
    assert_eq!(restarted["result"], "done", "{restarted}");
    assert!(h.logs()[0].ends_with(&said), "{:?}", h.logs());
    let stopped = h.control("project", &h.project(), "stop").unwrap();
    assert_eq!(stopped["message"], "Web Shop has stopped.");
    let started = h.control("project", &h.project(), "start").unwrap();
    assert_eq!(started["result"], "done");
    assert!(h.logs()[0].ends_with(&said), "{:?}", h.logs());
}

#[test]
fn all_commands_of_a_profile_run_or_none() {
    let h = harness();
    let save = |options: Value| {
        let profiles = json!([{ "name": "All", "options": options }]);
        let args = json!({ "remoteId": h.id, "projectId": h.project(), "profiles": profiles });
        h.call("set_remote_launch_profiles", args)
    };
    let err = save(json!(["pkg:dev", "pkg:rm -rf"])).unwrap_err();
    assert_eq!(err["code"], "INVALID_INPUT");
    save(json!(["pkg:dev", "pkg:worker"])).unwrap();
    let snapshot = h.runtime.refresh_remote(h.id).unwrap();
    let profile = snapshot.projects[0].launch_profiles[0].id.clone();

    h.write("server/refuses.2.service", "");
    let refused = h.start(Some(&profile), None).unwrap_err();
    assert!(refused["message"]
        .as_str()
        .unwrap()
        .contains("Access denied"));
    let units = h.runtime.refresh_remote(h.id).unwrap().units;
    assert!(units.is_empty(), "the first one was ended again: {units:?}");

    fs::remove_file(h.tmp.path().join("server/refuses.2.service")).unwrap();
    let started = h.start(Some(&profile), None).unwrap();
    assert_eq!(started["result"], "done", "{started}");
    assert_eq!(h.logs().len(), 2);
    assert!(h.logs()[1].contains("run worker"));
    let stopped = h.control("project", &h.project(), "stop").unwrap();
    assert_eq!(stopped["result"], "done");
    assert_eq!(
        h.start(Some("gone"), None).unwrap_err()["code"],
        "INVALID_INPUT"
    );
}

#[test]
fn a_command_that_fails_at_once_says_why_and_can_be_started_again() {
    let h = harness();
    h.choose("pkg:dev");
    h.bun("echo \"no such port, --token abc\" >&2; exit 3");
    let err = h.start(None, None).unwrap_err();
    let message = err["message"].as_str().unwrap();
    assert!(message.starts_with("`bun run dev` ended with status 3."));
    assert!(
        message.ends_with("\nno such port, --token [redacted]"),
        "{message}"
    );

    h.bun("true");
    let ended = h.start(None, None).unwrap();
    assert_eq!(ended["result"], "unconfirmed", "{ended}");
    h.bun("exec sleep 60");
    assert_eq!(h.start(None, None).unwrap()["result"], "done");
}

#[test]
fn a_program_the_server_does_not_have_is_named_and_nothing_starts() {
    let h = harness();
    h.choose("pkg:dev");
    fs::remove_file(h.tmp.path().join("home/tools/bun")).unwrap();
    // This machine may have one of its own.
    h.write("home/.profile", "PATH=/usr/bin:/bin\n");
    let err = h.start(None, None).unwrap_err();
    assert_eq!(err["message"], "`bun` was not found on the server.");
    assert!(h.changes().is_empty());
}

#[test]
fn two_starts_at_the_same_moment_run_it_once() {
    let h = harness();
    h.choose("pkg:dev");
    let start = || {
        let (runtime, project) = (h.runtime.clone(), h.project());
        let id = h.id;
        std::thread::spawn(move || {
            runtime.start_remote_project(Actor::User, id, &project, None, None)
        })
    };
    let (one, two) = (start(), start());
    let ends = [one.join().unwrap().is_ok(), two.join().unwrap().is_ok()];
    assert_eq!(ends.iter().filter(|ok| **ok).count(), 1);
    assert_eq!(h.changes().len(), 1, "{:?}", h.changes());
}

#[test]
fn a_service_is_stopped_started_and_restarted() {
    let h = harness();
    h.web("state=up run=1 code=0");
    for (action, message) in [
        ("stop", "web.service has stopped."),
        ("start", "web.service is running."),
        ("restart", "web.service was restarted."),
    ] {
        let end = h.control("unit", WEB, action).unwrap();
        assert_eq!(end, json!({ "result": "done", "message": message }));
    }
    let refused = h.control("unit", WEB, "start").unwrap_err();
    assert_eq!(refused["code"], "UNSUPPORTED_OPERATION");
    assert_eq!(refused["message"], "It is running already.");
    assert_eq!(h.changes().len(), 3);
    let unknown = h.control("unit", "user:--now.service", "stop").unwrap_err();
    assert_eq!(unknown["code"], "INVALID_INPUT");

    h.write("server/fails.web.service", "7");
    let failed = h.control("unit", WEB, "restart").unwrap_err();
    let message = failed["message"].as_str().unwrap();
    assert!(message.contains("ended with status 7"), "{message}");
}

#[test]
fn a_stop_never_becomes_a_kill_by_itself() {
    let h = harness();
    h.web("state=up run=1 code=0");
    h.write("server/stubborn.web.service", "");
    let end = h.control("unit", WEB, "stop").unwrap();
    assert_eq!(end["result"], "unconfirmed");
    assert!(end["message"].as_str().unwrap().contains("Force stop"));
    assert!(!h.changes().iter().any(|call| call.contains("kill")));
    let end = h.control("unit", WEB, "forceStop").unwrap();
    assert_eq!(end["result"], "done");
    assert!(h
        .changes()
        .last()
        .unwrap()
        .contains("kill --signal=SIGKILL"));
}

#[test]
fn containers_of_a_project_follow_their_dependencies() {
    let h = harness();
    let down = "state=down run=1 code=0";
    let app = h.container(
        'a',
        down,
        "app",
        "db:service_healthy:false,cache:service_started:true",
    );
    let db = h.container('b', down, "db", "");
    let cache = h.container('c', down, "cache", "db:service_started:true");
    let project = "compose:shop:/srv/shop";
    let order = || {
        let changes = h.changes();
        let ids = changes.iter().map(|call| call.rsplit(' ').next().unwrap());
        ids.map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(
        h.control("project", project, "start").unwrap()["result"],
        "done"
    );
    assert_eq!(order(), [db.clone(), cache.clone(), app.clone()]);
    assert_eq!(
        h.control("project", project, "stop").unwrap()["result"],
        "done"
    );
    assert_eq!(order()[3..], [app, cache, db]);
}

#[test]
fn a_container_that_restarts_by_itself_is_not_taken_for_restarted() {
    let h = harness();
    let id = h.container('a', "state=up run=4 code=0", "app", "");
    let target = format!("podman:{id}");
    let end = h.control("container", &target, "restart").unwrap();
    assert_eq!(end["message"], "app was restarted.");
    h.write(&format!("server/fails.{id}"), "1");
    let err = h.control("container", &target, "restart").unwrap_err();
    assert!(err["message"]
        .as_str()
        .unwrap()
        .contains("`app` ended with status 1"));
}

#[test]
fn a_lost_connection_is_unknown_and_never_stopped() {
    let h = harness();
    h.web("state=up run=1 code=0");
    h.write("cut", "");
    // It breaks, but the server answers again: then what it shows counts.
    let end = h.control("unit", WEB, "stop").unwrap();
    assert_eq!(end["result"], "done");

    h.web("state=up run=2 code=0");
    h.write(
        "ssh.sh",
        &SSH.replace("exit 255\n\t\tfi", ": >\"$here/down\"; exit 255\n\t\tfi"),
    );
    let end = h.control("unit", WEB, "stop").unwrap();
    assert_eq!(end["result"], "unconfirmed");
    let message = end["message"].as_str().unwrap();
    assert!(
        message.contains("nobody knows whether web.service has stopped"),
        "{message}"
    );
}

#[test]
fn a_wait_can_be_cancelled_and_leaves_the_target_free() {
    let h = harness();
    h.runtime.set_remote_waits(Waits {
        stop: LONG,
        ..waits()
    });
    h.web("state=up run=1 code=0");
    h.write("server/stubborn.web.service", "");
    let target = ControlTarget::Unit(WEB.into());
    let waiting = {
        let (runtime, id, target) = (h.runtime.clone(), h.id, target.clone());
        std::thread::spawn(move || {
            runtime.control_remote(Actor::User, id, &target, ControlAction::Stop)
        })
    };
    let begun = Instant::now();
    while h.changes().is_empty() {
        assert!(begun.elapsed() < DEADLINE, "never asked");
        std::thread::sleep(Duration::from_millis(10));
    }
    let busy = h.control("unit", WEB, "forceStop").unwrap_err();
    assert!(busy["message"].as_str().unwrap().contains("still busy"));
    let args = json!({ "remoteId": h.id, "target": target });
    let asked = Instant::now();
    h.call("cancel_remote_action", args).unwrap();
    assert!(matches!(waiting.join().unwrap(), Err(AppError::Cancelled)));
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(
        h.control("unit", WEB, "forceStop").unwrap()["result"],
        "done"
    );
}

#[test]
fn nothing_is_done_on_another_machine() {
    // The big look still names the machine that was added, the actions find this one.
    let h = harness_of("11111111111111111111111111111111");
    h.runtime.refresh_remote(h.id).unwrap();
    h.web("state=up run=1 code=0");
    let err = h.control("unit", WEB, "stop").unwrap_err();
    assert_eq!(err["code"], "REMOTE_UNAVAILABLE");
    assert!(err["message"].as_str().unwrap().contains("Another machine"));
    assert!(h.changes().is_empty());
}

#[test]
fn an_agent_needs_the_switch_and_learns_no_log_without_the_other_one() {
    let h = harness();
    h.choose("pkg:dev");
    h.bun("echo inside-the-log; exit 3");
    let start = || {
        let project = h.project();
        let err = h
            .runtime
            .start_remote_project(Actor::Agent, h.id, &project, None, None);
        err.unwrap_err()
    };
    let settings = Settings {
        agent_access: AgentAccess::Control,
        ..h.runtime.settings()
    };
    h.runtime.update_settings(settings).unwrap();
    assert!(matches!(start(), AppError::RemoteAccessDenied(_)));
    assert!(h.changes().is_empty());

    let allow = |read_logs: bool| {
        let access = RemoteAgentAccess {
            control: true,
            read_logs,
            ..Default::default()
        };
        h.runtime.set_remote_agent_access(h.id, access).unwrap();
    };
    allow(false);
    let forced = h.runtime.control_remote(
        Actor::Agent,
        h.id,
        &ControlTarget::Project(h.project()),
        ControlAction::ForceStop,
    );
    assert!(matches!(forced, Err(AppError::RemoteAccessDenied(_))));
    assert!(h.changes().is_empty());
    let message = start().to_string();
    assert!(message.contains("status 3"), "{message}");
    assert!(!message.contains("inside-the-log"));
    allow(true);
    assert!(start().to_string().contains("inside-the-log"));
    // What a program said never gets into the activity, whoever may read it.
    let activity = h.runtime.list_remote_activity(h.id).unwrap();
    assert_eq!(activity.len(), 2);
    for event in activity {
        assert!(event.by_agent);
        assert_eq!(event.detail.unwrap(), "`bun run dev` ended with status 3.");
    }
}

#[test]
fn a_long_folder_with_trailing_space_is_read_and_started_as_it_is() {
    let name = format!("long/{}/{}/web shop ", "a".repeat(150), "b".repeat(150));
    let h = harness_at(&identity(), &name);
    let root = h.folder.to_str().unwrap().to_string();
    assert!(root.len() > 300 && root.ends_with(' '), "{}", root.len());

    let args = json!({ "remoteId": h.id, "projectId": h.project() });
    let scripts = h.call("list_remote_project_scripts", args).unwrap();
    assert_eq!(scripts["packageManager"], "bun");
    h.choose("pkg:dev");
    let snapshot = h.runtime.refresh_remote(h.id).unwrap();
    let project = snapshot
        .projects
        .iter()
        .find(|project| project.id == h.project())
        .unwrap();
    assert_eq!(project.root_path.as_deref(), Some(root.as_str()));

    let started = h.start(None, Some(4123)).unwrap();
    assert_eq!(started["result"], "done", "{started}");
    let folder = fs::canonicalize(&h.folder).unwrap();
    let said = format!("run dev --port 4123 in {} on 4123\n", folder.display());
    assert_eq!(h.logs(), [format!("Welcome\n{said}")]);
}

#[test]
fn transient_units_use_literal_percent_and_dollar_in_the_working_directory() {
    let h = harness_at(&identity(), "web %s $x");
    h.choose("pkg:dev");
    let started = h.start(None, None).unwrap();
    assert_eq!(started["result"], "done", "{started}");
    let folder = fs::canonicalize(&h.folder).unwrap();
    let said = format!("run dev in {} on 1\n", folder.display());
    assert_eq!(h.logs(), [format!("Welcome\n{said}")]);
}

#[test]
fn a_restart_does_not_start_commands_without_the_capability() {
    let h = harness();
    h.choose("pkg:dev");
    assert_eq!(h.start(None, None).unwrap()["result"], "done");
    let before = h.changes().len();
    // The user manager runs, but what it starts would end at logout.
    let ssh = fs::read_to_string(h.tmp.path().join("ssh.sh")).unwrap();
    h.write(
        "ssh.sh",
        &ssh.replace("say linger; echo Linger=yes", "say linger; echo Linger=no"),
    );
    let err = h.control("project", &h.project(), "restart").unwrap_err();
    assert_eq!(err["code"], "UNSUPPORTED_OPERATION", "{err}");
    assert!(
        err["message"].as_str().unwrap().contains("logs out"),
        "{err}"
    );
    assert_eq!(h.changes().len(), before, "{:?}", h.changes());
}

#[test]
fn an_agent_permission_removed_during_the_look_stops_the_action() {
    let h = harness();
    h.choose("pkg:dev");
    h.runtime
        .update_settings(Settings {
            agent_access: AgentAccess::Control,
            ..h.runtime.settings()
        })
        .unwrap();
    h.runtime
        .set_remote_agent_access(
            h.id,
            RemoteAgentAccess {
                control: true,
                read_logs: true,
                ..Default::default()
            },
        )
        .unwrap();
    h.write("block", "");
    let (runtime, id, project) = (h.runtime.clone(), h.id, h.project());
    let action = std::thread::spawn(move || {
        runtime.start_remote_project(Actor::Agent, id, &project, None, None)
    });
    h.wait_for("blocked");
    h.runtime
        .set_remote_agent_access(
            h.id,
            RemoteAgentAccess {
                control: false,
                ..Default::default()
            },
        )
        .unwrap();
    fs::remove_file(h.tmp.path().join("block")).unwrap();
    let end = action.join().unwrap();
    assert!(
        matches!(end, Err(AppError::RemoteAccessDenied(_))),
        "{end:?}"
    );
    assert!(h.changes().is_empty(), "{:?}", h.changes());
}

#[test]
fn an_agent_whose_log_access_is_removed_gets_no_log_from_a_failing_action() {
    let h = harness();
    h.choose("pkg:dev");
    h.runtime
        .update_settings(Settings {
            agent_access: AgentAccess::Control,
            ..h.runtime.settings()
        })
        .unwrap();
    h.runtime
        .set_remote_agent_access(
            h.id,
            RemoteAgentAccess {
                control: true,
                read_logs: true,
                ..Default::default()
            },
        )
        .unwrap();
    h.runtime.set_remote_waits(Waits {
        settle: Duration::from_secs(5),
        ..waits()
    });
    let fail = h.tmp.path().join("fail");
    let ready = h.tmp.path().join("ready");
    h.bun(&format!(
        "echo inside-the-log\ntouch '{}'\nwhile [ ! -f '{}' ]; do sleep 0.02; done\nexit 3",
        ready.display(),
        fail.display()
    ));
    let (runtime, id, project) = (h.runtime.clone(), h.id, h.project());
    let action = std::thread::spawn(move || {
        runtime.start_remote_project(Actor::Agent, id, &project, None, None)
    });
    h.wait_for("ready");
    h.runtime
        .set_remote_agent_access(
            h.id,
            RemoteAgentAccess {
                control: true,
                read_logs: false,
                ..Default::default()
            },
        )
        .unwrap();
    fs::write(&fail, "").unwrap();
    let end = action.join().unwrap().unwrap_err();
    let message = end.to_string();
    assert!(message.contains("status 3"), "{message}");
    assert!(!message.contains("inside-the-log"), "{message}");
}

#[test]
fn a_free_port_is_asked_for_once_more_before_it_is_offered() {
    let h = harness();
    let line = |port: u16| {
        format!("  0: 00000000:{port:04X} 00000000:0000 0A 00000000:00000000 00:0 0 1000 0 1 1\n")
    };
    h.write("listening", &line(3000));
    // Someone takes the one that was free at the first look.
    h.write("listening.next", &(line(3000) + &line(3001)));
    let args = json!({ "remoteId": h.id, "preferred": 3000 });
    let port = h.call("suggest_remote_free_port", args.clone()).unwrap();
    assert_eq!(port, 3002);
    h.write(
        "ssh.sh",
        "echo \"@@ld-$mark begin\"; echo \"@@ld-$mark end\"",
    );
    let err = h.call("suggest_remote_free_port", args).unwrap_err();
    assert_eq!(
        err["code"], "PORT_SCAN_FAILED",
        "an unknown port is not a free one"
    );
}
