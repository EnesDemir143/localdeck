//! Agent access over the real socket: a real MCP client, and the built program as the bridge.

use localdeck_lib::engine::http_probe::{HttpProber, ProbeKey, ProbeResult};
use localdeck_lib::engine::raw::{RawProcess, RawSocket, SocketScan};
use localdeck_lib::engine::Engine;
use localdeck_lib::mcp::AgentServer;
use localdeck_lib::models::{AccessLevel, AgentAccess};
use localdeck_lib::persistence::Database;
use localdeck_lib::register_commands;
use localdeck_lib::services::runtime::{Runtime, ScanResult};
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs::{self, Permissions};
use std::future::Future;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const READ_TOOLS: [&str; 12] = [
    "get_project",
    "get_remote",
    "get_remote_project",
    "list_ports",
    "list_projects",
    "list_remote_ports",
    "list_remote_services",
    "list_remote_tunnels",
    "list_remotes",
    "read_logs",
    "suggest_free_port",
    "suggest_remote_free_port",
];
const CONTROL_TOOLS: [&str; 12] = [
    "control_remote_service",
    "forward_remote_port",
    "read_remote_logs",
    "restart_project",
    "restart_remote_project",
    "share_remote_port",
    "start_project",
    "start_remote_project",
    "stop_project",
    "stop_remote_forward",
    "stop_remote_project",
    "stop_remote_tunnel",
];
/// Planted wherever a command line, a script or a program's path could leak from.
const SECRET: &str = "hunter2";
/// Above every real process id, so that nothing real can be meant.
const PID: u32 = 2_000_000_000;

type Client = RunningService<RoleClient, ()>;

struct NoProbe;
impl HttpProber for NoProbe {
    fn probe(&mut self, _key: &ProbeKey, _to: SocketAddr, _now: Instant) -> ProbeResult {
        ProbeResult::NotHttp
    }
    fn retain(&mut self, _live: &HashSet<ProbeKey>) {}
}

struct App {
    server: AgentServer,
    runtime: Arc<Runtime>,
    root: PathBuf,
    data_dir: PathBuf,
    _tmp: TempDir,
}

/// The folder of the app's data below `home`, as the bridge looks for it.
fn data_dir(home: &Path) -> PathBuf {
    let base = match cfg!(target_os = "macos") {
        true => "Library/Application Support",
        false => ".local/share",
    };
    home.join(base).join("com.ogunbaysal.localdeck")
}

fn project(root: &Path, folder: &str, name: &str) -> PathBuf {
    let path = root.join(folder);
    fs::create_dir_all(path.join(".git")).unwrap();
    let manifest = json!({
        "name": name,
        "scripts": { "dev": format!("TOKEN={SECRET} vite") },
        "devDependencies": { "vite": "1" },
    });
    fs::write(path.join("package.json"), manifest.to_string()).unwrap();
    path
}

/// `shop` runs on port 5173; `shop/libs/cart`, `a/twin` and `b/twin` are stopped.
fn scan(shop: &Path) -> ScanResult {
    ScanResult {
        processes: vec![RawProcess {
            pid: PID,
            parent_pid: Some(1),
            name: "node".into(),
            executable: Some(PathBuf::from(format!("/opt/{SECRET}/bin/node"))),
            args: vec![
                "node".into(),
                "node_modules/.bin/vite".into(),
                format!("--token={SECRET}"),
            ],
            cwd: Some(shop.to_path_buf()),
            cpu_usage: 12.34,
            memory_bytes: 300 * 1024 * 1024,
            started_at: Some(1_700_000_000_000),
            access: AccessLevel::Full,
        }],
        sockets: Ok(SocketScan {
            sockets: vec![RawSocket {
                address: "127.0.0.1".parse().unwrap(),
                port: 5173,
                pids: vec![PID],
            }],
            skipped: 0,
        }),
        duration_ms: 1,
    }
}

impl App {
    fn new(access: AgentAccess) -> Self {
        // Not the usual folder for temporary files: on macOS its path is too long for a socket.
        let tmp = tempfile::Builder::new()
            .prefix("ld")
            .tempdir_in("/tmp")
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let shop = project(&root, "shop", "shop");
        let mut db = Database::open_in_memory().unwrap();
        for path in [
            shop.clone(),
            project(&root, "shop/libs/cart", "cart"),
            project(&root, "a/twin", "twin"),
            project(&root, "b/twin", "twin"),
        ] {
            db.upsert_project(&path.to_string_lossy(), 1).unwrap();
        }
        let engine = Engine::with_prober(None, Box::new(NoProbe));
        let runtime = Arc::new(Runtime::new(db, engine).unwrap());
        runtime.apply_scan(scan(&shop));

        // Stands in for the scanner: answers every request for a scan.
        let (trigger, requests) = mpsc::channel();
        runtime.set_scan_trigger(trigger);
        let scanned = Arc::downgrade(&runtime);
        std::thread::spawn(move || {
            while requests.recv().is_ok() {
                let Some(runtime) = scanned.upgrade() else {
                    return;
                };
                runtime.run_due_restarts(Instant::now());
                runtime.apply_scan(scan(&shop));
            }
        });

        let data_dir = data_dir(&root);
        let app = Self {
            server: AgentServer::new(runtime.clone(), &data_dir),
            runtime,
            root,
            data_dir,
            _tmp: tmp,
        };
        app.allow(access);
        app
    }

    fn allow(&self, access: AgentAccess) {
        let mut settings = self.runtime.settings();
        settings.agent_access = access;
        self.runtime.update_settings(settings).unwrap();
        self.server.sync();
    }

    fn socket(&self) -> PathBuf {
        self.data_dir.join("mcp/mcp.sock")
    }

    async fn connect(&self) -> Client {
        let stream = tokio::net::UnixStream::connect(self.socket())
            .await
            .unwrap();
        soon(().serve(stream)).await.unwrap()
    }

    fn bridge(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_localdeck"));
        command
            .arg("mcp")
            .env("HOME", &self.root)
            .env("XDG_DATA_HOME", self.root.join(".local/share"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }
}

async fn soon<T>(work: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(20), work)
        .await
        .expect("took too long")
}

async fn call(client: &Client, tool: &str, arguments: Value) -> CallToolResult {
    let arguments = arguments.as_object().unwrap().clone();
    let request = CallToolRequestParams::new(tool.to_string()).with_arguments(arguments);
    soon(client.call_tool(request)).await.unwrap()
}

/// The structured answer of a call that has to succeed.
async fn answer(client: &Client, tool: &str, arguments: Value) -> Value {
    let result = call(client, tool, arguments).await;
    assert_ne!(result.is_error, Some(true), "{tool}: {result:?}");
    let structured = result.structured_content.unwrap();
    let text: Value = serde_json::from_str(&result.content[0].as_text().unwrap().text).unwrap();
    assert_eq!(text, structured, "clients without structured output");
    structured
}

/// The sentence of a call that has to fail.
async fn refusal(client: &Client, tool: &str, arguments: Value) -> String {
    let result = call(client, tool, arguments).await;
    assert_eq!(result.is_error, Some(true), "{tool}: {result:?}");
    result.content[0].as_text().unwrap().text.clone()
}

async fn tool_names(client: &Client) -> Vec<String> {
    let tools = soon(client.list_all_tools()).await.unwrap();
    tools.into_iter().map(|tool| tool.name.into()).collect()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[tokio::test]
async fn control_tools_are_neither_listed_nor_callable_when_agents_may_only_read() {
    let app = App::new(AgentAccess::Read);
    let client = app.connect().await;
    assert_eq!(tool_names(&client).await, READ_TOOLS);
    for tool in CONTROL_TOOLS {
        let text = refusal(&client, tool, json!({ "project": "shop" })).await;
        assert!(text.contains("may only read"), "{tool}: {text}");
    }

    let app = App::new(AgentAccess::Control);
    let client = app.connect().await;
    let mut all = [READ_TOOLS.as_slice(), &CONTROL_TOOLS].concat();
    all.sort_unstable();
    assert_eq!(tool_names(&client).await, all);
    // `twin` has no start command: the call gets as far as the service.
    let twin = app.root.join("a/twin");
    let text = refusal(&client, "start_project", json!({ "project": twin })).await;
    assert!(!text.contains("may only read"), "{text}");
}

#[tokio::test]
async fn hints_tell_which_tools_change_something() {
    let app = App::new(AgentAccess::Control);
    let client = app.connect().await;
    for tool in soon(client.list_all_tools()).await.unwrap() {
        let hints = tool.annotations.unwrap();
        let name = tool.name.as_ref();
        // Logs on a remote only read, but need the per-server switch, which needs control.
        let reads = READ_TOOLS.contains(&name) || name == "read_remote_logs";
        assert_eq!(hints.read_only_hint, Some(reads), "{name}");
        let destroys = [
            "control_remote_service",
            "restart_project",
            "restart_remote_project",
            "share_remote_port",
            "stop_project",
            "stop_remote_forward",
            "stop_remote_project",
            "stop_remote_tunnel",
        ];
        assert_eq!(
            hints.destructive_hint == Some(true),
            destroys.contains(&name),
            "{name}"
        );
        // Everything that reaches a remote says so; list_remotes itself only reads the list here.
        let remote = name == "get_remote" || (name.contains("remote") && name != "list_remotes");
        assert_eq!(hints.open_world_hint == Some(true), remote, "{name}");
    }
}

#[tokio::test]
async fn a_lower_level_holds_for_connections_that_are_open() {
    let app = App::new(AgentAccess::Control);
    let client = app.connect().await;
    let other = app.connect().await;

    app.allow(AgentAccess::Read);
    let text = refusal(&client, "stop_project", json!({ "project": "shop" })).await;
    assert!(text.contains("may only read"), "{text}");
    answer(&client, "list_projects", json!({})).await;

    app.allow(AgentAccess::Off);
    soon(client.waiting()).await.unwrap();
    soon(other.waiting()).await.unwrap();
    assert!(!app.socket().exists());
    assert_eq!(app.server.status(), (false, None));

    app.allow(AgentAccess::Read);
    answer(&app.connect().await, "list_projects", json!({})).await;
}

#[tokio::test]
async fn two_agents_can_ask_at_once() {
    let app = App::new(AgentAccess::Read);
    let (one, two) = tokio::join!(app.connect(), app.connect());
    let (projects, ports) = tokio::join!(
        answer(&one, "list_projects", json!({})),
        answer(&two, "list_ports", json!({ "port": 5173 })),
    );
    assert_eq!(projects["projects"].as_array().unwrap().len(), 4);
    assert_eq!(ports["ports"][0]["project"], "Shop");
    one.cancel().await.unwrap();
    answer(&two, "list_projects", json!({})).await;
}

/// Run explicitly with LOCALDECK_TEST_HOST set to a trusted Linux SSH alias.
#[tokio::test]
#[ignore = "reads a real SSH server"]
async fn read_a_saved_server_over_mcp() {
    let target = std::env::var("LOCALDECK_TEST_HOST").unwrap();
    let app = App::new(AgentAccess::Read);
    let remote = app.runtime.add_remote(&target).unwrap();
    let client = app.connect().await;
    let listed = answer(&client, "list_remotes", json!({})).await;
    let id = &listed["remotes"][0]["id"];
    assert_eq!(id, &remote.id.to_string());
    let snapshot = answer(&client, "get_remote", json!({ "remote": id })).await;
    assert_eq!(snapshot["host"], remote.name);
    for key in ["projects", "ports", "addresses"] {
        println!("{key}: {}", snapshot[key].as_array().unwrap().len());
    }
    app.runtime.remove_remote(remote.id).unwrap();
    refusal(&client, "get_remote", json!({ "remote": id })).await;
}

#[test]
fn connections_are_bounded() {
    let app = App::new(AgentAccess::Read);
    let connect = || UnixStream::connect(app.socket()).unwrap();
    let _open: Vec<UnixStream> = (0..32).map(|_| connect()).collect();
    let mut refused = connect();
    refused
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    assert_eq!(refused.read(&mut [0; 1]).unwrap(), 0, "closed at once");
}

#[tokio::test]
async fn a_live_socket_is_left_alone_and_taken_over_once_it_is_closed() {
    let app = App::new(AgentAccess::Read);
    let client = app.connect().await;

    let second = AgentServer::new(app.runtime.clone(), &app.data_dir);
    second.sync();
    let (listening, error) = second.status();
    assert!(!listening && error.unwrap().contains("Another running LocalDeck"));
    drop(second);
    answer(&client, "list_projects", json!({})).await;
    answer(&app.connect().await, "list_projects", json!({})).await;

    let second = AgentServer::new(app.runtime.clone(), &app.data_dir);
    app.server.close();
    second.sync();
    assert_eq!(second.status(), (true, None));
    answer(&app.connect().await, "list_projects", json!({})).await;
}

#[tokio::test]
async fn a_dead_socket_is_replaced_and_only_this_user_gets_in() {
    let app = App::new(AgentAccess::Off);
    let folder = app.data_dir.join("mcp");
    fs::create_dir_all(&folder).unwrap();
    fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
    drop(UnixListener::bind(app.socket()).unwrap());

    app.allow(AgentAccess::Read);
    assert_eq!(app.server.status(), (true, None));
    answer(&app.connect().await, "list_projects", json!({})).await;
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&app.socket()), 0o600);
}

#[test]
fn a_path_too_long_for_a_socket_is_explained() {
    let app = App::new(AgentAccess::Read);
    let long = app.root.join("x".repeat(120));
    let server = AgentServer::new(app.runtime.clone(), &long);
    server.sync();
    let (listening, error) = server.status();
    assert!(!listening && error.unwrap().contains("too long"));
    assert!(!long.exists());
}

#[tokio::test]
async fn a_project_is_found_by_id_name_or_folder() {
    let app = App::new(AgentAccess::Read);
    let client = app.connect().await;
    let get = |project: Value| answer(&client, "get_project", json!({ "project": project }));

    let shop = get(json!("sHOP")).await;
    assert_eq!(shop["folder"], json!(app.root.join("shop")));
    assert_eq!(shop["status"], "running");
    assert_eq!(shop["ports"], json!([5173]));
    assert_eq!(shop["url"], "http://localhost:5173");
    assert_eq!(shop["cpuPercent"], 12.3);
    assert_eq!(shop["memoryMb"], 300);

    assert_eq!(get(shop["id"].clone()).await, shop);
    for folder in ["shop", "shop/src/not/there/yet"] {
        assert_eq!(get(json!(app.root.join(folder))).await["id"], shop["id"]);
    }
    let inner = get(json!(app.root.join("shop/libs/cart/src"))).await;
    assert_eq!(inner["name"], "Cart", "the innermost project wins");

    let text = refusal(&client, "get_project", json!({ "project": "twin" })).await;
    for folder in ["a/twin", "b/twin"] {
        let folder = app.root.join(folder);
        assert!(text.contains(folder.to_str().unwrap()), "{text}");
    }
    assert!(!text.contains("Shop"), "{text}");
    for unknown in ["nope".into(), app.root.join("shopping")] {
        let text = refusal(&client, "get_project", json!({ "project": unknown })).await;
        assert!(text.contains("Shop (id "), "{text}");
    }
}

#[tokio::test]
async fn ignored_projects_are_not_listed_and_the_status_filters() {
    let app = App::new(AgentAccess::Read);
    let client = app.connect().await;
    let names = |list: Value| -> Vec<String> {
        let projects = list["projects"].as_array().unwrap().iter();
        projects
            .map(|project| project["name"].as_str().unwrap().to_string())
            .collect()
    };
    let running = answer(&client, "list_projects", json!({ "status": "running" })).await;
    assert_eq!(names(running), ["Shop"]);

    let projects = &app.runtime.snapshot().projects;
    let cart = projects.iter().find(|p| p.name == "Cart").unwrap().id;
    app.runtime.set_ignored(cart, true).unwrap();
    app.runtime.apply_scan(scan(&app.root.join("shop")));
    let all = answer(&client, "list_projects", json!({})).await;
    assert_eq!(names(all), ["Shop", "Twin", "Twin"]);
    let text = refusal(&client, "get_project", json!({ "project": "nope" })).await;
    assert!(!text.contains("Cart"), "{text}");
}

#[tokio::test]
async fn nothing_an_agent_gets_holds_a_command_line() {
    let app = App::new(AgentAccess::Control);
    let id = app.runtime.snapshot().projects[0].id;
    let command = Some("pkg:dev".to_string());
    app.runtime.set_primary_command(id, command).unwrap();
    app.runtime.apply_scan(scan(&app.root.join("shop")));
    let seen = serde_json::to_string(&*app.runtime.snapshot()).unwrap();
    assert!(seen.contains(SECRET), "LocalDeck itself knows it");

    let client = app.connect().await;
    let shop = json!({ "project": "shop" });
    let twin = json!({ "project": app.root.join("a/twin") });
    let mut answers = format!("{:?}", soon(client.list_all_tools()).await.unwrap());
    for (tool, arguments) in [
        ("list_projects", json!({})),
        ("get_project", shop.clone()),
        ("list_ports", json!({})),
        ("suggest_free_port", json!({})),
        ("read_logs", shop.clone()),
        ("list_remotes", json!({})),
        ("get_remote", json!({ "remote": "nope" })),
        // It runs, so nothing is started. The other two get a project without processes.
        ("start_project", shop),
        ("restart_project", twin.clone()),
        ("stop_project", twin),
    ] {
        answers += &format!("{:?}", call(&client, tool, arguments).await);
    }
    assert!(answers.contains("npm run dev"), "the label of the script");
    assert!(!answers.contains(SECRET), "{answers}");
}

struct Bridge {
    child: Child,
    stdout: mpsc::Receiver<String>,
}

impl Bridge {
    fn send(&mut self, message: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    fn receive(&mut self) -> Value {
        let line = self
            .stdout
            .recv_timeout(Duration::from_secs(20))
            .expect("MCP reply");
        serde_json::from_str(&line).unwrap()
    }

    fn connect(app: &App) -> Self {
        let mut child = app.bridge().spawn().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (send, stdout) = mpsc::channel();
        std::thread::spawn(move || {
            for line in output.lines() {
                if send.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        let mut bridge = Self { child, stdout };
        bridge.send(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" },
            },
        }));
        let hello = bridge.receive();
        assert_eq!(hello["result"]["serverInfo"]["name"], "localdeck");
        bridge.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        bridge
    }

    /// Waits for the program to end: its exit status, and what was left on stdout.
    fn end(mut self) -> (bool, String) {
        let mut rest = String::new();
        loop {
            match self.stdout.recv_timeout(Duration::from_secs(20)) {
                Ok(line) => rest.push_str(&format!("{line}\n")),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("bridge did not close stdout"),
            }
        }
        (self.child.wait().unwrap().success(), rest)
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_program_carries_a_whole_conversation() {
    let app = App::new(AgentAccess::Read);
    let mut bridge = Bridge::connect(&app);
    bridge.send(json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": "get_project", "arguments": { "project": "shop" } },
    }));
    let answer = bridge.receive();
    assert_eq!(answer["id"], 2);
    assert_eq!(answer["result"]["structuredContent"]["name"], "Shop");

    drop(bridge.child.stdin.take());
    assert_eq!(bridge.end(), (true, String::new()), "the agent has left");

    let bridge = Bridge::connect(&app);
    app.allow(AgentAccess::Off);
    assert_eq!(bridge.end(), (true, String::new()), "access is off");
}

#[test]
fn the_program_says_why_it_cannot_connect() {
    let app = App::new(AgentAccess::Off);
    let output = app.bridge().output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.contains("isn't running"), "{message}");
    assert!(message.contains("agent access is off"), "{message}");
    assert_eq!(message.lines().count(), 1);
}

#[test]
fn a_backup_cannot_grant_access() {
    let app = App::new(AgentAccess::Off);
    let file = json!({
        "version": 1,
        "settings": { "agentAccess": "control", "notificationsEnabled": false },
    });
    let report = app.runtime.import_overrides_json(&file.to_string());
    assert!(report.unwrap().settings_applied);
    let settings = app.runtime.settings();
    assert!(!settings.notifications_enabled);
    assert_eq!(settings.agent_access, AgentAccess::Off);
}

mod commands {
    use super::*;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
    use tauri::webview::InvokeRequest;

    fn invoke(
        webview: &tauri::WebviewWindow<tauri::test::MockRuntime>,
        command: &str,
        body: Value,
    ) -> Value {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        let response = get_ipc_response(webview, request).unwrap();
        response.deserialize().unwrap()
    }

    #[test]
    fn saving_a_level_opens_the_socket_and_a_failure_is_reported_without_losing_the_choice() {
        let app = App::new(AgentAccess::Off);
        let server = Arc::new(AgentServer::new(app.runtime.clone(), &app.data_dir));
        let tauri_app = register_commands(mock_builder())
            .manage(app.runtime.clone())
            .manage(server)
            .build(mock_context(noop_assets()))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&tauri_app, "main", Default::default())
            .build()
            .unwrap();
        let save = |access: &str| {
            let mut settings = invoke(&webview, "get_settings", json!({}));
            settings["agentAccess"] = json!(access);
            let saved = invoke(&webview, "update_settings", json!({ "settings": settings }));
            assert_eq!(saved["agentAccess"], access);
            invoke(&webview, "get_agent_setup", json!({}))
        };

        let setup = save("read");
        assert_eq!(setup["listening"], true);
        assert_eq!(setup["args"], json!(["mcp"]));
        assert!(Path::new(setup["program"].as_str().unwrap()).is_absolute());
        UnixStream::connect(app.socket()).unwrap();

        let setup = save("off");
        assert_eq!(
            (&setup["listening"], &setup["error"]),
            (&json!(false), &json!(null))
        );
        assert!(!app.socket().exists());

        // A file where the folder should be.
        fs::remove_dir_all(app.data_dir.join("mcp")).unwrap();
        fs::write(app.data_dir.join("mcp"), "").unwrap();
        let setup = save("control");
        assert_eq!(setup["listening"], false);
        assert!(setup["error"].as_str().unwrap().contains("Could not open"));
    }
}
