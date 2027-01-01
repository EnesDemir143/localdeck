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
use localdeck_lib::services::tunnels::outside::{Outside, Visit};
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
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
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

/// The address as it was asked for, as `route dns <tunnel> <host name>` reports it.
const ROUTED: &str = r#"echo "2027-01-01T10:00:00Z INF Added CNAME $4 which will route to this tunnel tunnelID=$3" >&2"#;
const CONNECTED: &str =
    "echo '2027-01-01T10:00:02Z INF Registered tunnel connection connIndex=0' >&2\n";
const HOST: &str = "app.example.com";
/// The id that the stand-in gives a new tunnel.
const NEW_TUNNEL: &str = "3f2b8c1e-0000-4000-8000-00000000d001";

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
    tmp: Rc<TempDir>,
    /// What a visitor without a sign-in gets at every address, and who was visited.
    visit: Arc<Mutex<Visit>>,
    visited: Arc<Mutex<Vec<String>>>,
    /// What the browser was asked to open.
    opened: Arc<Mutex<Vec<String>>>,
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
        ("login.sh", WAIT),
        ("up.sh", WAIT),
        ("route.sh", ROUTED),
        (
            "status.json",
            r#"{"Version":"1.106.7-t6e0a772fa","BackendState":"Running"}"#,
        ),
    ] {
        fs::write(tmp.path().join(file), content).unwrap();
    }

    // Only the ports of a project are checked for a web server.
    let project = tmp.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("package.json"), r#"{"name":"web"}"#).unwrap();
    start(Rc::new(tmp))
}

/// LocalDeck as it starts on what is already in `tmp`.
fn start(tmp: Rc<TempDir>) -> Harness {
    let project = tmp.path().join("project");
    let mut server = process(60_001, Some(1), &["node", "server.js"]);
    server.cwd = Some(fs::canonicalize(project).unwrap());

    let engine = Engine::with_prober(None, Box::new(Web));
    let database = Database::open(&tmp.path().join("localdeck.db")).unwrap();
    let runtime = Arc::new(Runtime::new(database, engine).unwrap());
    let visit = Arc::new(Mutex::new(Visit::UnknownName));
    let visited: Arc<Mutex<Vec<String>>> = Arc::default();
    let opened: Arc<Mutex<Vec<String>>> = Arc::default();
    runtime.set_outside(Outside {
        open_url: Box::new({
            let opened = opened.clone();
            move |url| {
                opened.lock().unwrap().push(url.to_string());
                Ok(())
            }
        }),
        visit: Box::new({
            let (visit, visited) = (visit.clone(), visited.clone());
            move |host_name| {
                visited.lock().unwrap().push(host_name.to_string());
                visit.lock().unwrap().clone()
            }
        }),
        dns_delay: Duration::ZERO,
        check_every: Duration::from_millis(50),
        sign_in_within: DEADLINE,
    });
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
        visit,
        visited,
        opened,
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
        let all = self.wait_for_all(what, |all| is_there(all["tunnels"].as_array().unwrap()));
        all["tunnels"].as_array().unwrap().clone()
    }

    fn wait_for_all(&self, what: &str, is_there: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + DEADLINE;
        loop {
            self.scan();
            let all = self.call("get_snapshot", json!({})).unwrap()["tunnels"].clone();
            if is_there(&all) {
                return all;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if self.wake.recv_timeout(left).is_err() {
                panic!("{what}: {all:#?}");
            }
        }
    }

    fn wait_for_sign_in(&self, tool: &str, state: &str) -> Value {
        let what = format!("sign-in of {tool} {state}");
        self.wait_for_all(&what, |all| all[tool]["signIn"] == state)[tool].clone()
    }

    fn refresh(&self, account: bool) {
        self.call("refresh_tunnels", json!({ "account": account }))
            .unwrap();
    }

    fn write(&self, file: &str, content: &str) {
        fs::write(self.tmp.path().join(file), content).unwrap();
    }

    fn answer(&self, visit: Visit) {
        *self.visit.lock().unwrap() = visit;
    }

    fn prepare(&self) -> Result<Value, Value> {
        self.write("config/cert.pem", "s3cret");
        self.call("prepare_domain", json!({ "hostName": HOST }))
    }

    fn share_on_domain(&self, protected: bool) -> Result<Value, Value> {
        let snapshot = self.call("get_snapshot", json!({})).unwrap();
        let ports = snapshot["ports"].as_array().unwrap();
        let port = ports.iter().find(|p| p["port"] == WEB).unwrap();
        let request = json!({ "portId": port["id"], "hostName": HOST,
            "protected": protected, "localHostHeader": true });
        self.call("share_on_domain", json!({ "request": request }))
    }

    fn run_again(&self) -> Result<Value, Value> {
        let id = format!("named:{NEW_TUNNEL}");
        let args = json!({ "tunnelId": id, "evenIfElsewhere": false });
        self.call("run_named_tunnel", args)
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

/// As Cloudflare Access answers someone who isn't signed in.
fn sign_in_page() -> Visit {
    Visit::Answered {
        status: 302,
        location: Some(format!(
            "https://team.cloudflareaccess.com/cdn-cgi/access/login/{HOST}?kid={}&redirect_url=%2F",
            "a".repeat(64)
        )),
        challenged: false,
    }
}

fn site_itself() -> Visit {
    Visit::Answered {
        status: 200,
        location: None,
        challenged: false,
    }
}

#[test]
fn an_own_address_from_setting_up_to_stopping() {
    let h = harness();
    let check = h.prepare().unwrap();
    assert_eq!(check["hostName"], HOST);
    assert_eq!(check["protected"], false);
    assert!(check["message"].as_str().unwrap().contains("a minute"));
    let id = format!("named:{NEW_TUNNEL}");
    assert_eq!(
        h.started_with("account"),
        [
            "create --output json localdeck-app-example-com".to_string(),
            format!("route dns {NEW_TUNNEL} {HOST}"),
        ]
    );
    assert!(h.started_with("cloudflared").is_empty(), "nothing runs yet");
    let listed = h.wait_for_status(&id, "stopped");
    assert_eq!(listed["name"], HOST);
    assert_eq!(listed["canStart"], false, "no port yet");

    // Setting it up again uses the same tunnel.
    h.answer(sign_in_page());
    assert_eq!(h.prepare().unwrap()["protected"], true);
    assert_eq!(h.started_with("account").len(), 3);

    h.script("cloudflared", &format!("{CONNECTED}{WAIT}"));
    assert_eq!(h.share_on_domain(true).unwrap(), id.as_str());
    let shared = h.wait_for_status(&id, "active");
    assert_eq!(shared["reach"], "access");
    assert_eq!(shared["managed"], true);
    let routes = json!([{ "url": "https://app.example.com",
        "service": "http://localhost:3000", "localPort": WEB }]);
    assert_eq!(shared["routes"], routes);
    let args = h.started_with("cloudflared");
    let config = args[0]
        .strip_prefix("tunnel --config ")
        .unwrap()
        .strip_suffix(&format!(
            " --no-autoupdate --metrics 127.0.0.1:0 run {NEW_TUNNEL}"
        ))
        .unwrap();
    let rules: Value = serde_json::from_slice(&fs::read(config).unwrap()).unwrap();
    let site = &rules["ingress"][0];
    assert_eq!(site["hostname"], HOST);
    assert_eq!(site["service"], "http://localhost:3000");
    assert_eq!(site["originRequest"]["httpHostHeader"], "localhost:3000");
    assert_eq!(
        site["originRequest"]["access"],
        json!({"required":true,"teamName":"team","audTag":["a".repeat(64)]})
    );
    assert_eq!(rules["ingress"][1]["service"], "http_status:404");
    let again = h.share_on_domain(false).unwrap_err();
    assert_eq!(again["code"], "INVALID_INPUT", "one at a time");
    assert_eq!(h.tunnels().len(), 1);

    h.stop(&id).unwrap();
    let stopped = h.wait_for_status(&id, "stopped");
    h.expect_no_children();
    assert_eq!(stopped["routes"], routes, "the address stays");
    assert!(!Path::new(config).exists());
    assert_eq!(stopped["canStart"], true);
    assert_eq!(stopped["reach"], "public", "nobody checks it now");
}

#[test]
fn an_address_in_another_domain_than_the_account_shares_nothing() {
    let h = harness();
    h.write(
        "route.sh",
        r#"echo "2027-01-01T10:00:00Z INF Added CNAME $4.other.dev which will route to this tunnel tunnelID=$3" >&2"#,
    );
    let err = h.prepare().unwrap_err();
    assert_eq!(err["code"], "INVALID_INPUT");
    let message = err["message"].as_str().unwrap();
    assert!(message.contains("`app.example.com.other.dev`"), "{message}");
    assert!(message.contains("Delete that record"), "{message}");
    assert_eq!(
        h.started_with("account").last().unwrap(),
        &format!("delete {NEW_TUNNEL}")
    );
    assert!(h.share_on_domain(false).is_err(), "nothing was stored");
    assert!(h.visited.lock().unwrap().is_empty());
}

#[test]
fn a_record_of_someone_else_is_left_alone() {
    let h = harness();
    h.write(
        "route.sh",
        r#"echo "Failed to add route: code: 1003, reason: Failed to create record $4 with err An A, AAAA, or CNAME record with that host already exists." >&2; exit 1"#,
    );
    let err = h.prepare().unwrap_err();
    let message = err["message"].as_str().unwrap();
    assert!(message.contains("already has a DNS record"), "{message}");
    let asked = h.started_with("account");
    assert_eq!(asked.last().unwrap(), &format!("delete {NEW_TUNNEL}"));
    assert!(asked.iter().all(|args| !args.contains("overwrite")));

    // A tunnel that was there before stays there.
    h.write("route.sh", ROUTED);
    h.prepare().unwrap();
    h.write(
        "route.sh",
        "echo 'Failed to add route: code: 1003, reason: already exists' >&2; exit 1",
    );
    h.prepare().unwrap_err();
    assert!(h
        .started_with("account")
        .last()
        .unwrap()
        .starts_with("route"));
}

#[test]
fn a_tunnel_without_credentials_here_is_neither_used_nor_deleted() {
    let h = harness();
    let account = json!([{ "id": TUNNEL, "name": "localdeck-app-example-com",
        "deleted_at": "0001-01-01T00:00:00Z", "connections": [] }]);
    h.write("account.json", &account.to_string());
    let err = h.prepare().unwrap_err();
    assert!(err["message"].as_str().unwrap().contains("no credentials"));
    assert!(h.started_with("account").is_empty());
}

#[test]
fn what_should_be_protected_is_not_shared_without_protection() {
    let h = harness();
    h.prepare().unwrap();
    for visit in [
        Visit::UnknownName,
        Visit::NoAnswer,
        site_itself(),
        Visit::Answered {
            status: 530,
            location: None,
            challenged: false,
        },
    ] {
        h.answer(visit.clone());
        let err = h.share_on_domain(true).unwrap_err();
        assert_eq!(err["code"], "INVALID_INPUT", "{visit:?}");
        let err = h.run_again().unwrap_err();
        assert_eq!(err["code"], "INVALID_INPUT", "from the list: {visit:?}");
    }
    assert!(h.started_with("cloudflared").is_empty());

    h.share_on_domain(false).unwrap();
    let id = format!("named:{NEW_TUNNEL}");
    assert_eq!(h.wait_for_status(&id, "connecting")["reach"], "public");
}

#[test]
fn only_addresses_made_by_localdeck_are_visited() {
    let h = harness();
    for host_name in ["example.com", "127.0.0.1", "app.example.com/admin"] {
        let err = h.call("check_domain", json!({ "hostName": host_name }));
        assert_eq!(err.unwrap_err()["code"], "INVALID_INPUT", "{host_name}");
    }
    assert!(h.visited.lock().unwrap().is_empty());
}

#[test]
fn a_share_that_loses_its_protection_is_ended_and_says_why() {
    let h = harness();
    h.script("cloudflared", &format!("{CONNECTED}{WAIT}"));
    h.prepare().unwrap();
    h.answer(sign_in_page());
    let id = h.share_on_domain(true).unwrap();
    let id = id.as_str().unwrap();
    h.wait_for_status(id, "active");

    let visits = || h.visited.lock().unwrap().len();
    h.answer(Visit::NoAnswer);
    let before = visits();
    let deadline = Instant::now() + DEADLINE;
    while visits() < before + 3 {
        assert!(Instant::now() < deadline, "it is not checked again");
        std::thread::sleep(Duration::from_millis(10));
    }
    h.scan();
    assert_eq!(h.tunnels()[0]["status"], "active", "no answer says nothing");

    h.answer(site_itself());
    let ended = h.wait_for_status(id, "failed");
    let why = ended["error"].as_str().unwrap();
    assert!(why.contains("no longer protects app.example.com"), "{why}");
    assert_eq!(ended["reach"], "public");
    h.expect_no_children();
    let now = visits();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(visits(), now, "the checks end with the share");

    h.answer(sign_in_page());
    h.run_again().unwrap();
    assert_eq!(h.wait_for_status(id, "active")["error"], Value::Null);
}

#[test]
fn stopping_wins_over_a_lost_protection() {
    let h = harness();
    h.script("cloudflared", &format!("{IGNORE_TERM}{CONNECTED}{GO_ON}"));
    h.prepare().unwrap();
    h.answer(sign_in_page());
    let id = h.share_on_domain(true).unwrap();
    let id = id.as_str().unwrap();
    h.wait_for_status(id, "active");
    h.stop(id).unwrap();
    h.answer(site_itself());
    h.wait_for_status(id, "stopping");
    assert_eq!(h.wait_for_status(id, "stopped")["error"], Value::Null);
}

#[test]
fn an_own_address_runs_again_after_a_restart() {
    let h = harness();
    h.script("cloudflared", &format!("{CONNECTED}{WAIT}"));
    h.prepare().unwrap();
    h.answer(sign_in_page());
    h.share_on_domain(true).unwrap();
    let id = format!("named:{NEW_TUNNEL}");
    h.wait_for_status(&id, "active");
    let config = |args: &str| {
        let path = args
            .strip_prefix("tunnel --config ")
            .unwrap()
            .split_once(" --no-autoupdate")
            .unwrap()
            .0;
        fs::read(path).unwrap()
    };
    let original = config(&h.started_with("cloudflared")[0]);
    let tmp = h.tmp.clone();
    drop(h);

    let h = start(tmp);
    h.refresh(false);
    let stopped = h.wait_for_status(&id, "stopped");
    assert_eq!(stopped["name"], HOST);
    assert_eq!(stopped["localPort"], WEB);

    h.answer(site_itself());
    assert!(h.run_again().is_err(), "it is still to be protected");
    h.answer(sign_in_page());
    let sockets = h.sockets.take();
    h.scan();
    let err = h.run_again().unwrap_err();
    assert!(err["message"].as_str().unwrap().contains("port 3000"));
    *h.sockets.borrow_mut() = sockets;
    h.scan();
    h.run_again().unwrap();
    assert_eq!(h.wait_for_status(&id, "active")["reach"], "access");
    let started = h.started_with("cloudflared");
    assert_eq!(started.len(), 2);
    assert_eq!(original, config(&started[1]), "as it was shared before");
}

#[test]
fn signing_in_to_cloudflare_waits_for_the_user() {
    let h = harness();
    h.refresh(false);
    assert_eq!(
        h.wait_for_sign_in("cloudflared", "possible")["state"],
        "ready"
    );
    let early = h.call("prepare_domain", json!({ "hostName": HOST }));
    assert_eq!(early.unwrap_err()["code"], "TOOL_UNAVAILABLE");

    let tool = json!({ "tool": "cloudflared" });
    h.write(
        "login.sh",
        r#"while [ ! -e "$here/agreed" ]; do sleep 0.05; done; echo s3cret >"$here/config/cert.pem""#,
    );
    h.call("sign_in_tool", tool.clone()).unwrap();
    h.wait_for_sign_in("cloudflared", "waiting");
    h.refresh(false);
    h.wait_for_sign_in("cloudflared", "waiting");
    h.call("sign_in_tool", tool.clone())
        .expect("asking twice is fine");
    h.write("agreed", "");
    let done = h.wait_for_sign_in("cloudflared", "notNeeded");
    assert_eq!(done["signInError"], Value::Null);
    assert!(h.opened.lock().unwrap().is_empty(), "it does that itself");

    let started = || fs::read_to_string(h.tmp.path().join("pids")).unwrap();
    let before = started();
    h.call("sign_in_tool", tool).unwrap();
    assert_eq!(started(), before, "signed in already");
}

#[test]
fn a_sign_in_can_be_cancelled_and_says_when_it_failed() {
    let h = harness();
    h.refresh(false);
    let tool = json!({ "tool": "cloudflared" });
    h.call("sign_in_tool", tool.clone()).unwrap();
    h.wait_for_sign_in("cloudflared", "waiting");
    h.call("cancel_sign_in", tool.clone()).unwrap();
    let cancelled = h.wait_for_sign_in("cloudflared", "possible");
    assert_eq!(cancelled["signInError"], Value::Null);
    h.expect_no_children();
    h.call("cancel_sign_in", tool.clone())
        .expect("nothing waits");

    h.write("login.sh", "echo 'callback=s3cret' >&2; exit 1");
    h.call("sign_in_tool", tool.clone()).unwrap();
    let failed = h.wait_for_all("the error", |all| {
        all["cloudflared"]["signInError"].is_string()
    });
    let error = failed["cloudflared"]["signInError"].as_str().unwrap();
    assert!(!error.contains("s3cret"), "{error}");

    h.write("login.sh", WAIT);
    h.call("sign_in_tool", tool.clone()).unwrap();
    h.runtime.end_tunnels();
    h.expect_no_children();
    assert!(h.call("sign_in_tool", tool).is_err(), "quitting");
}

#[test]
fn signing_in_to_tailscale_opens_its_page() {
    let h = harness();
    h.write(
        "status.json",
        r#"{"Version":"1.106.7","BackendState":"NeedsLogin"}"#,
    );
    h.write(
        "up.sh",
        r#"printf '\nTo authenticate, visit:\n\n\thttps://login.tailscale.com/a/0123\n\n' >&2
        while [ ! -e "$here/agreed" ]; do sleep 0.05; done
        echo '{"Version":"1.106.7","BackendState":"Running"}' >"$here/status.json"
        echo Success. >&2"#,
    );
    h.refresh(false);
    let signed_out = h.wait_for_sign_in("tailscale", "possible");
    assert_eq!(signed_out["fixCommand"], "tailscale login");
    h.call("sign_in_tool", json!({ "tool": "tailscale" }))
        .unwrap();
    h.wait_for_sign_in("tailscale", "waiting");
    let deadline = Instant::now() + DEADLINE;
    while h.opened.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "nothing was opened");
        std::thread::sleep(Duration::from_millis(10));
    }
    h.write("agreed", "");
    let done = h.wait_for_sign_in("tailscale", "notNeeded");
    assert_eq!(done["state"], "ready");
    let page = "https://login.tailscale.com/a/0123";
    assert_eq!(*h.opened.lock().unwrap(), [page]);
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
