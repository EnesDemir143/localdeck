//! Restarting a remote project's own command with a profile or port, without touching what
//! LocalDeck did not start. The server is the same stand-in as in `remote_actions.rs`.

use localdeck_lib::engine::project_detector::DetectorConfig;
use localdeck_lib::engine::Engine;
use localdeck_lib::error::AppError;
use localdeck_lib::models::{
    ActionResult, ControlAction, ControlTarget, LaunchProfileInput, RemoteId,
};
use localdeck_lib::persistence::Database;
use localdeck_lib::services::remote::{Actor, SshPaths, Waits};
use localdeck_lib::services::runtime::Runtime;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tempfile::TempDir;

const SSH: &str = r#"
say() { echo "@@ld-$mark $*"; }
server=$here/server
case "$arg" in
*"/proc/[0-9]*/status"*)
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
	say present; echo "$here/web shop"
	say ports; say ports-exit 0
	say podman
	for file in "$server"/labels.*; do
		[ -f "$file" ] || continue
		id=${file##*/labels.}
		. "$server/part.$id"
		case "$state" in up) word=running status="Up 1 minute" ;; *) word=exited status="Exited ($code) 1 minute ago" ;; esac
		read -r project service _ <"$file"
		printf "%s\t%s\timage\t%s\t%s\t\t%s\t%s\t\"%s\"\t\"\"\n" "$id" "c-$id" "$word" "$status" "$project" "$service" "$here/web shop"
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

fn waits() -> Waits {
    Waits {
        stop: Duration::from_millis(400),
        start: Duration::from_millis(1_500),
        settle: Duration::from_millis(300),
        pause: Duration::from_millis(50),
    }
}

fn identity() -> String {
    let script =
        "{ [ -s /etc/machine-id ] && cat /etc/machine-id 2>/dev/null || uname -n; } | sha256sum | cut -c1-32 | tr -d '\\n'";
    let output = Command::new("sh").args(["-c", script]).output().unwrap();
    String::from_utf8(output.stdout).unwrap()
}

struct Harness {
    runtime: Runtime,
    id: RemoteId,
    folder: PathBuf,
    tmp: TempDir,
}

impl Harness {
    fn write(&self, path: &str, text: &str) {
        fs::write(self.tmp.path().join(path), text).unwrap();
    }

    fn bun(&self, script: &str) {
        self.write("home/tools/bun", &format!("#!/bin/sh\n{script}\n"));
        let bun = self.tmp.path().join("home/tools/bun");
        fs::set_permissions(bun, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn project(&self) -> String {
        format!("dir:{}", self.folder.display())
    }

    fn choose(&self, option: &str) {
        self.runtime
            .set_remote_primary_command(self.id, &self.project(), Some(option.to_owned()))
            .unwrap();
    }

    fn restart(
        &self,
        profile: Option<&str>,
        port: Option<u16>,
    ) -> Result<localdeck_lib::models::ActionOutcome, AppError> {
        self.runtime.start_or_restart_remote_project(
            Actor::User,
            self.id,
            &self.project(),
            profile.map(str::to_string),
            port,
            true,
        )
    }

    fn container(&self, letter: char, state: &str) -> String {
        let id = letter.to_string().repeat(64);
        self.write(&format!("server/part.{id}"), state);
        self.write(&format!("server/labels.{id}"), "\"shop\" \"app\" \"\"\n");
        id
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
        logs.iter()
            .map(|path| fs::read_to_string(path).unwrap())
            .collect()
    }
}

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

fn harness() -> Harness {
    let tmp = TempDir::new().unwrap();
    let at = |path: &str| tmp.path().join(path);
    let stand_ins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins");
    symlink(stand_ins.join("ssh"), at("ssh")).unwrap();
    fs::create_dir(at("server")).unwrap();
    for tool in ["systemctl", "systemd-run", "journalctl", "podman"] {
        symlink(stand_ins.join("server"), at("server").join(tool)).unwrap();
    }
    fs::write(at("ssh.sh"), SSH).unwrap();
    fs::write(at("identity"), identity()).unwrap();

    fs::create_dir_all(at("home/tools")).unwrap();
    fs::write(
        at("home/.profile"),
        "echo Welcome\nexport PORT=1\nPATH=\"$HOME/tools:$PATH\"\nfalse\n",
    )
    .unwrap();

    let folder = at("web shop");
    fs::create_dir(&folder).unwrap();
    fs::write(
        folder.join("package.json"),
        r#"{"scripts":{"dev":"vite","worker":"bun w.ts"},"devDependencies":{"vite":"8"}}"#,
    )
    .unwrap();
    fs::write(folder.join("bun.lock"), "").unwrap();
    fs::write(folder.join(".env"), "SECRET=1").unwrap();

    let mut db = Database::open_in_memory().unwrap();
    let remote = db
        .insert_remote("box", "box", &identity(), 1)
        .unwrap()
        .unwrap();
    let root = folder.to_str().unwrap();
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
    let h = Harness {
        runtime,
        id: remote.id,
        folder,
        tmp,
    };
    h.bun("echo \"$* in $(pwd) on $PORT\"; exec sleep 60");
    h
}

#[test]
fn a_running_command_restarts_with_a_profile_and_port() {
    let h = harness();
    h.choose("pkg:dev");
    h.runtime
        .set_remote_launch_profiles(
            h.id,
            &h.project(),
            vec![LaunchProfileInput {
                id: None,
                name: "Worker".into(),
                options: vec!["pkg:worker".into()],
            }],
        )
        .unwrap();
    let snapshot = h.runtime.refresh_remote(h.id).unwrap();
    let profile = snapshot.projects[0].launch_profiles[0].id.clone();

    let started = h
        .runtime
        .start_remote_project(Actor::User, h.id, &h.project(), None, Some(4000))
        .unwrap();
    assert_eq!(started.result, ActionResult::Done, "{started:?}");
    assert!(
        h.logs()[0].contains("run dev --port 4000"),
        "{:?}",
        h.logs()
    );

    let restarted = h.restart(Some(&profile), Some(4123)).unwrap();
    assert_eq!(restarted.result, ActionResult::Done, "{restarted:?}");
    assert_eq!(restarted.message, "Web Shop was restarted.");
    assert!(
        h.logs()[0].contains("run worker --port 4123"),
        "{:?}",
        h.logs()
    );
    assert!(h.logs()[0].contains("on 4123"), "{:?}", h.logs());

    // The normal Restart repeats what the profile restart last started.
    let again = h
        .runtime
        .control_remote(
            Actor::User,
            h.id,
            &ControlTarget::Project(h.project()),
            ControlAction::Restart,
        )
        .unwrap();
    assert_eq!(again.result, ActionResult::Done, "{again:?}");
    assert!(
        h.logs()[0].contains("run worker --port 4123"),
        "{:?}",
        h.logs()
    );
}

#[test]
fn a_refused_profile_or_port_stops_nothing() {
    let h = harness();
    h.choose("pkg:dev");
    let started = h
        .runtime
        .start_remote_project(Actor::User, h.id, &h.project(), None, Some(4000))
        .unwrap();
    assert_eq!(started.result, ActionResult::Done, "{started:?}");
    let changes = h.changes();
    let logs = h.logs();

    let unknown_profile = h.restart(Some("gone"), None).unwrap_err();
    assert!(
        matches!(unknown_profile, AppError::InvalidInput(_)),
        "{unknown_profile:?}"
    );
    assert_eq!(h.changes(), changes, "nothing may be stopped or started");
    assert_eq!(h.logs(), logs);

    let bad_port = h.restart(None, Some(0)).unwrap_err();
    assert!(
        matches!(bad_port, AppError::InvalidInput(_)),
        "{bad_port:?}"
    );
    assert_eq!(h.changes(), changes, "nothing may be stopped or started");
    assert_eq!(h.logs(), logs);
}

#[test]
fn a_service_project_is_not_restarted_as_a_command() {
    let h = harness();
    h.container('a', "state=up run=1 code=0");
    h.choose("pkg:dev");
    let before = h.changes();

    let refused = h.restart(None, Some(4123)).unwrap_err();
    match refused {
        AppError::Unsupported(message) => assert!(
            message.contains("not running a LocalDeck command"),
            "{message}"
        ),
        other => panic!("unexpected error: {other:?}"),
    }
    assert_eq!(h.changes(), before, "the container must be left alone");

    let restarted = h
        .runtime
        .control_remote(
            Actor::User,
            h.id,
            &ControlTarget::Project(h.project()),
            ControlAction::Restart,
        )
        .unwrap();
    assert_eq!(restarted.result, ActionResult::Done, "{restarted:?}");
    assert!(
        h.changes()
            .iter()
            .any(|call| call.contains("podman restart")),
        "{:?}",
        h.changes()
    );
}
