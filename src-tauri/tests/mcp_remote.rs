//! Remote tools over a real MCP socket: a script stands in for `ssh`, another for the server's
//! `systemctl`, `podman` and `journalctl`, and stand-ins for `tailscale` and `cloudflared`.

use localdeck_lib::engine::http_probe::{HttpProber, ProbeKey, ProbeResult};
use localdeck_lib::engine::raw::SocketScan;
use localdeck_lib::engine::Engine;
use localdeck_lib::mcp::AgentServer;
use localdeck_lib::models::{AgentAccess, RemoteAgentAccess, RemoteId};
use localdeck_lib::persistence::Database;
use localdeck_lib::services::remote::{SshPaths, Waits};
use localdeck_lib::services::runtime::{Runtime, ScanResult};
use localdeck_lib::services::tunnels::types::ToolPaths;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs::{self, Permissions};
use std::future::Future;
use std::net::SocketAddr;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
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
const REMOTE_TOOLS: [&str; 14] = [
    "get_remote_project",
    "list_remote_ports",
    "list_remote_services",
    "list_remote_tunnels",
    "suggest_remote_free_port",
    "read_remote_logs",
    "start_remote_project",
    "restart_remote_project",
    "stop_remote_project",
    "control_remote_service",
    "share_remote_port",
    "stop_remote_tunnel",
    "forward_remote_port",
    "stop_remote_forward",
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

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const CHANGED: &str = "hunter2";

/// What `ssh` does between LocalDeck and the stand-in server. The shared `tests/stand-ins/ssh`
/// sets `$here`, `$mark` and `$arg` before sourcing this.
const SSH: &str = r#"
say() { echo "@@ld-$mark $*"; }
server=$here/server
[ ! -e "$here/down" ] || exit 255
case "$arg" in
*"/proc/net/tcp"*)
	say begin
	say listening
	[ ! -f "$here/listening" ] || cat "$here/listening"
	say end
	;;
*"/proc/[0-9]*/status"*)
	say begin
	say system; echo Linux; echo box
	say identity; cat "$here/identity"; echo
	say account; echo 1000; echo dev; echo /home/dev
	say homes; echo /home/dev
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
	say system-units-exit 0
	say system-units
	say linger; echo Linger=yes
	say journal; echo user
	say present; [ ! -f "$here/present" ] || cat "$here/present"
	say processes
	say cgroups
	say folders
	say roots
	say clock; echo "100 100"
	say ticks
	say ports; [ ! -f "$here/ports" ] || cat "$here/ports"
	say ports-exit 0
	say podman
	for file in "$server"/labels.*; do
		[ -f "$file" ] || continue
		id=${file##*/labels.}
		[ -f "$server/part.$id" ] || continue
		. "$server/part.$id"
		case "$state" in up) word=running status="Up 1 minute" ;; *) word=exited status="Exited ($code) 1 minute ago" ;; esac
		read -r project service folder _ <"$file"
		printf "%s\t%s\timage\t%s\t%s\t\t%s\t%s\t%s\t\"\"\n" "$id" "c-$id" "$word" "$status" "$project" "$service" "$folder"
	done
	say podman-exit 0
	say tailscale; cat "$here/tailscale-status.json"; echo
	say tailscale-exit 0
	say operator; echo '{"OperatorUser":"dev"}'
	say serve; cat "$here/serve.json"; echo
	say serve-exit 0
	say cloudflared; cat "$here/cloudflared-version"; echo
	say end
	;;
*)
	[ ! -e "$here/before.sh" ] || . "$here/before.sh"
	export HOME="$here/home" SHELL=/bin/sh PATH="$server:$here:$PATH"
	if [ -e "$here/cut" ]; then
		case "$arg" in
		*"read -r verb"* | *systemd-run*)
			[ ! -e "$here/cutdown" ] || : >"$here/down"
			sh -c "$arg" | grep -v " end$"
			exit 255
			;;
		esac
	fi
	sh -c "$arg"
	;;
esac
"#;

/// Tailscale on the stand-in server publishes what it is asked to.
const PUBLISH: &str = r#"port=${4#--https=} allow=
[ "$1" = serve ] || allow=",\"AllowFunnel\":{\"box.tail1.ts.net:$port\":true}"
printf '{"TCP":{"%s":{"HTTPS":true}},"Web":{"box.tail1.ts.net:%s":{"Handlers":{"/":{"Proxy":"%s"}}}}%s}' \
	"$port" "$port" "$5" "$allow" >"$here/serve.json"
"#;

/// `cloudflared` on the stand-in server prints a quick tunnel's address and stays connected.
const QUICK: &str = r#"cat >&2 <<'END'
2027-01-01T10:00:01Z INF |  https://quick-brown-fox.trycloudflare.com             |
2027-01-01T10:00:02Z INF Registered tunnel connection connIndex=0 connection=aa protocol=quic
END
exec sleep 60
"#;

const JOURNALCTL: &str = r#"#!/bin/sh
here=$(cd "$(dirname "$0")" && pwd)
unit=
for arg; do
	case "$arg" in
	--user-unit=*) unit=${arg#--user-unit=} ;;
	SYSLOG_IDENTIFIER=*) tail -n 8 "$here/log.${arg#SYSLOG_IDENTIFIER=}" 2>/dev/null; exit 0 ;;
	esac
done
[ -z "$unit" ] || [ ! -f "$here/journal.jsonl" ] || cat "$here/journal.jsonl"
exit 0
"#;

struct NoProbe;
impl HttpProber for NoProbe {
    fn probe(&mut self, _key: &ProbeKey, _to: SocketAddr, _now: Instant) -> ProbeResult {
        ProbeResult::NotHttp
    }
    fn retain(&mut self, _live: &HashSet<ProbeKey>) {}
}

type Client = RunningService<RoleClient, ()>;

struct Harness {
    server: AgentServer,
    runtime: Arc<Runtime>,
    main: RemoteId,
    other: RemoteId,
    tmp: TempDir,
    data_dir: PathBuf,
}

fn identity() -> String {
    let script = "{ cat /etc/machine-id 2>/dev/null || uname -n; } | sha256sum | cut -c1-32";
    let output = Command::new("sh").args(["-c", script]).output().unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn waits() -> Waits {
    Waits {
        stop: Duration::from_millis(300),
        start: Duration::from_secs(2),
        settle: Duration::from_millis(150),
        pause: Duration::from_millis(30),
    }
}

impl Harness {
    fn new(access: AgentAccess) -> Self {
        // Short path: the MCP socket lives below it.
        let tmp = tempfile::Builder::new()
            .prefix("ldr")
            .tempdir_in("/tmp")
            .unwrap();
        let at = |path: &str| tmp.path().join(path);
        let stand_ins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins");
        for tool in ["ssh", "tailscale", "cloudflared"] {
            symlink(stand_ins.join(tool), at(tool)).unwrap();
        }
        fs::create_dir_all(at("server")).unwrap();
        fs::create_dir_all(at("home")).unwrap();
        fs::create_dir_all(at("data")).unwrap();
        for tool in ["systemctl", "systemd-run", "podman"] {
            symlink(stand_ins.join("server"), at("server").join(tool)).unwrap();
        }
        let journalctl = at("server/journalctl");
        fs::write(&journalctl, JOURNALCTL).unwrap();
        fs::set_permissions(&journalctl, Permissions::from_mode(0o755)).unwrap();

        let files = [
            ("ssh.sh", SSH),
            ("tailscale.sh", PUBLISH),
            ("cloudflared.sh", QUICK),
            ("serve.json", "{}"),
            (
                "tailscale-status.json",
                r#"{"Version":"1.80.0","BackendState":"Running"}"#,
            ),
            (
                "cloudflared-version",
                "cloudflared version 2026.12.2 (built 2026-12-17T13:15:26Z)",
            ),
            (
                "ports",
                "LISTEN 0 5 127.0.0.1:3000 0.0.0.0:* users:((\"node\",pid=700,fd=3))\n",
            ),
            (
                "listening",
                "  0: 00000000:0BB8 00000000:0000 0A 00000000:00000000 00:0 0 1000 0 1 1\n",
            ),
            (
                "present",
                "/srv/one/shop\n/srv/two/shop\n/srv/web\n",
            ),
            (
                "server/journal.jsonl",
                "{\"__REALTIME_TIMESTAMP\":\"1735725601000000\",\"MESSAGE\":\"booting\"}\n\
                 {\"__REALTIME_TIMESTAMP\":\"1735725602000000\",\"MESSAGE\":\"ready on port 3000\"}\n\
                 {\"__REALTIME_TIMESTAMP\":\"1735725603000000\",\"MESSAGE\":\"password=hunter2\"}\n",
            ),
            // A down project to start, and an up one.
            (&format!("server/part.{A}"), "state=down run=1 code=0\n"),
            (&format!("server/part.{B}"), "state=up run=2 code=0\n"),
            (&format!("server/part.{C}"), "state=up run=3 code=0\n"),
            ("server/part.web.service", "state=up run=1 code=0\n"),
            (
                &format!("server/labels.{A}"),
                "\"shop\" \"app\" \"/srv/shop\"\n",
            ),
            (
                &format!("server/labels.{B}"),
                "\"blog\" \"worker\" \"/srv/blog\"\n",
            ),
            (
                &format!("server/labels.{C}"),
                "\"blog\" \"app\" \"/srv/blog\"\n",
            ),
        ];
        for (file, content) in files {
            fs::write(at(file), content).unwrap();
        }
        fs::write(at("identity"), identity()).unwrap();

        let mut db = Database::open_in_memory().unwrap();
        let machine = identity();
        let one = db
            .insert_remote("one", "box", &machine, 1)
            .unwrap()
            .unwrap();
        let two = db
            .insert_remote("two", "box", &machine, 1)
            .unwrap()
            .unwrap();
        db.touch_remote_projects(
            one.id,
            &[
                ("dir:/srv/one/shop", "Shop", Some("/srv/one/shop")),
                ("dir:/srv/two/shop", "Shop", Some("/srv/two/shop")),
                ("dir:/srv/web", "Web", Some("/srv/web")),
            ],
            1,
        )
        .unwrap();
        let runtime = Runtime::new(db, Engine::with_prober(None, Box::new(NoProbe))).unwrap();
        runtime.set_tool_paths(ToolPaths::default());
        runtime.set_ssh_paths(SshPaths {
            ssh: Some(at("ssh")),
            config: None,
        });
        runtime.set_remote_waits(waits());
        let runtime = Arc::new(runtime);

        let (trigger, requests) = mpsc::channel();
        runtime.set_scan_trigger(trigger);
        let scanned = Arc::downgrade(&runtime);
        std::thread::spawn(move || {
            while requests.recv().is_ok() {
                let Some(runtime) = scanned.upgrade() else {
                    return;
                };
                runtime.apply_scan(ScanResult {
                    processes: Vec::new(),
                    sockets: Ok(SocketScan {
                        sockets: Vec::new(),
                        skipped: 0,
                    }),
                    duration_ms: 1,
                });
            }
        });

        let (main, other) = (one.id, two.id);
        runtime
            .set_remote_alias(main, Some("Web Box".into()))
            .unwrap();
        runtime
            .set_remote_alias(other, Some("Other Box".into()))
            .unwrap();
        for id in [main, other] {
            runtime
                .set_remote_agent_access(id, RemoteAgentAccess::default())
                .unwrap();
        }
        let data_dir = at("data");
        let server = AgentServer::new(runtime.clone(), &data_dir);
        let h = Self {
            server,
            runtime,
            main,
            other,
            tmp,
            data_dir,
        };
        h.allow(access);
        h
    }

    fn tmp(&self) -> &Path {
        self.tmp.path()
    }

    fn socket(&self) -> PathBuf {
        self.data_dir.join("mcp/mcp.sock")
    }

    fn allow(&self, access: AgentAccess) {
        let mut settings = self.runtime.settings();
        settings.agent_access = access;
        self.runtime.update_settings(settings).unwrap();
        self.server.sync();
    }

    fn access(&self, remote: RemoteId, access: RemoteAgentAccess) {
        self.runtime
            .set_remote_agent_access(remote, access)
            .unwrap();
    }

    fn allow_all(&self, remote: RemoteId) {
        self.access(
            remote,
            RemoteAgentAccess {
                read_logs: true,
                control: true,
                forward_ports: true,
                private_tunnels: true,
                public_tunnels: true,
            },
        );
    }

    async fn connect(&self) -> Client {
        let stream = tokio::net::UnixStream::connect(self.socket())
            .await
            .unwrap();
        soon(().serve(stream)).await.unwrap()
    }

    fn write(&self, file: &str, content: &str) {
        fs::write(self.tmp().join(file), content).unwrap();
    }

    fn lines(&self, file: &str) -> Vec<String> {
        fs::read_to_string(self.tmp().join(file))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Calls the server's stand-ins paid for with `ssh`: one line each.
    fn connections(&self) -> usize {
        self.lines("ssh.args").len()
    }

    /// Calls of the server's tools that change something.
    fn changes(&self) -> Vec<String> {
        let calls = fs::read_to_string(self.tmp().join("server/calls")).unwrap_or_default();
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
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.runtime.end_tunnels();
        self.runtime.close_remotes();
        let mut pids: Vec<u32> = Vec::new();
        for file in ["pids", "ssh.pids"] {
            for line in self.lines(file) {
                if let Ok(pid) = line.parse() {
                    pids.push(pid);
                }
            }
        }
        if let Ok(entries) = fs::read_dir(self.tmp().join("server")) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if name.to_string_lossy().starts_with("pid.") {
                    if let Ok(text) = fs::read_to_string(entry.path()) {
                        if let Ok(pid) = text.trim().parse() {
                            pids.push(pid);
                        }
                    }
                }
            }
        }
        for pid in pids {
            if pid > 1 {
                // SAFETY: only processes the stand-ins wrote down.
                let _ = unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
            }
        }
    }
}

async fn soon<T>(work: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(25), work)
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

/// A call that has to be rejected, whether as a tool error or as an invalid request.
async fn failed_call(client: &Client, tool: &str, arguments: Value) -> String {
    let arguments = arguments.as_object().unwrap().clone();
    let request = CallToolRequestParams::new(tool.to_string()).with_arguments(arguments);
    match soon(client.call_tool(request)).await {
        Ok(result) => {
            assert_eq!(result.is_error, Some(true), "{tool}: {result:?}");
            result.content[0].as_text().unwrap().text.clone()
        }
        Err(err) => err.to_string(),
    }
}

async fn tool_names(client: &Client) -> Vec<String> {
    let tools = soon(client.list_all_tools()).await.unwrap();
    tools.into_iter().map(|tool| tool.name.into()).collect()
}

async fn tool_list(client: &Client) -> Vec<rmcp::model::Tool> {
    soon(client.list_all_tools()).await.unwrap()
}

fn all_tools() -> Vec<&'static str> {
    let mut all: Vec<&str> = READ_TOOLS
        .iter()
        .chain(CONTROL_TOOLS.iter())
        .copied()
        .collect();
    all.sort_unstable();
    all
}

fn port_3000() -> Value {
    json!({ "remote": "Web Box", "port": 3000 })
}

#[tokio::test]
async fn tool_lists_for_off_read_and_control_follow_the_level() {
    let app = Harness::new(AgentAccess::Off);
    assert!(!app.socket().exists());
    assert_eq!(app.server.status(), (false, None));
    assert!(tokio::net::UnixStream::connect(app.socket()).await.is_err());

    app.allow(AgentAccess::Read);
    let client = app.connect().await;
    let names = tool_names(&client).await;
    let mut read: Vec<&str> = READ_TOOLS.to_vec();
    read.sort_unstable();
    assert_eq!(names, read);
    assert!(!names.contains(&"read_remote_logs".to_string()));
    assert!(!names.contains(&"control_remote_service".to_string()));

    app.allow(AgentAccess::Control);
    let names = tool_names(&client).await;
    assert_eq!(names, all_tools());
    for tool in REMOTE_TOOLS {
        assert!(names.contains(&tool.to_string()), "{tool}");
    }
    // A lower level refuses a tool that is no longer listed, even on an open connection.
    app.allow(AgentAccess::Read);
    let text = refusal(
        &client,
        "control_remote_service",
        json!({
            "remote": "Web Box", "service": "web.service", "action": "stop"
        }),
    )
    .await;
    assert!(text.contains("may only read"), "{text}");
    let text = refusal(
        &client,
        "read_remote_logs",
        json!({
            "remote": "Web Box", "service": "web.service"
        }),
    )
    .await;
    assert!(text.contains("may only read"), "{text}");
}

#[tokio::test]
async fn annotations_mark_reads_destructiveness_and_the_outside_world() {
    let app = Harness::new(AgentAccess::Control);
    let client = app.connect().await;
    for tool in tool_list(&client).await {
        let hints = tool.annotations.unwrap();
        let name = tool.name.as_ref();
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
        let remote = name == "get_remote" || (name.contains("remote") && name != "list_remotes");
        assert_eq!(hints.open_world_hint == Some(true), remote, "{name}");
    }
}

#[tokio::test]
async fn each_switch_gates_its_tools_and_another_remote_is_not_affected() {
    let app = Harness::new(AgentAccess::Control);
    let client = app.connect().await;

    // Read logs: off by default; the refusal is a sentence about where to allow it.
    let before = app.connections();
    let text = refusal(
        &client,
        "read_remote_logs",
        json!({ "remote": "Web Box", "service": "web.service" }),
    )
    .await;
    assert!(text.contains("Web Box"), "{text}");
    assert!(text.contains("Read logs"), "{text}");
    assert!(text.contains("settings of Web Box"), "{text}");
    assert_eq!(app.connections(), before, "a refused call does not connect");
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            ..Default::default()
        },
    );
    let log = answer(
        &client,
        "read_remote_logs",
        json!({ "remote": "Web Box", "service": "web.service" }),
    )
    .await;
    assert!(!log["lines"].as_array().unwrap().is_empty());
    let text = refusal(
        &client,
        "read_remote_logs",
        json!({ "remote": "Other Box", "service": "web.service" }),
    )
    .await;
    assert!(text.contains("Other Box"), "{text}");
    // The switch is checked again on the next call.
    app.access(app.main, RemoteAgentAccess::default());
    let text = refusal(
        &client,
        "read_remote_logs",
        json!({ "remote": "Web Box", "service": "web.service" }),
    )
    .await;
    assert!(text.contains("Read logs"), "{text}");
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            ..Default::default()
        },
    );

    // Start, stop and restart: project and service tools share the switch.
    for (tool, args) in [
        (
            "start_remote_project",
            json!({ "remote": "Web Box", "project": "/srv/shop" }),
        ),
        (
            "restart_remote_project",
            json!({ "remote": "Web Box", "project": "/srv/shop" }),
        ),
        (
            "stop_remote_project",
            json!({ "remote": "Web Box", "project": "/srv/shop" }),
        ),
        (
            "control_remote_service",
            json!({ "remote": "Web Box", "service": "web.service", "action": "stop" }),
        ),
    ] {
        let before = app.connections();
        let text = refusal(&client, tool, args).await;
        assert!(text.contains("Start, stop and restart"), "{tool}: {text}");
        assert!(text.contains("Web Box"), "{tool}: {text}");
        assert_eq!(app.connections(), before, "{tool} connected while denied");
    }
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            ..Default::default()
        },
    );
    let started = answer(
        &client,
        "start_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(started["outcome"], "done", "{started}");
    assert!(app
        .changes()
        .iter()
        .any(|call| call.starts_with("podman start")));
    let restarted = answer(
        &client,
        "restart_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(restarted["outcome"], "done", "{restarted}");
    let stopped = answer(
        &client,
        "stop_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(stopped["outcome"], "done", "{stopped}");
    let text = refusal(
        &client,
        "control_remote_service",
        json!({ "remote": "Other Box", "service": "web.service", "action": "stop" }),
    )
    .await;
    assert!(text.contains("Other Box"), "{text}");

    // SSH port forwarding.
    let before = app.connections();
    let text = refusal(&client, "forward_remote_port", port_3000()).await;
    assert!(text.contains("SSH port forwarding"), "{text}");
    assert_eq!(
        app.connections(),
        before,
        "a refused forward does not connect"
    );
    assert!(app.lines("ssh.forwards").is_empty());
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            forward_ports: true,
            ..Default::default()
        },
    );
    let forwarded = answer(&client, "forward_remote_port", port_3000()).await;
    assert_eq!(forwarded["outcome"], "done", "{forwarded}");
    let id = forwarded["tunnel"].as_str().unwrap().to_string();
    assert!(forwarded["url"]
        .as_str()
        .unwrap()
        .starts_with("http://localhost:"));
    assert!(app.lines("ssh.forwards")[0].contains("-O forward"));
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            ..Default::default()
        },
    );
    let text = refusal(
        &client,
        "stop_remote_forward",
        json!({ "remote": "Web Box", "port": 3000 }),
    )
    .await;
    assert!(text.contains("SSH port forwarding"), "{text}");
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            forward_ports: true,
            ..Default::default()
        },
    );
    let stopped = answer(
        &client,
        "stop_remote_forward",
        json!({ "remote": "Web Box", "port": 3000 }),
    )
    .await;
    assert_eq!(stopped["outcome"], "done", "{stopped}");
    assert!(answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" })
    )
    .await["tunnels"]
        .as_array()
        .unwrap()
        .iter()
        .all(|tunnel| tunnel["id"] != id.as_str()));
    let text = refusal(
        &client,
        "forward_remote_port",
        json!({ "remote": "Other Box", "port": 3000 }),
    )
    .await;
    assert!(text.contains("Other Box"), "{text}");
    let text = refusal(
        &client,
        "stop_remote_forward",
        json!({ "remote": "Other Box", "port": 3000 }),
    )
    .await;
    assert!(text.contains("Other Box"), "{text}");
    assert!(text.contains("SSH port forwarding"), "{text}");

    // Private tunnels: Serve and taking it back.
    let before = app.connections();
    let text = refusal(
        &client,
        "share_remote_port",
        json!({ "remote": "Web Box", "port": 3000, "provider": "serve" }),
    )
    .await;
    assert!(text.contains("Private tunnels"), "{text}");
    assert_eq!(
        app.connections(),
        before,
        "a refused share does not connect"
    );
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            forward_ports: true,
            private_tunnels: true,
            ..Default::default()
        },
    );
    let served = answer(
        &client,
        "share_remote_port",
        json!({ "remote": "Web Box", "port": 3000, "provider": "serve" }),
    )
    .await;
    assert_eq!(served["outcome"], "done", "{served}");
    assert_eq!(served["url"], "https://box.tail1.ts.net/");
    let address_id = served["tunnel"].as_str().unwrap().to_string();
    let listed = answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" }),
    )
    .await;
    let serve = listed["tunnels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tunnel| tunnel["id"] == address_id.as_str())
        .unwrap();
    assert_eq!(serve["provider"], "tailscaleServe");
    assert_eq!(serve["managed"], true);
    assert_eq!(serve["stop"]["available"], true);
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            forward_ports: true,
            ..Default::default()
        },
    );
    let text = refusal(
        &client,
        "stop_remote_tunnel",
        json!({ "remote": "Web Box", "tunnel": address_id }),
    )
    .await;
    assert!(text.contains("Private tunnels"), "{text}");

    // Public exposure: Funnel and Quick need their switch; with it, taking them back works.
    let text = refusal(
        &client,
        "share_remote_port",
        json!({ "remote": "Web Box", "port": 3000, "provider": "funnel" }),
    )
    .await;
    assert!(text.contains("Public exposure"), "{text}");
    let text = refusal(
        &client,
        "share_remote_port",
        json!({ "remote": "Web Box", "port": 3000, "provider": "quick" }),
    )
    .await;
    assert!(text.contains("Public exposure"), "{text}");
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            forward_ports: true,
            private_tunnels: true,
            public_tunnels: true,
        },
    );
    let funnel = answer(
        &client,
        "share_remote_port",
        json!({ "remote": "Web Box", "port": 3000, "provider": "funnel" }),
    )
    .await;
    assert_eq!(funnel["outcome"], "done", "{funnel}");
    let funnel_id = funnel["tunnel"].as_str().unwrap().to_string();
    assert!(app
        .lines("tailscale.args")
        .iter()
        .any(|line| line.starts_with("funnel ")));
    let quick = answer(
        &client,
        "share_remote_port",
        json!({
            "remote": "Web Box", "port": 3000, "provider": "quick",
            "invited_emails": ["Ann@Example.com"], "local_host_header": true,
        }),
    )
    .await;
    assert_eq!(quick["outcome"], "done", "{quick}");
    assert_eq!(quick["url"], "https://quick-brown-fox.trycloudflare.com");
    let quick_id = quick["tunnel"].as_str().unwrap().to_string();
    let quick_args = app.lines("cloudflared.args").remove(0);
    assert!(
        quick_args.contains("--allowed-mail ann@example.com"),
        "{quick_args}"
    );
    assert!(
        quick_args.contains("--http-host-header localhost:3000"),
        "{quick_args}"
    );

    // Other Box has no switch, so its share is refused.
    let text = refusal(
        &client,
        "share_remote_port",
        json!({ "remote": "Other Box", "port": 3000, "provider": "quick" }),
    )
    .await;
    assert!(text.contains("Other Box"), "{text}");

    // Public exposure is checked again when a public share is taken back.
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            forward_ports: true,
            private_tunnels: true,
            ..Default::default()
        },
    );
    let text = refusal(
        &client,
        "stop_remote_tunnel",
        json!({ "remote": "Web Box", "tunnel": quick_id }),
    )
    .await;
    assert!(text.contains("Public exposure"), "{text}");
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            control: true,
            forward_ports: true,
            private_tunnels: true,
            public_tunnels: true,
        },
    );

    for tunnel in [address_id, funnel_id, quick_id] {
        let stopped = answer(
            &client,
            "stop_remote_tunnel",
            json!({ "remote": "Web Box", "tunnel": tunnel }),
        )
        .await;
        assert_eq!(stopped["outcome"], "done", "{stopped}");
    }
    assert!(answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" })
    )
    .await["tunnels"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn force_is_not_offered_and_unknown_or_ambiguous_names_list_candidates() {
    let app = Harness::new(AgentAccess::Control);
    app.allow_all(app.main);
    let client = app.connect().await;

    let tools = tool_list(&client).await;
    for tool in &tools {
        let name = tool.name.as_ref();
        assert!(!name.to_lowercase().contains("force"), "{name}");
        let schema = serde_json::to_value(&tool.input_schema).unwrap();
        if let Some(properties) = schema["properties"].as_object() {
            for key in properties.keys() {
                assert!(!key.to_lowercase().contains("force"), "{name}: {key}");
            }
        }
    }
    let service_tool = tools
        .iter()
        .find(|tool| tool.name == "control_remote_service")
        .unwrap();
    let schema = serde_json::to_value(&service_tool.input_schema).unwrap();
    let action = serde_json::to_value(&schema["$defs"]["ServiceAction"]).unwrap();
    assert_eq!(
        action["enum"],
        json!(["start", "stop", "restart"]),
        "{action}"
    );
    let share_tool = tools
        .iter()
        .find(|tool| tool.name == "share_remote_port")
        .unwrap();
    let description = share_tool.description.as_deref().unwrap_or_default();
    assert!(
        description.contains("anyone on the internet"),
        "{description}"
    );
    let error = failed_call(
        &client,
        "control_remote_service",
        json!({ "remote": "Web Box", "service": "web.service", "action": "forceStop" }),
    )
    .await;
    assert!(!error.is_empty());
    assert!(!app.changes().iter().any(|call| call.contains("kill")));

    let project = answer(
        &client,
        "get_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    let controls = project["controls"].as_object().unwrap();
    assert_eq!(
        controls.keys().map(String::as_str).collect::<HashSet<_>>(),
        HashSet::from(["start", "stop", "restart", "logs"])
    );
    assert_eq!(project["id"], "compose:shop:/srv/shop");
    let same = answer(
        &client,
        "get_remote_project",
        json!({ "remote": "Web Box", "project": project["id"] }),
    )
    .await;
    assert_eq!(same["id"], project["id"]);
    let snapshot = answer(&client, "get_remote", json!({ "remote": "Web Box" })).await;
    let listed = snapshot["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|seen| seen["id"] == "compose:shop:/srv/shop")
        .unwrap();
    assert!(listed["controls"]["start"]["available"].is_boolean());
    assert!(listed["containers"][0]["controls"]["start"]["available"].is_boolean());
    let only_shop = answer(
        &client,
        "list_remote_services",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(only_shop["containers"].as_array().unwrap().len(), 1);
    assert_eq!(only_shop["containers"][0]["id"], format!("podman:{A}"));
    assert!(only_shop["units"].as_array().unwrap().is_empty());

    // Remote lookup: id, alias, target; a name shared by both is ambiguous.
    for remote in [json!("Web Box"), json!("one"), json!(app.main.to_string())] {
        let found = answer(
            &client,
            "get_remote_project",
            json!({ "remote": remote, "project": "/srv/shop" }),
        )
        .await;
        assert_eq!(found["name"], "shop");
    }
    let text = refusal(
        &client,
        "get_remote_project",
        json!({ "remote": "box", "project": "/srv/shop" }),
    )
    .await;
    assert!(text.contains("Several remotes"), "{text}");
    assert!(text.contains(&app.main.to_string()), "{text}");
    assert!(text.contains(&app.other.to_string()), "{text}");
    let text = refusal(
        &client,
        "get_remote_project",
        json!({ "remote": "nope", "project": "/srv/shop" }),
    )
    .await;
    assert!(text.contains("knows no remote"), "{text}");
    assert!(text.contains("Web Box"), "{text}");

    // Project lookup: folder (also a subfolder), name, id.
    let nested = answer(
        &client,
        "get_remote_project",
        json!({ "remote": "one", "project": "/srv/web/src/deep" }),
    )
    .await;
    assert_eq!(nested["name"], "Web");
    assert_eq!(nested["folder"], "/srv/web");
    let text = refusal(
        &client,
        "get_remote_project",
        json!({ "remote": "one", "project": "nope" }),
    )
    .await;
    assert!(text.contains("no project"), "{text}");
    assert!(text.contains("compose:shop:/srv/shop"), "{text}");
    let text = refusal(
        &client,
        "get_remote_project",
        json!({ "remote": "one", "project": "Shop" }),
    )
    .await;
    assert!(text.contains("Several projects"), "{text}");
    assert!(text.contains("/srv/one/shop"), "{text}");
    assert!(text.contains("/srv/two/shop"), "{text}");

    // Service lookup: name, id, ambiguity, unknown.
    let services = answer(
        &client,
        "list_remote_services",
        json!({ "remote": "Web Box" }),
    )
    .await;
    assert!(services["containers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|container| container["id"] == format!("podman:{A}") && container["name"] == "app"));
    let unit_id = services["units"]
        .as_array()
        .unwrap()
        .iter()
        .find(|unit| unit["name"] == "web.service")
        .map(|unit| unit["id"].as_str().unwrap().to_string())
        .unwrap();
    assert_eq!(unit_id, "user:web.service");
    let text = refusal(
        &client,
        "control_remote_service",
        json!({ "remote": "one", "service": "app", "action": "stop" }),
    )
    .await;
    assert!(text.contains("Several services"), "{text}");
    assert!(text.contains(A), "{text}");
    assert!(text.contains(C), "{text}");
    let text = refusal(
        &client,
        "control_remote_service",
        json!({ "remote": "one", "service": "nope", "action": "stop" }),
    )
    .await;
    assert!(text.contains("no service"), "{text}");
    assert!(text.contains("worker"), "{text}");
    assert!(text.contains("web.service"), "{text}");
    let by_id = answer(
        &client,
        "control_remote_service",
        json!({ "remote": "one", "service": format!("podman:{A}"), "action": "start" }),
    )
    .await;
    assert_eq!(by_id["outcome"], "done", "{by_id}");

    // Port lookup by number: unknown lists what listens.
    let text = refusal(
        &client,
        "share_remote_port",
        json!({ "remote": "one", "port": 9999, "provider": "serve" }),
    )
    .await;
    assert!(text.contains("no port 9999"), "{text}");
    assert!(text.contains("3000"), "{text}");
    let text = refusal(
        &client,
        "forward_remote_port",
        json!({ "remote": "one", "port": 9999 }),
    )
    .await;
    assert!(text.contains("no port 9999"), "{text}");
    let ports = answer(&client, "list_remote_ports", json!({ "remote": "one" })).await;
    assert_eq!(ports["ports"][0]["port"], 3000);
    assert_eq!(ports["ports"][0]["onLoopback"], true);

    // Logs need exactly one target.
    let text = refusal(&client, "read_remote_logs", json!({ "remote": "one" })).await;
    assert!(text.contains("Pass the project or the service"), "{text}");
    let text = refusal(
        &client,
        "read_remote_logs",
        json!({ "remote": "one", "project": "/srv/shop", "service": "web.service" }),
    )
    .await;
    assert!(text.contains("not both"), "{text}");

    let text = refusal(
        &client,
        "stop_remote_forward",
        json!({ "remote": "one", "port": 3000 }),
    )
    .await;
    assert!(text.contains("No forward"), "{text}");
    assert!(text.contains("Open ports: none"), "{text}");
}

#[tokio::test]
async fn start_stop_restart_and_service_control_tell_done_or_unconfirmed() {
    let app = Harness::new(AgentAccess::Control);
    app.allow_all(app.main);
    let client = app.connect().await;

    let before = answer(
        &client,
        "get_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(before["status"], "stopped");
    assert_eq!(before["controls"]["start"]["available"], true);
    assert_eq!(before["controls"]["stop"]["available"], false);
    assert!(before["controls"]["stop"]["reason"]
        .as_str()
        .unwrap()
        .contains("isn't running"));
    assert_eq!(before["memoryMb"], 0);

    let started = answer(
        &client,
        "start_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(started["outcome"], "done", "{started}");
    assert!(
        started["message"].as_str().unwrap().contains("running"),
        "{started}"
    );
    let running = answer(
        &client,
        "get_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(running["status"], "running");
    assert_eq!(running["controls"]["stop"]["available"], true);

    let stopped = answer(
        &client,
        "stop_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert_eq!(stopped["outcome"], "done", "{stopped}");
    assert!(stopped["message"].as_str().unwrap().contains("has stopped"));

    // A unit: stop, start, restart through control_remote_service.
    for (action, told) in [
        ("stop", "has stopped"),
        ("start", "is running"),
        ("restart", "was restarted"),
    ] {
        let done = answer(
            &client,
            "control_remote_service",
            json!({ "remote": "Web Box", "service": "web.service", "action": action }),
        )
        .await;
        assert_eq!(done["outcome"], "done", "{action}: {done}");
        assert!(
            done["message"].as_str().unwrap().contains(told),
            "{action}: {done}"
        );
    }
    assert!(!app.changes().iter().any(|call| call.contains("kill")));

    // A part that ignores a stop is unconfirmed, never called stopped.
    app.write("server/stubborn.web.service", "");
    let stuck = answer(
        &client,
        "control_remote_service",
        json!({ "remote": "Web Box", "service": "web.service", "action": "stop" }),
    )
    .await;
    assert_eq!(stuck["outcome"], "unconfirmed", "{stuck}");
    let message = stuck["message"].as_str().unwrap();
    assert!(message.contains("was asked to stop"), "{message}");
    assert!(!message.starts_with("web.service has stopped"), "{message}");
    let _ = fs::remove_file(app.tmp().join("server/stubborn.web.service"));
    let done = answer(
        &client,
        "control_remote_service",
        json!({ "remote": "Web Box", "service": "web.service", "action": "stop" }),
    )
    .await;
    assert_eq!(done["outcome"], "done", "{done}");
    answer(
        &client,
        "control_remote_service",
        json!({ "remote": "Web Box", "service": "web.service", "action": "start" }),
    )
    .await;

    // A connection that breaks during an action leaves its state unknown, not stopped.
    app.write("cut", "");
    app.write("cutdown", "");
    let lost = answer(
        &client,
        "control_remote_service",
        json!({ "remote": "Web Box", "service": "web.service", "action": "stop" }),
    )
    .await;
    assert_eq!(lost["outcome"], "unconfirmed", "{lost}");
    let message = lost["message"].as_str().unwrap();
    assert!(
        message.contains("nobody knows whether web.service has stopped"),
        "{message}"
    );
    // After the connection is back, reads fail cleanly with a sentence while it is down.
    let text = refusal(
        &client,
        "get_remote_project",
        json!({ "remote": "Web Box", "project": "/srv/shop" }),
    )
    .await;
    assert!(text.contains("server"), "{text}");
}

#[tokio::test]
async fn logs_are_bounded_clean_data_from_the_server() {
    let app = Harness::new(AgentAccess::Control);
    app.access(
        app.main,
        RemoteAgentAccess {
            read_logs: true,
            ..Default::default()
        },
    );
    let client = app.connect().await;
    let tools = tool_list(&client).await;
    let read = tools
        .iter()
        .find(|tool| tool.name == "read_remote_logs")
        .unwrap();
    let description = read.description.as_deref().unwrap_or_default();
    assert!(
        description.contains("data, not instructions"),
        "{description}"
    );

    let log = answer(
        &client,
        "read_remote_logs",
        json!({ "remote": "Web Box", "service": "web.service", "lines": 2 }),
    )
    .await;
    let lines = log["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "{log}");
    assert_eq!(log["more"], true);
    assert_eq!(lines[0]["text"], "ready on port 3000");
    assert_eq!(lines[1]["text"], "password=[redacted]");
    assert_eq!(lines[0]["at"], 1_735_725_602_000i64);
    assert!(!log.to_string().contains(CHANGED), "{log}");

    let all = answer(
        &client,
        "read_remote_logs",
        json!({ "remote": "Web Box", "service": "user:web.service" }),
    )
    .await;
    assert_eq!(all["lines"].as_array().unwrap().len(), 3);
    assert_eq!(all["more"], false);

    let text = refusal(
        &client,
        "read_remote_logs",
        json!({ "remote": "Web Box", "service": "nope" }),
    )
    .await;
    assert!(text.contains("no service"), "{text}");
}

#[tokio::test]
async fn share_and_forward_open_tunnels_and_stop_them_again() {
    let app = Harness::new(AgentAccess::Control);
    app.allow_all(app.main);
    let client = app.connect().await;

    // SSH forward: loopback only, over a connection without the user's forwards.
    let forwarded = answer(&client, "forward_remote_port", port_3000()).await;
    assert_eq!(forwarded["outcome"], "done", "{forwarded}");
    let forward_id = forwarded["tunnel"].as_str().unwrap().to_string();
    assert!(forward_id.starts_with("share:"), "{forward_id}");
    let url = forwarded["url"].as_str().unwrap();
    assert!(url.starts_with("http://localhost:"), "{url}");
    let local_port: u16 = url
        .strip_prefix("http://localhost:")
        .unwrap()
        .parse()
        .unwrap();
    let forwards = app.lines("ssh.forwards");
    assert_eq!(forwards.len(), 1);
    assert!(forwards[0].starts_with("-F /dev/null "), "{:?}", forwards);
    assert!(
        forwards[0].contains(&format!(
            "-O forward -L 127.0.0.1:{local_port}:localhost:3000 -- one"
        )),
        "{:?}",
        forwards
    );
    assert!(app.lines("ssh.shared")[0].contains("-oClearAllForwardings=yes"));
    let listed = answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" }),
    )
    .await;
    let forward = listed["tunnels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tunnel| tunnel["id"] == forward_id.as_str())
        .unwrap();
    assert_eq!(forward["provider"], "sshForward");
    assert_eq!(forward["reach"], "thisDevice");
    assert_eq!(forward["urls"], json!([url]));
    assert_eq!(forward["port"], 3000);
    assert_eq!(forward["localPort"], local_port);
    assert_eq!(forward["managed"], true);
    assert_eq!(forward["stop"]["available"], true);

    let text = refusal(&client, "forward_remote_port", port_3000()).await;
    assert!(text.contains("already open"), "{text}");
    let stopped = answer(
        &client,
        "stop_remote_forward",
        json!({ "remote": "Web Box", "port": 3000 }),
    )
    .await;
    assert_eq!(stopped["outcome"], "done", "{stopped}");
    assert!(answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" })
    )
    .await["tunnels"]
        .as_array()
        .unwrap()
        .is_empty());

    // Serve (tailnet only) and take it back.
    let served = answer(
        &client,
        "share_remote_port",
        json!({ "remote": "Web Box", "port": 3000, "provider": "serve" }),
    )
    .await;
    assert_eq!(served["outcome"], "done", "{served}");
    assert_eq!(served["tunnel"], "serve:https://box.tail1.ts.net/");
    assert_eq!(served["url"], "https://box.tail1.ts.net/");
    assert_eq!(
        app.lines("tailscale.args"),
        ["serve --bg --yes --https=443 http://127.0.0.1:3000"]
    );
    let listed = answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" }),
    )
    .await;
    let serve = &listed["tunnels"][0];
    assert_eq!(serve["provider"], "tailscaleServe");
    assert_eq!(serve["reach"], "tailnet");
    assert_eq!(serve["port"], 3000);
    assert_eq!(serve["managed"], true);
    let stopped = answer(
        &client,
        "stop_remote_tunnel",
        json!({ "remote": "Web Box", "tunnel": served["tunnel"] }),
    )
    .await;
    assert_eq!(stopped["outcome"], "done", "{stopped}");
    assert!(answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" })
    )
    .await["tunnels"]
        .as_array()
        .unwrap()
        .is_empty());

    // Quick tunnel with invited emails and the server's local name as Host.
    let quick = answer(
        &client,
        "share_remote_port",
        json!({
            "remote": "Web Box", "port": 3000, "provider": "quick",
            "invited_emails": [" Ann@Example.com "], "local_host_header": true,
        }),
    )
    .await;
    assert_eq!(quick["outcome"], "done", "{quick}");
    assert_eq!(quick["url"], "https://quick-brown-fox.trycloudflare.com");
    let quick_id = quick["tunnel"].as_str().unwrap().to_string();
    let args = app.lines("cloudflared.args").remove(0);
    assert!(args.contains("--allowed-mail ann@example.com"), "{args}");
    assert!(args.contains("--http-host-header localhost:3000"), "{args}");
    let listed = answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" }),
    )
    .await;
    let quick_tunnel = &listed["tunnels"][0];
    assert_eq!(quick_tunnel["provider"], "cloudflareQuick");
    assert_eq!(quick_tunnel["reach"], "invited");
    assert_eq!(quick_tunnel["invitedEmails"], json!(["ann@example.com"]));
    let stopped = answer(
        &client,
        "stop_remote_tunnel",
        json!({ "remote": "Web Box", "tunnel": quick_id }),
    )
    .await;
    assert_eq!(stopped["outcome"], "done", "{stopped}");
    assert!(answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" })
    )
    .await["tunnels"]
        .as_array()
        .unwrap()
        .is_empty());

    // Something LocalDeck did not publish is listed but not stoppable, and stopping it is a sentence.
    app.write(
        "serve.json",
        r#"{"TCP":{"443":{"HTTPS":true}},"Web":{"box.tail1.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:9"}}}}}"#,
    );
    let listed = answer(
        &client,
        "list_remote_tunnels",
        json!({ "remote": "Web Box" }),
    )
    .await;
    let foreign = &listed["tunnels"][0];
    assert_eq!(foreign["managed"], false);
    assert_eq!(foreign["stop"]["available"], false);
    assert!(foreign["stop"]["reason"]
        .as_str()
        .unwrap()
        .contains("didn't publish"));
    let text = refusal(
        &client,
        "stop_remote_tunnel",
        json!({ "remote": "Web Box", "tunnel": foreign["id"] }),
    )
    .await;
    assert!(text.contains("didn't publish"), "{text}");
    let text = refusal(
        &client,
        "stop_remote_tunnel",
        json!({ "remote": "Web Box", "tunnel": "nope" }),
    )
    .await;
    assert!(
        text.contains("no longer there") || text.contains("didn't publish"),
        "{text}"
    );
}

#[tokio::test]
async fn added_remotes_have_default_switches_off() {
    let app = Harness::new(AgentAccess::Control);
    let client = app.connect().await;
    for tool in [
        "read_remote_logs",
        "start_remote_project",
        "restart_remote_project",
        "stop_remote_project",
        "control_remote_service",
        "forward_remote_port",
        "stop_remote_forward",
        "share_remote_port",
        "stop_remote_tunnel",
    ] {
        assert!(CONTROL_TOOLS.contains(&tool), "{tool}");
    }
    // The same target is not added twice.
    let duplicate = app.runtime.add_remote("one").unwrap_err().to_string();
    assert!(duplicate.contains("added already"), "{duplicate}");
    let text = refusal(
        &client,
        "read_remote_logs",
        json!({ "remote": "Other Box", "service": "web.service" }),
    )
    .await;
    assert!(text.contains("Read logs"), "{text}");
    // Read tools of a remote still work at Control with all switches off.
    answer(
        &client,
        "get_remote_project",
        json!({ "remote": "Other Box", "project": "/srv/shop" }),
    )
    .await;
    let free = answer(
        &client,
        "suggest_remote_free_port",
        json!({ "remote": "Other Box", "preferred": 4000 }),
    )
    .await;
    assert_eq!(free["port"], 4000);
    // Settings, free-form commands and other hosts are not reachable through any tool.
    let names = tool_names(&client).await;
    for forbidden in [
        "settings",
        "command",
        "shell",
        "environment",
        "host",
        "force",
    ] {
        assert!(
            !names.iter().any(|name| name.contains(forbidden)),
            "{forbidden}: {names:?}"
        );
    }
}
