//! Logs and activity of remotes through the core and the IPC commands, with a script standing in for
//! `ssh`. How logs are read is tested next to the code, where a snapshot can be given.

use localdeck_lib::engine::project_detector::DetectorConfig;
use localdeck_lib::engine::Engine;
use localdeck_lib::error::AppError;
use localdeck_lib::models::{
    ActionResult, AgentAccess, ControlTarget, RemoteActivityEvent, RemoteActivityKind,
    RemoteAgentAccess, RemoteId, Settings,
};
use localdeck_lib::persistence::Database;
use localdeck_lib::register_commands;
use localdeck_lib::services::remote::{Actor, SshPaths};
use localdeck_lib::services::runtime::Runtime;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Arc;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::WebviewWindow;
use tempfile::TempDir;

/// A server on which nothing runs.
const SERVER: &str = r#"cat <<END
@@ld-$mark begin
@@ld-$mark system
Linux
home-server
@@ld-$mark identity
0123456789abcdef0123456789abcdef
@@ld-$mark ports
@@ld-$mark ports-exit 0
@@ld-$mark end
END
"#;

struct Harness {
    webview: WebviewWindow<tauri::test::MockRuntime>,
    runtime: Arc<Runtime>,
    id: RemoteId,
    tmp: TempDir,
}

fn harness(mut db: Database) -> Harness {
    let tmp = TempDir::new().unwrap();
    let stand_in = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins/ssh");
    symlink(stand_in, tmp.path().join("ssh")).unwrap();
    fs::write(tmp.path().join("ssh.sh"), SERVER).unwrap();
    let remote = db
        .insert_remote("box", "box", "0123456789abcdef0123456789abcdef", 1)
        .unwrap();
    let id = remote.unwrap().id;
    for (at, kind) in [
        (1, RemoteActivityKind::Started),
        (2, RemoteActivityKind::Stopped),
    ] {
        let event = RemoteActivityEvent {
            id: 0,
            kind,
            target: "web".into(),
            project_id: None,
            result: ActionResult::Done,
            detail: None,
            by_agent: at == 2,
            created_at: at,
        };
        db.insert_remote_activity(id, &event).unwrap();
    }
    let engine = Engine::new(DetectorConfig::default());
    let runtime = Arc::new(Runtime::new(db, engine).unwrap());
    runtime.set_ssh_paths(SshPaths {
        ssh: Some(tmp.path().join("ssh")),
        config: None,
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
        id,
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

    fn connected(&self) -> bool {
        self.tmp.path().join("ssh.args").exists()
    }
}

#[test]
fn activity_is_listed_newest_first_and_cleared_for_a_known_remote_only() {
    let h = harness(Database::open_in_memory().unwrap());
    let known = json!({ "remoteId": h.id });
    let events = h.call("list_remote_activity", known.clone()).unwrap();
    assert_eq!(events[0]["kind"], "stopped");
    assert_eq!(events[0]["byAgent"], true);
    assert_eq!(events[1]["createdAt"], 1);
    for command in ["list_remote_activity", "clear_remote_activity"] {
        let err = h.call(command, json!({ "remoteId": 99 })).unwrap_err();
        assert_eq!(err["code"], "REMOTE_NOT_FOUND", "{command}");
    }
    h.call("clear_remote_activity", known.clone()).unwrap();
    assert_eq!(h.call("list_remote_activity", known).unwrap(), json!([]));
    assert!(!h.connected());
}

#[test]
fn a_log_is_looked_for_on_the_server_if_it_was_not_read_yet() {
    let h = harness(Database::open_in_memory().unwrap());
    let read = |remote: RemoteId| {
        let target = json!({ "kind": "unit", "id": "user:web.service" });
        let args = json!({ "remoteId": remote, "target": target });
        h.call("read_remote_log", args).unwrap_err()
    };
    assert_eq!(read(99)["code"], "REMOTE_NOT_FOUND");
    assert!(!h.connected());
    let err = read(h.id);
    assert_eq!(err["code"], "INVALID_INPUT");
    assert!(err["message"].as_str().unwrap().contains("no longer there"));
    assert!(h.connected());
}

#[test]
fn an_agent_without_the_permission_causes_no_connection() {
    let h = harness(Database::open_in_memory().unwrap());
    let target = ControlTarget::Unit("user:web.service".into());
    let read = || h.runtime.read_remote_log(Actor::Agent, h.id, &target, 10);
    let settings = Settings {
        agent_access: AgentAccess::Control,
        ..h.runtime.settings()
    };
    h.runtime.update_settings(settings).unwrap();
    assert!(matches!(read(), Err(AppError::RemoteAccessDenied(_))));
    assert!(!h.connected());
    let access = RemoteAgentAccess {
        read_logs: true,
        ..Default::default()
    };
    h.runtime.set_remote_agent_access(h.id, access).unwrap();
    assert!(matches!(read(), Err(AppError::InvalidInput(_))));
    assert!(h.connected());
}
