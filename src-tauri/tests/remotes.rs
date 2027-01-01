//! Remotes from the IPC commands down to a child process, with a script standing in for `ssh`.

use localdeck_lib::engine::project_detector::DetectorConfig;
use localdeck_lib::engine::Engine;
use localdeck_lib::persistence::Database;
use localdeck_lib::register_commands;
use localdeck_lib::services::remote::SshPaths;
use localdeck_lib::services::runtime::Runtime;
use localdeck_lib::services::tunnels::types::ToolPaths;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::WebviewWindow;
use tempfile::TempDir;

const DEADLINE: Duration = Duration::from_secs(20);
/// The process that listens on the server.
const REMOTE_PID: u32 = 700;

/// What the script prints, with the mark it was given.
const SEND: &str = r#"sed "s/^@@ld /@@ld-$mark /" "$here/server.txt""#;

const SERVER: &str = r#"Last login: yesterday
@@ld begin
@@ld system
Linux
home-server
@@ld identity
0123456789abcdef0123456789abcdef
@@ld homes
/home/dev
@@ld processes
/proc/700/status:Name:	python3
/proc/700/status:VmRSS:	   2048 kB
@@ld cgroups
/proc/700/cgroup:0::/user.slice/user@1000.service/app.slice/notes.service
@@ld folders
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/700/cwd -> /home/dev/notes
@@ld roots
@@ld ports
LISTEN 0 5 127.0.0.1:18780 0.0.0.0:* users:(("python3",pid=700,fd=3))
@@ld ports-exit 0
@@ld serve
{"TCP":{"443":{"HTTPS":true}},"Web":{"home-server.tail1.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18780"}}}}}
@@ld serve-exit 0
@@ld end
"#;

struct Harness {
    webview: WebviewWindow<tauri::test::MockRuntime>,
    runtime: Arc<Runtime>,
    tmp: TempDir,
}

fn harness() -> Harness {
    let tmp = TempDir::new().unwrap();
    let stand_in = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins/ssh");
    symlink(stand_in, tmp.path().join("ssh")).unwrap();
    fs::write(tmp.path().join("server.txt"), SERVER).unwrap();
    fs::write(tmp.path().join("ssh.sh"), SEND).unwrap();
    fs::write(tmp.path().join("config"), "Host web db *.lan\n").unwrap();

    let engine = Engine::new(DetectorConfig::default());
    let runtime = Arc::new(Runtime::new(Database::open_in_memory().unwrap(), engine).unwrap());
    runtime.set_tool_paths(ToolPaths::default());
    runtime.set_ssh_paths(SshPaths {
        ssh: Some(tmp.path().join("ssh")),
        config: Some(tmp.path().join("config")),
    });
    let app = register_commands(mock_builder())
        .manage(runtime.clone())
        .build(mock_context(noop_assets()))
        .unwrap();
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    // The app must outlive the webview handle used by the test.
    std::mem::forget(app);
    Harness {
        webview,
        runtime,
        tmp,
    }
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

    fn add(&self, target: &str) -> Result<Value, Value> {
        self.call("add_remote", json!({ "target": target }))
    }

    /// What `ssh` does from now on.
    fn ssh(&self, script: &str) {
        fs::write(self.tmp.path().join("ssh.sh"), script).unwrap();
    }

    /// Every call that ran the script.
    fn connections(&self) -> Vec<String> {
        let args = fs::read_to_string(self.tmp.path().join("ssh.args")).unwrap_or_default();
        args.lines().map(str::to_string).collect()
    }
}

#[test]
fn a_remote_from_adding_to_removing() {
    let h = harness();
    assert_eq!(h.call("list_remotes", json!({})).unwrap(), json!([]));
    let remote = h.add("web").unwrap();
    assert_eq!(remote["name"], "home-server");
    assert_eq!(remote["target"], "web");
    let id = &remote["id"];
    assert_eq!(h.call("list_remotes", json!({})).unwrap(), json!([remote]));

    let connections = h.connections();
    assert_eq!(connections.len(), 1);
    assert!(connections[0].contains("-oBatchMode=yes"));
    assert!(connections[0].ends_with(" -- web <script>"));

    let snapshot = h.call("refresh_remote", json!({ "remoteId": id })).unwrap();
    assert_eq!(snapshot["remoteId"], *id);
    let project = &snapshot["projects"][0];
    assert_eq!(project["name"], "Notes");
    assert_eq!(project["ports"], json!([18780]));
    assert_eq!(project["url"], "https://home-server.tail1.ts.net/");
    assert_eq!(project["url"], snapshot["addresses"][0]["url"]);
    assert_eq!(project["processes"][0]["pid"], REMOTE_PID);

    let again = h.add(" web ").unwrap_err();
    assert_eq!(again["code"], "INVALID_INPUT", "added already");
    assert_eq!(h.connections().len(), 2, "nothing was read for that");

    h.call("remove_remote", json!({ "remoteId": id })).unwrap();
    for command in ["remove_remote", "refresh_remote"] {
        let err = h.call(command, json!({ "remoteId": id })).unwrap_err();
        assert_eq!(err["code"], "REMOTE_NOT_FOUND", "{command}");
    }
    assert_eq!(h.call("list_remotes", json!({})).unwrap(), json!([]));
}

#[test]
fn a_project_is_remembered_with_what_the_user_decided_until_it_is_forgotten() {
    let h = harness();
    let id = h.add("web").unwrap()["id"].clone();
    let refresh = || h.call("refresh_remote", json!({ "remoteId": id })).unwrap();
    let change = |command: &str, mut more: Value| {
        more["remoteId"] = id.clone();
        more["projectId"] = json!("dir:/home/dev/notes");
        h.call(command, more)
    };
    change("set_remote_project_name", json!({ "name": " My notes " })).unwrap();
    change("set_remote_project_favorite", json!({ "favorite": true })).unwrap();
    let running = change("forget_remote_project", json!({})).unwrap_err();
    assert!(running["message"].as_str().unwrap().contains("running"));
    let project = refresh()["projects"][0].clone();
    assert_eq!(project["name"], "My notes");
    assert_eq!(project["detectedName"], "Notes");
    assert_eq!(project["favorite"], true);

    // It ends, and the server is asked whether its folder is still there.
    let stopped = SERVER
        .replace("/proc/700/", "/proc/x/")
        .replace("@@ld roots\n", "@@ld present\n@@asked\n@@ld roots\n");
    let (before, after) = stopped.split_once("@@asked\n").unwrap();
    fs::write(h.tmp.path().join("server.txt"), before).unwrap();
    fs::write(h.tmp.path().join("after.txt"), after).unwrap();
    let after = SEND.replace("server.txt", "after.txt");
    h.ssh(&format!("{SEND}; cat; {after}"));
    let project = refresh()["projects"][0].clone();
    assert_eq!(project["status"], "stopped");
    assert_eq!(project["name"], "My notes");

    h.ssh(&format!("{SEND}; {after}"));
    assert_eq!(refresh()["projects"], json!([]), "its folder is gone");
    h.ssh(&format!("{SEND}; cat; {after}"));
    assert_eq!(
        refresh()["projects"][0]["favorite"],
        true,
        "but not forgotten"
    );

    change("forget_remote_project", json!({})).unwrap();
    assert_eq!(refresh()["projects"], json!([]));
    assert!(change("forget_remote_project", json!({})).is_err());
}

#[test]
fn a_target_that_looks_like_an_option_never_reaches_ssh() {
    let h = harness();
    for target in ["-oProxyCommand=touch x", "-v", "a b", "a;b", ""] {
        assert_eq!(h.add(target).unwrap_err()["code"], "INVALID_INPUT");
    }
    assert!(h.connections().is_empty());
}

#[test]
fn a_server_that_cannot_be_read_is_not_added_and_says_why() {
    let h = harness();
    h.ssh("echo 'Host key verification failed.' >&2; exit 255");
    let err = h.add("web").unwrap_err();
    assert_eq!(err["code"], "REMOTE_UNAVAILABLE");
    assert_eq!(err["context"]["fixCommand"], "ssh web");
    h.ssh(&format!("{SEND} | head -c 200"));
    let err = h.add("web").unwrap_err();
    assert!(err["message"].as_str().unwrap().contains("ended before"));
    assert_eq!(h.call("list_remotes", json!({})).unwrap(), json!([]));
}

#[test]
fn a_server_without_a_machine_identity_is_not_added() {
    let h = harness();
    for bad in ["", "machine-one", &"g".repeat(32)] {
        let text = SERVER.replace("0123456789abcdef0123456789abcdef", bad);
        fs::write(h.tmp.path().join("server.txt"), text).unwrap();
        let err = h.add("web").unwrap_err();
        assert_eq!(err["code"], "REMOTE_UNAVAILABLE", "{bad:?}");
        assert!(
            err["message"].as_str().unwrap().contains("identity"),
            "{bad:?}: {err}"
        );
        assert_eq!(h.call("list_remotes", json!({})).unwrap(), json!([]));
    }
}

#[test]
fn only_addresses_of_the_last_answer_can_be_opened() {
    let h = harness();
    let id = h.add("web").unwrap()["id"].clone();
    let open = |address: &str| {
        let args = json!({ "remoteId": id, "addressId": address });
        h.call("open_remote_address", args).unwrap_err()
    };
    for address in ["https://example.com", "serve:https://example.com/", ""] {
        assert_eq!(open(address)["code"], "INVALID_INPUT");
    }
    let unknown = json!({ "remoteId": 99, "addressId": "x" });
    let err = h.call("open_remote_address", unknown).unwrap_err();
    assert_eq!(err["code"], "REMOTE_NOT_FOUND");
}

#[test]
fn a_process_of_a_remote_cannot_be_signalled() {
    let h = harness();
    h.add("web").unwrap();
    for command in ["terminate_process", "force_kill_process"] {
        let args = json!({ "pid": REMOTE_PID, "startedAt": null });
        let err = h.call(command, args).unwrap_err();
        assert_eq!(err["code"], "PROCESS_NOT_FOUND");
    }
}

/// The first connection waits until the test lets it go on, so the others meet it on its way.
#[test]
fn reading_at_the_same_time_neither_blocks_others_nor_connects_for_each() {
    let h = harness();
    let id = h.add("web").unwrap()["id"].as_i64().unwrap();
    h.ssh(&format!(
        r#"while [ ! -e "$here/go" ]; do sleep 0.02; done; {SEND}"#
    ));
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let runtime = h.runtime.clone();
            std::thread::spawn(move || runtime.refresh_remote(id).unwrap())
        })
        .collect();
    let deadline = Instant::now() + DEADLINE;
    while h.connections().len() < 2 {
        assert!(Instant::now() < deadline, "no connection");
        std::thread::yield_now();
    }
    // Everything else goes on meanwhile.
    assert_eq!(h.runtime.list_remotes().unwrap().len(), 1);
    std::thread::sleep(Duration::from_millis(100));
    fs::write(h.tmp.path().join("go"), "").unwrap();
    for reader in readers {
        assert_eq!(reader.join().unwrap().projects.len(), 1);
    }
    assert_eq!(h.connections().len(), 2, "one to add it, one for all four");
}

#[test]
fn hosts_from_the_config_are_offered() {
    let h = harness();
    h.add("db").unwrap();
    let hosts = h.call("list_remote_candidates", json!({})).unwrap();
    assert_eq!(
        hosts,
        json!([
            { "target": "web", "hostName": "web.example.com", "user": "dev", "online": null, "added": false },
            { "target": "db", "hostName": "db.example.com", "user": "dev", "online": null, "added": true },
        ])
    );
    fs::remove_file(h.tmp.path().join("config")).unwrap();
    let none = h.call("list_remote_candidates", json!({})).unwrap();
    assert_eq!(none, json!([]));
}
