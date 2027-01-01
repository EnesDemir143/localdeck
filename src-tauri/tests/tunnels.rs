//! Tunnels from the IPC commands down to real child processes, with scripts standing in for
//! `cloudflared` and `tailscale`.

use base64::prelude::{Engine as _, BASE64_STANDARD};
use localdeck_lib::engine::http_probe::{HttpProber, ProbeKey, ProbeResult};
use localdeck_lib::engine::providers::SysinfoProcessProvider;
use localdeck_lib::engine::raw::{ProcessProvider, RawProcess, RawSocket, SocketScan};
use localdeck_lib::engine::Engine;
use localdeck_lib::models::AccessLevel;
use localdeck_lib::persistence::Database;
use localdeck_lib::register_commands;
use localdeck_lib::services::runtime::{Runtime, ScanResult};
use localdeck_lib::services::tunnels::types::ToolPaths;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::WebviewWindow;
use tempfile::TempDir;

const DEADLINE: Duration = Duration::from_secs(20);
const WEB: u16 = 3000;
const OTHER_WEB: u16 = 3001;
const DATABASE: u16 = 7777;
const TUNNEL: &str = "3f2b8c1e-0000-4000-8000-00000000a001";

/// Runs until it is asked to end, like both tools.
const WAIT: &str = "trap 'exit 0' TERM; while :; do sleep 1; done";
const IGNORE_TERM: &str = "trap '' TERM\n";
const GO_ON: &str = "while :; do sleep 1; done";

const QUICK: &str = r#"cat >&2 <<'END'
2027-01-01T10:00:00Z INF Requesting new quick Tunnel on trycloudflare.com...
2027-01-01T10:00:01Z INF +--------------------------------------------------------+
2027-01-01T10:00:01Z INF |  Your quick Tunnel has been created! Visit it at       |
2027-01-01T10:00:01Z INF |  https://quick-brown-fox.trycloudflare.com             |
2027-01-01T10:00:01Z INF +--------------------------------------------------------+
2027-01-01T10:00:01Z ERR Cannot determine default origin certificate path.
2027-01-01T10:00:02Z INF Registered tunnel connection connIndex=0 connection=aa protocol=quic
END
"#;

const SERVE: &str = r#"port=${3#--https=}
echo "Available within your tailnet:"
echo
echo "https://mac.tail1234.ts.net:$port/"
echo "|-- proxy $4"
echo
echo "Press Ctrl+C to exit."
"#;

struct Web;

impl HttpProber for Web {
    fn probe(&mut self, key: &ProbeKey, _: SocketAddr, _: Instant) -> ProbeResult {
        match key.port {
            WEB | OTHER_WEB => ProbeResult::Http,
            _ => ProbeResult::NotHttp,
        }
    }
    fn retain(&mut self, _: &HashSet<ProbeKey>) {}
}

struct Harness {
    webview: WebviewWindow<tauri::test::MockRuntime>,
    runtime: Arc<Runtime>,
    /// Gets a message whenever the runtime asks for a scan.
    wake: Receiver<()>,
    /// What the scans see.
    processes: RefCell<Vec<RawProcess>>,
    sockets: RefCell<Vec<RawSocket>>,
    tmp: TempDir,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.runtime.end_tunnels();
        if !std::thread::panicking() {
            self.expect_no_children();
        }
    }
}

fn process(pid: u32, started_at: Option<i64>, args: &[&str]) -> RawProcess {
    RawProcess {
        pid,
        parent_pid: Some(1),
        name: args[0].into(),
        executable: Some(PathBuf::from(format!("/opt/bin/{}", args[0]))),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        cwd: Some(PathBuf::from("/")),
        cpu_usage: 0.0,
        memory_bytes: 1,
        started_at,
        access: AccessLevel::Full,
    }
}

fn socket(port: u16, pid: u32) -> RawSocket {
    RawSocket {
        address: "127.0.0.1".parse().unwrap(),
        port,
        pids: vec![pid],
    }
}

fn harness() -> Harness {
    let tmp = TempDir::new().unwrap();
    // Links, because a script that was just written may still be "busy" when it is run.
    let stand_ins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins");
    for tool in ["cloudflared", "tailscale"] {
        symlink(stand_ins.join(tool), tmp.path().join(tool)).unwrap();
    }
    fs::create_dir(tmp.path().join("config")).unwrap();
    for (file, content) in [
        ("account.json", "[]"),
        ("serve.json", "{}"),
        ("cloudflared.sh", WAIT),
        ("tailscale.sh", WAIT),
    ] {
        fs::write(tmp.path().join(file), content).unwrap();
    }

    // Only the ports of a project are checked for a web server.
    let project = tmp.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("package.json"), r#"{"name":"web"}"#).unwrap();
    let mut server = process(60_001, Some(1), &["node", "server.js"]);
    server.cwd = Some(fs::canonicalize(project).unwrap());

    let engine = Engine::with_prober(None, Box::new(Web));
    let runtime = Arc::new(Runtime::new(Database::open_in_memory().unwrap(), engine).unwrap());
    runtime.set_tool_paths(ToolPaths {
        cloudflared: Some(tmp.path().join("cloudflared")),
        tailscale: Some(tmp.path().join("tailscale")),
        cloudflared_dir: Some(tmp.path().join("config")),
    });
    let (trigger, wake) = channel();
    runtime.set_scan_trigger(trigger);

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
        wake,
        processes: RefCell::new(vec![server, process(60_002, Some(1), &["db"])]),
        sockets: RefCell::new(vec![
            socket(WEB, 60_001),
            socket(OTHER_WEB, 60_001),
            socket(DATABASE, 60_002),
        ]),
        tmp,
    };
    h.scan();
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

    fn scan(&self) {
        self.runtime.apply_scan(ScanResult {
            processes: self.processes.borrow().clone(),
            sockets: Ok(SocketScan {
                sockets: self.sockets.borrow().clone(),
                skipped: 0,
            }),
            duration_ms: 1,
        });
    }

    /// What `cloudflared` or `tailscale` does when it is started for a tunnel.
    fn script(&self, tool: &str, script: &str) {
        fs::write(self.tmp.path().join(format!("{tool}.sh")), script).unwrap();
    }

    fn started_with(&self, tool: &str) -> Vec<String> {
        let args = fs::read_to_string(self.tmp.path().join(format!("{tool}.args")));
        let args = args.unwrap_or_default();
        args.lines().map(str::to_string).collect()
    }

    fn tunnels(&self) -> Vec<Value> {
        let snapshot = self.call("get_snapshot", json!({})).unwrap();
        snapshot["tunnels"]["tunnels"].as_array().unwrap().clone()
    }

    /// Scans like the scanner does: only when asked to. So this also fails for a change that
    /// nobody would get to see.
    fn wait_for(&self, what: &str, is_there: impl Fn(&[Value]) -> bool) -> Vec<Value> {
        let deadline = Instant::now() + DEADLINE;
        loop {
            self.scan();
            let tunnels = self.tunnels();
            if is_there(&tunnels) {
                return tunnels;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if self.wake.recv_timeout(left).is_err() {
                panic!("{what}: {tunnels:#?}");
            }
        }
    }

    fn wait_for_status(&self, id: &str, status: &str) -> Value {
        let is_there = |t: &Value| t["id"] == id && t["status"] == status;
        let tunnels = self.wait_for(&format!("{id} {status}"), |all| all.iter().any(is_there));
        tunnels.into_iter().find(is_there).unwrap()
    }

    fn wait_until_gone(&self, id: &str) {
        self.wait_for(&format!("{id} gone"), |all| {
            all.iter().all(|t| t["id"] != id)
        });
    }

    fn share_with(&self, port: u16, provider: &str, emails: &[&str]) -> Result<String, Value> {
        let snapshot = self.call("get_snapshot", json!({})).unwrap();
        let ports = snapshot["ports"].as_array().unwrap();
        let port = ports.iter().find(|p| p["port"] == port).unwrap();
        let request = json!({ "portId": port["id"], "provider": provider,
            "allowedEmails": emails, "localHostHeader": false });
        self.call("share_port", json!({ "request": request }))
            .map(|id| id.as_str().unwrap().to_string())
    }

    fn share(&self, provider: &str) -> String {
        self.share_with(WEB, provider, &[]).unwrap()
    }

    fn stop(&self, id: &str) -> Result<Value, Value> {
        self.call("stop_tunnel", json!({ "tunnelId": id }))
    }

    /// Nothing of any child, or of what it started, is left.
    fn expect_no_children(&self) {
        let pids = fs::read_to_string(self.tmp.path().join("pids")).unwrap_or_default();
        for pid in pids.lines() {
            let group: libc::pid_t = pid.parse().unwrap();
            assert!(group > 1);
            let deadline = Instant::now() + DEADLINE;
            // SAFETY: signal 0 only asks whether the group exists.
            while unsafe { libc::killpg(group, 0) } == 0 {
                assert!(Instant::now() < deadline, "{group} is still running");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

#[test]
fn a_quick_tunnel_from_sharing_to_stopping() {
    let h = harness();
    h.script("cloudflared", &format!("{QUICK}{WAIT}"));
    let id = h.share("cloudflareQuick");
    assert!(id.starts_with("share:"), "{id}");

    let tunnel = h.wait_for_status(&id, "active");
    assert_eq!(
        tunnel["routes"],
        json!([{ "url": "https://quick-brown-fox.trycloudflare.com",
            "service": "http://localhost:3000", "localPort": WEB }])
    );
    assert_eq!(tunnel["localPort"], WEB);
    assert_eq!(tunnel["reach"], "public");
    assert_eq!(tunnel["managed"], true);
    assert_eq!(tunnel["error"], Value::Null, "ERR lines are no failure");

    let log = h.call("get_tunnel_log", json!({ "tunnelId": id })).unwrap();
    assert_eq!(log[0]["number"], 1);
    assert_eq!(
        log[0]["text"],
        "Requesting new quick Tunnel on trycloudflare.com..."
    );
    assert_eq!(log[5]["level"], "error");

    let qr = json!({ "tunnelId": id, "route": 0 });
    let qr = h.call("get_tunnel_qr", qr).unwrap();
    let svg = qr.as_str().unwrap();
    let svg = svg.strip_prefix("data:image/svg+xml;base64,").unwrap();
    let svg = String::from_utf8(BASE64_STANDARD.decode(svg).unwrap()).unwrap();
    assert!(svg.contains("<svg") && svg.contains("#000") && svg.contains("#fff"));
    let no_route = json!({ "tunnelId": id, "route": 1 });
    let err = h.call("get_tunnel_qr", no_route).unwrap_err();
    assert_eq!(err["code"], "INVALID_INPUT");

    let again = h.share_with(WEB, "cloudflareQuick", &[]).unwrap_err();
    assert_eq!(again["code"], "INVALID_INPUT", "already shared this way");

    h.stop(&id).unwrap();
    h.wait_until_gone(&id);
    h.expect_no_children();
    assert_eq!(h.stop(&id).unwrap_err()["code"], "TUNNEL_NOT_FOUND");
    assert!(
        h.share_with(WEB, "cloudflareQuick", &[]).is_ok(),
        "free again"
    );
}

#[test]
fn invited_emails_reach_the_tool_and_the_list() {
    let h = harness();
    let id = h
        .share_with(WEB, "cloudflareQuick", &[" Ann@Example.com ", ""])
        .unwrap();
    let tunnel = h.wait_for_status(&id, "connecting");
    assert_eq!(tunnel["reach"], "invited");
    assert_eq!(tunnel["allowedEmails"], json!(["ann@example.com"]));
    // A limit that can't be kept must not turn into a public page.
    let err = h.share_with(WEB, "tailscaleFunnel", &["ann@example.com"]);
    assert_eq!(err.unwrap_err()["code"], "INVALID_INPUT");
    let err = h.share_with(OTHER_WEB, "cloudflareQuick", &["nonsense"]);
    assert_eq!(err.unwrap_err()["code"], "INVALID_INPUT");
}

#[test]
fn a_tunnel_that_ends_by_itself_says_why_until_it_is_removed() {
    let h = harness();
    h.script(
        "cloudflared",
        "echo '2027-01-01T10:00:00Z INF Requesting new quick Tunnel' >&2
         echo '2027-01-01T10:00:01Z ERR failed to request quick Tunnel: 429' >&2
         exit 1",
    );
    let id = h.share("cloudflareQuick");
    let tunnel = h.wait_for_status(&id, "failed");
    assert_eq!(tunnel["error"], "failed to request quick Tunnel: 429");
    assert_eq!(tunnel["canStop"], true, "to take it off the list");
    let log = h.call("get_tunnel_log", json!({ "tunnelId": id }));
    assert_eq!(log.unwrap().as_array().unwrap().len(), 2, "still readable");

    let retry = h.share("cloudflareQuick");
    h.wait_for_status(&retry, "failed");
    assert_eq!(h.tunnels().len(), 1, "the new attempt replaces the old one");
    h.stop(&retry).unwrap();
    h.wait_until_gone(&retry);
}

#[test]
fn a_tunnel_can_be_stopped_while_it_connects() {
    let h = harness();
    let id = h.share("cloudflareQuick");
    h.stop(&id).unwrap();
    h.wait_until_gone(&id);
}

#[test]
fn a_child_that_ignores_the_request_is_killed() {
    let h = harness();
    h.script("cloudflared", &format!("{IGNORE_TERM}{QUICK}{GO_ON}"));
    let id = h.share("cloudflareQuick");
    h.wait_for_status(&id, "active");
    h.stop(&id).unwrap();
    assert_eq!(h.wait_for_status(&id, "stopping")["canStop"], false);
    h.stop(&id).expect("asking twice is fine");
    h.wait_until_gone(&id);
    h.expect_no_children();
}

#[test]
fn quitting_ends_every_child_soon_and_starts_no_more() {
    let h = harness();
    h.script("cloudflared", &format!("{IGNORE_TERM}{QUICK}{GO_ON}"));
    h.script("tailscale", &format!("{SERVE}{WAIT}"));
    let stubborn = h.share("cloudflareQuick");
    let polite = h.share("tailscaleServe");
    h.wait_for_status(&stubborn, "active");
    h.wait_for_status(&polite, "active");
    let asked = Instant::now();
    h.runtime.end_tunnels();
    assert!(asked.elapsed() < Duration::from_secs(4));
    h.expect_no_children();
    assert!(h.share_with(OTHER_WEB, "cloudflareQuick", &[]).is_err());
}

#[test]
fn what_cannot_be_shared_is_refused() {
    let h = harness();
    let database = h.share_with(DATABASE, "cloudflareQuick", &[]).unwrap_err();
    assert_eq!(database["code"], "INVALID_INPUT");
    let named = h.share_with(WEB, "cloudflareNamed", &[]).unwrap_err();
    assert_eq!(named["code"], "INVALID_INPUT");
    let request = json!({ "portId": "9-none", "provider": "cloudflareQuick",
        "allowedEmails": [], "localHostHeader": false });
    let vanished = h.call("share_port", json!({ "request": request }));
    assert_eq!(vanished.unwrap_err()["code"], "PORT_NOT_FOUND");

    h.runtime.set_tool_paths(ToolPaths::default());
    for provider in ["cloudflareQuick", "tailscaleServe"] {
        let missing = h.share_with(WEB, provider, &[]).unwrap_err();
        assert_eq!(missing["code"], "TOOL_UNAVAILABLE", "{provider}");
    }
    assert!(h.tunnels().is_empty());
}

#[test]
fn unknown_tunnels_are_reported_as_gone() {
    let h = harness();
    for id in ["share:9", "named:x", "process:1", "tailscale:a:443/"] {
        for (command, args) in [
            ("stop_tunnel", json!({ "tunnelId": id })),
            ("get_tunnel_log", json!({ "tunnelId": id })),
            ("get_tunnel_qr", json!({ "tunnelId": id, "route": 0 })),
            ("open_tunnel_url", json!({ "tunnelId": id, "route": 0 })),
            ("open_tunnel_setup", json!({ "tunnelId": id })),
            (
                "run_named_tunnel",
                json!({ "tunnelId": id, "evenIfElsewhere": true }),
            ),
        ] {
            let err = h.call(command, args).unwrap_err();
            assert_eq!(err["code"], "TUNNEL_NOT_FOUND", "{command} {id}");
        }
    }
}

#[test]
fn tailscale_shares_get_a_port_each_and_leave_no_trace() {
    let h = harness();
    h.script("tailscale", &format!("{SERVE}{WAIT}"));
    let first = h.share("tailscaleServe");
    let second = h.share_with(OTHER_WEB, "tailscaleServe", &[]).unwrap();
    assert_eq!(h.wait_for_status(&first, "active")["reach"], "tailnet");
    h.wait_for_status(&second, "active");
    assert_eq!(
        h.started_with("tailscale"),
        [
            "serve --yes --https=443 http://localhost:3000",
            "serve --yes --https=8443 http://localhost:3001"
        ]
    );

    // Tailscale lists the own share too, while it runs.
    let config = json!({ "Foreground": { "session": {
        "TCP": { "443": { "HTTPS": true } },
        "Web": { "mac.tail1234.ts.net:443":
            { "Handlers": { "/": { "Proxy": "http://localhost:3000" } } } } } } });
    fs::write(h.tmp.path().join("serve.json"), config.to_string()).unwrap();
    h.call("refresh_tunnels", json!({ "account": false }))
        .unwrap();
    h.scan();
    assert_eq!(h.tunnels().len(), 2, "no row of its own");
    h.stop(&first).unwrap();
    h.wait_until_gone(&first);
    assert_eq!(h.tunnels().len(), 1, "nor after the share has ended");
}

#[test]
fn a_tailnet_that_has_to_allow_it_first_stays_visible() {
    let h = harness();
    h.script(
        "tailscale",
        "printf '\\nFunnel is not enabled on your tailnet.\\nTo enable, visit:\\n\\n'
         printf '         https://login.tailscale.com/f/funnel?node=nABC\\n\\n'",
    );
    let id = h.share("tailscaleFunnel");
    let tunnel = h.wait_for_status(&id, "failed");
    assert_eq!(tunnel["needsSetup"], true);
    assert!(tunnel["error"].is_string());
}

#[test]
fn a_serve_entry_of_someone_else_is_listed_and_switched_off() {
    let h = harness();
    let config = json!({ "TCP": { "8443": { "HTTPS": true } },
        "Web": { "mac.tail1234.ts.net:8443":
            { "Handlers": { "/": { "Proxy": "http://127.0.0.1:3000" } } } } });
    fs::write(h.tmp.path().join("serve.json"), config.to_string()).unwrap();
    h.call("refresh_tunnels", json!({ "account": false }))
        .unwrap();
    let id = "tailscale:mac.tail1234.ts.net:8443/";
    let entry = h.wait_for_status(id, "active");
    assert_eq!(entry["managed"], false);
    h.stop(id).unwrap();
    h.wait_until_gone(id);
    let args = h.started_with("tailscale");
    assert_eq!(args, ["serve --yes --https=8443 --set-path=/ off"]);
}

#[test]
fn a_named_tunnel_runs_here_only_after_asking_if_it_runs_elsewhere() {
    let h = harness();
    let config = h.tmp.path().join("config");
    fs::write(config.join("cert.pem"), "").unwrap();
    fs::write(config.join(format!("{TUNNEL}.json")), "{}").unwrap();
    let connections = json!([{ "id": "c1", "is_pending_reconnect": false }]);
    let account = json!([{ "id": TUNNEL, "name": "plane",
        "deleted_at": "0001-01-01T00:00:00Z", "connections": connections }]);
    fs::write(h.tmp.path().join("account.json"), account.to_string()).unwrap();
    h.call("refresh_tunnels", json!({ "account": true }))
        .unwrap();
    let id = format!("named:{TUNNEL}");
    // What the account said survives a look at this machine alone.
    h.call("refresh_tunnels", json!({ "account": false }))
        .unwrap();
    let tunnel = h.wait_for_status(&id, "stopped");
    assert_eq!(tunnel["name"], "plane");
    assert_eq!(tunnel["runsElsewhere"], true);

    let run = |sure: bool| {
        let args = json!({ "tunnelId": id, "evenIfElsewhere": sure });
        h.call("run_named_tunnel", args)
    };
    assert_eq!(run(false).unwrap_err()["code"], "INVALID_INPUT");
    let connected = "echo '2027-01-01T10:00:02Z INF Registered tunnel connection connIndex=0' >&2";
    h.script("cloudflared", &format!("{connected}\n{WAIT}"));
    run(true).unwrap();
    let tunnel = h.wait_for_status(&id, "active");
    assert_eq!(tunnel["managed"], true);
    assert_eq!(h.tunnels().len(), 1, "still one row");
    assert_eq!(run(true).unwrap_err()["code"], "INVALID_INPUT", "runs here");
    h.stop(&id).unwrap();
    assert_eq!(h.wait_for_status(&id, "stopped")["hasLog"], false);
    h.expect_no_children();
}

/// Ends the process when the test is over, whatever happened.
struct Foreign(Child);

impl Drop for Foreign {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Foreign {
    fn start() -> (Self, u32, Option<i64>) {
        let foreign = Self(Command::new("sleep").arg("60").spawn().unwrap());
        let pid = foreign.0.id();
        let processes = SysinfoProcessProvider::new().snapshot().unwrap();
        let started_at = processes.iter().find(|p| p.pid == pid).unwrap().started_at;
        (foreign, pid, started_at)
    }
}

/// Answers every request like cloudflared's metrics server.
fn metrics_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 1024];
            let read = stream.read(&mut request).unwrap_or(0);
            let body = if request[..read].starts_with(b"GET /quicktunnel") {
                r#"{"hostname":"lazy-dog.trycloudflare.com"}"#
            } else {
                r#"{"status":200,"readyConnections":1}"#
            };
            let _ = write!(stream, "HTTP/1.0 200 OK\r\n\r\n{body}");
        }
    });
    port
}

#[test]
fn a_quick_tunnel_of_someone_else_tells_its_address_and_can_be_stopped() {
    let h = harness();
    let (mut foreign, pid, started_at) = Foreign::start();
    let args = ["cloudflared", "tunnel", "--url", "localhost:3000"];
    h.processes
        .borrow_mut()
        .push(process(pid, started_at, &args));
    h.sockets.borrow_mut().push(socket(metrics_server(), pid));
    let id = format!("process:{pid}");
    let tunnels = h.wait_for("the address", |all| {
        all.iter()
            .any(|t| !t["routes"].as_array().unwrap().is_empty())
    });
    assert_eq!(tunnels[0]["id"], id);
    assert_eq!(tunnels[0]["managed"], false);
    assert_eq!(tunnels[0]["status"], "active");
    assert_eq!(
        tunnels[0]["routes"][0]["url"],
        "https://lazy-dog.trycloudflare.com"
    );
    h.stop(&id).unwrap();
    use std::os::unix::process::ExitStatusExt;
    let status = foreign.0.wait().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGTERM));
}

#[test]
fn a_process_id_that_means_something_else_by_now_is_left_alone() {
    let h = harness();
    let (mut other, pid, started_at) = Foreign::start();
    let earlier = started_at.map(|at| at - 60_000);
    let args = ["cloudflared", "tunnel", "run", "--token", "secret"];
    h.processes.borrow_mut().push(process(pid, earlier, &args));
    let id = format!("process:{pid}");
    h.wait_for_status(&id, "active");
    h.stop(&id).unwrap();
    assert!(other.0.try_wait().unwrap().is_none(), "not signalled");
}
