//! Sharing ports of a remote, down to child processes: a script stands in for `ssh` and runs
//! LocalDeck's scripts here, next to stand-ins for the server's `cloudflared` and `tailscale`.

use localdeck_lib::engine::project_detector::DetectorConfig;
use localdeck_lib::engine::raw::SocketScan;
use localdeck_lib::engine::Engine;
use localdeck_lib::error::{AppError, AppResult};
use localdeck_lib::models::{
    AgentAccess, RemoteAddress, RemoteAgentAccess, RemoteId, RemoteShareRequest, Settings, Tunnel,
    TunnelProvider, TunnelReach, TunnelStatus,
};
use localdeck_lib::persistence::Database;
use localdeck_lib::services::remote::{Actor, SshPaths};
use localdeck_lib::services::runtime::{Runtime, ScanResult};
use localdeck_lib::services::tunnels::types::ToolPaths;
use std::fs;
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use tempfile::TempDir;

use TunnelProvider::{CloudflareQuick, SshForward, TailscaleFunnel, TailscaleServe};

const DEADLINE: Duration = Duration::from_secs(20);

/// The server's answers: what it runs comes from a file, every other script is really run.
const SSH: &str = r#"
for last; do :; done
case "$last" in
*/proc/*)
	sed "s/^@@ld /@@ld-$mark /" "$here/server.txt"
	echo "@@ld-$mark serve"; cat "$here/serve.json"; echo
	echo "@@ld-$mark serve-exit 0"; echo "@@ld-$mark end"
	;;
*)
	[ ! -e "$here/before.sh" ] || . "$here/before.sh"
	export HOME="$here" PATH="$here:$PATH"
	exec sh -c "$last"
	;;
esac
"#;

const QUICK: &str = r#"cat >&2 <<'END'
2027-01-01T10:00:01Z INF |  https://quick-brown-fox.trycloudflare.com             |
2027-01-01T10:00:02Z INF Registered tunnel connection connIndex=0 connection=aa protocol=quic
END
exec sleep 60
"#;

/// Publishes what it is asked to.
const PUBLISH: &str = r#"port=${4#--https=} allow=
[ "$1" = serve ] || allow=",\"AllowFunnel\":{\"box.tail1.ts.net:$port\":true}"
printf '{"TCP":{"%s":{"HTTPS":true}},"Web":{"box.tail1.ts.net:%s":{"Handlers":{"/":{"Proxy":"%s"}}}}%s}' \
	"$port" "$port" "$5" "$allow" >"$here/serve.json"
"#;

struct Harness {
    runtime: Runtime,
    id: RemoteId,
    /// Listens on the server.
    port: u16,
    /// Keeps the same number taken here.
    _taken: TcpListener,
    tmp: TempDir,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.runtime.end_tunnels();
        self.runtime.close_remotes();
        if !std::thread::panicking() {
            self.expect_ended("pids");
            self.expect_ended("ssh.pids");
        }
    }
}

fn harness() -> Harness {
    let tmp = TempDir::new().unwrap();
    let stand_ins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-ins");
    for tool in ["ssh", "cloudflared", "tailscale"] {
        symlink(stand_ins.join(tool), tmp.path().join(tool)).unwrap();
    }
    // As LocalDeck's scripts find out which machine it is.
    let identity =
        "{ [ -s /etc/machine-id ] && cat /etc/machine-id 2>/dev/null || uname -n; } | sha256sum | cut -c1-32";
    let identity = Command::new("sh").args(["-c", identity]).output().unwrap();
    let identity = String::from_utf8(identity.stdout).unwrap();
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let server = format!(
        "@@ld begin\n@@ld system\nLinux\nbox\n@@ld identity\n{identity}@@ld homes\n\
         @@ld processes\n@@ld cgroups\n@@ld folders\n@@ld roots\n@@ld ports\n\
         LISTEN 0 5 127.0.0.1:{port} 0.0.0.0:* users:((\"web\",pid=700,fd=3))\n\
         LISTEN 0 5 10.0.0.5:5432 0.0.0.0:*\n\
         @@ld ports-exit 0\n"
    );
    for (file, content) in [
        ("server.txt", server.as_str()),
        ("serve.json", "{}"),
        ("ssh.sh", SSH),
        ("cloudflared.sh", QUICK),
        ("tailscale.sh", PUBLISH),
    ] {
        fs::write(tmp.path().join(file), content).unwrap();
    }
    let engine = Engine::new(DetectorConfig::default());
    let runtime = Runtime::new(Database::open_in_memory().unwrap(), engine).unwrap();
    runtime.set_tool_paths(ToolPaths::default());
    runtime.set_ssh_paths(SshPaths {
        ssh: Some(tmp.path().join("ssh")),
        config: None,
    });
    let id = runtime.add_remote("web").unwrap().id;
    Harness {
        runtime,
        id,
        port,
        _taken: taken,
        tmp,
    }
}

impl Harness {
    fn write(&self, file: &str, content: &str) {
        fs::write(self.tmp.path().join(file), content).unwrap();
    }

    fn lines(&self, file: &str) -> Vec<String> {
        let text = fs::read_to_string(self.tmp.path().join(file)).unwrap_or_default();
        text.lines().map(str::to_string).collect()
    }

    fn request(&self, port: u16, provider: TunnelProvider) -> RemoteShareRequest {
        let snapshot = self.runtime.refresh_remote(self.id).unwrap();
        let port = snapshot.ports.iter().find(|p| p.port == port).unwrap();
        RemoteShareRequest {
            port_id: port.id.clone(),
            provider,
            allowed_emails: Vec::new(),
            local_host_header: false,
            local_port: None,
        }
    }

    fn share_as(&self, actor: Actor, provider: TunnelProvider) -> AppResult<String> {
        let request = self.request(self.port, provider);
        self.runtime
            .share_remote_port(actor, self.id, request)
            .map(|done| done.id)
    }

    fn share(&self, provider: TunnelProvider) -> AppResult<String> {
        self.share_as(Actor::User, provider)
    }

    fn stop(&self, id: &str) -> AppResult<()> {
        self.runtime
            .stop_remote_tunnel(Actor::User, self.id, id)
            .map(drop)
    }

    fn tunnels(&self) -> Vec<Tunnel> {
        self.runtime.apply_scan(ScanResult {
            processes: Vec::new(),
            sockets: Ok(SocketScan {
                sockets: Vec::new(),
                skipped: 0,
            }),
            duration_ms: 1,
        });
        self.runtime.snapshot().tunnels.tunnels.clone()
    }

    fn addresses(&self) -> Vec<RemoteAddress> {
        self.runtime.refresh_remote(self.id).unwrap().addresses
    }

    /// The run list empties once the supervisor has reaped each ended child.
    fn expect_no_tunnels(&self) {
        let deadline = Instant::now() + DEADLINE;
        loop {
            let tunnels = self.tunnels();
            if tunnels.is_empty() {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "still listed: {:?}",
                tunnels.iter().map(|tunnel| &tunnel.id).collect::<Vec<_>>()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Every process whose number is in `file`.
    fn expect_ended(&self, file: &str) {
        let deadline = Instant::now() + DEADLINE;
        for pid in self.lines(file) {
            let pid: libc::pid_t = pid.parse().unwrap();
            assert!(pid > 1);
            // SAFETY: signal 0 only asks whether the process exists.
            while unsafe { libc::kill(pid, 0) } == 0 {
                assert!(Instant::now() < deadline, "{pid} is still running");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    fn allow(&self, access: RemoteAgentAccess) {
        let settings = Settings {
            agent_access: AgentAccess::Control,
            ..self.runtime.settings()
        };
        self.runtime.update_settings(settings).unwrap();
        self.runtime
            .set_remote_agent_access(self.id, access)
            .unwrap();
    }
}

fn message<T: std::fmt::Debug>(result: AppResult<T>) -> String {
    result.unwrap_err().to_string()
}

#[test]
fn a_port_is_opened_here_at_a_free_port_and_closed_again() {
    let h = harness();
    let id = h.share(SshForward).unwrap();
    let tunnel = &h.tunnels()[0];
    assert_eq!(tunnel.id, id);
    assert_eq!(tunnel.status, TunnelStatus::Active);
    assert_eq!(tunnel.reach, TunnelReach::ThisDevice);
    assert_eq!(tunnel.remote_id, Some(h.id));
    assert_eq!(tunnel.local_port, Some(h.port));
    let url = &tunnel.routes[0].url;
    let local: u16 = url
        .strip_prefix("http://localhost:")
        .unwrap()
        .parse()
        .unwrap();
    assert!(local > h.port, "that number is taken here");
    let forwards = h.lines("ssh.forwards");
    let asked = format!(
        " -O forward -L 127.0.0.1:{local}:localhost:{} -- web",
        h.port
    );
    assert!(forwards[0].ends_with(&asked), "{forwards:?}");
    assert!(forwards[0].starts_with("-F /dev/null "), "{forwards:?}");
    let connection = h.lines("ssh.shared").pop().unwrap();
    assert!(connection.contains("-oClearAllForwardings=yes"));

    let again = message(h.share(SshForward));
    assert!(again.contains("already open"), "{again}");

    h.stop(&id).unwrap();
    assert!(h.tunnels().is_empty());
    assert_eq!(h.lines("ssh.forwards").len(), 1);
    assert!(matches!(h.stop(&id), Err(AppError::TunnelNotFound { .. })));
}

#[test]
fn a_wanted_port_is_used_or_refused_and_never_replaced() {
    let h = harness();
    let open = |port, local| {
        let request = RemoteShareRequest {
            local_port: Some(local),
            ..h.request(port, SshForward)
        };
        h.runtime.share_remote_port(Actor::User, h.id, request)
    };
    assert!(message(open(h.port, h.port)).contains("is taken"));
    assert!(message(open(h.port, 80)).contains("1024"));
    assert!(h.lines("ssh.forwards").is_empty());

    let free = {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.local_addr().unwrap().port()
    };
    open(5432, free).unwrap();
    let asked = h.lines("ssh.forwards").remove(0);
    let expected = format!("-L 127.0.0.1:{free}:10.0.0.5:5432 -- web");
    assert!(asked.ends_with(&expected), "not on the loopback: {asked}");
}

#[test]
fn a_forward_that_cannot_be_opened_leaves_nothing_behind() {
    let h = harness();
    h.write(
        "forward.sh",
        "echo 'mux_client_forward: forwarding request failed: administratively prohibited' >&2; exit 255",
    );
    let refused = message(h.share(SshForward));
    assert!(refused.contains("administratively prohibited"), "{refused}");
    // The same name leads to another machine on this connection.
    h.write(
        "before.sh",
        r#"case "$last" in *"localdeck forward") echo "@@ld-forward identity"; echo other; exit ;; esac"#,
    );
    let other = message(h.share(SshForward));
    assert!(other.contains("Another machine"), "{other}");
    assert_eq!(h.lines("ssh.forwards").len(), 1, "nothing was opened there");
    let deadline = Instant::now() + DEADLINE;
    while !h.tunnels().is_empty() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_lost_connection_fails_with_a_reason_and_can_be_dismissed() {
    let h = harness();
    let id = h.share(SshForward).unwrap();
    let pid: libc::pid_t = h.lines("ssh.pids").pop().unwrap().parse().unwrap();
    // SAFETY: the group of the stand-in that LocalDeck has just started.
    unsafe { libc::killpg(pid, libc::SIGKILL) };
    let deadline = Instant::now() + DEADLINE;
    while h.tunnels()[0].status != TunnelStatus::Failed {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    let tunnel = h.tunnels().remove(0);
    assert_eq!(tunnel.error.unwrap(), "Something else ended `ssh`");
    h.stop(&id).unwrap();
    assert!(h.tunnels().is_empty());
}

#[test]
fn a_quick_tunnel_runs_on_the_server_until_it_is_stopped() {
    let h = harness();
    let request = RemoteShareRequest {
        allowed_emails: vec![" Ann@Example.com ".into()],
        local_host_header: true,
        ..h.request(h.port, CloudflareQuick)
    };
    let id = h
        .runtime
        .share_remote_port(Actor::User, h.id, request)
        .unwrap()
        .id;
    let tunnel = h.tunnels().remove(0);
    assert_eq!(tunnel.status, TunnelStatus::Active);
    assert_eq!(tunnel.reach, TunnelReach::Invited);
    assert_eq!(tunnel.remote_id, Some(h.id));
    let url = "https://quick-brown-fox.trycloudflare.com";
    assert_eq!(tunnel.routes[0].url, url);
    let port = h.port;
    assert_eq!(
        h.lines("cloudflared.args"),
        [format!(
            "tunnel --config /dev/null --no-autoupdate --metrics 127.0.0.1:0 --http-host-header \
             localhost:{port} --allowed-mail ann@example.com --url http://localhost:{port}"
        )]
    );
    h.stop(&id).unwrap();
    assert!(h.tunnels().is_empty());
    h.expect_ended("pids");
}

#[test]
fn a_quick_tunnel_that_fails_says_why() {
    let h = harness();
    h.write(
        "cloudflared.sh",
        "echo '2027-01-01T10:00:01Z ERR failed to request quick Tunnel: 429' >&2; exit 1",
    );
    let why = message(h.share(CloudflareQuick));
    assert_eq!(why, "failed to request quick Tunnel: 429");
    assert!(h.tunnels().is_empty());
    let mut local_only = h.request(5432, CloudflareQuick);
    let refused = |request| message(h.runtime.share_remote_port(Actor::User, h.id, request));
    assert!(refused(local_only.clone()).contains("doesn't answer on the server itself"));
    // A limit that can't be kept must not turn into an open page.
    local_only.provider = TailscaleFunnel;
    local_only.allowed_emails = vec!["a@example.com".into()];
    assert!(refused(local_only).contains("invited emails"));
}

#[test]
fn quitting_or_removing_the_remote_ends_what_runs() {
    for quit in [true, false] {
        let h = harness();
        h.share(SshForward).unwrap();
        h.share(CloudflareQuick).unwrap();
        assert_eq!(h.tunnels().len(), 2);
        if quit {
            h.runtime.end_tunnels();
            h.runtime.close_remotes();
        } else {
            h.runtime.remove_remote(h.id).unwrap();
        }
        h.expect_ended("pids");
        h.expect_ended("ssh.pids");
        h.expect_no_tunnels();
    }
}

#[test]
fn an_address_is_published_marked_and_taken_back() {
    for (provider, command, reach) in [
        (TailscaleServe, "serve", TunnelReach::Tailnet),
        (TailscaleFunnel, "funnel", TunnelReach::Public),
    ] {
        let h = harness();
        let id = h.share(provider).unwrap();
        assert_eq!(id, "serve:https://box.tail1.ts.net/");
        let published = h.addresses().remove(0);
        assert_eq!((published.id.as_str(), published.reach), (&*id, reach));
        assert!(published.managed);
        let qr = h.runtime.remote_address_qr(h.id, &id).unwrap();
        assert!(qr.starts_with("data:image/svg+xml;base64,"));
        assert!(h.tunnels().is_empty(), "it is no process of LocalDeck");
        assert!(message(h.share(provider)).contains("already published"));

        h.stop(&id).unwrap();
        assert!(h.addresses().is_empty());
        assert_eq!(
            h.lines("tailscale.args"),
            [
                format!(
                    "{command} --bg --yes --https=443 http://127.0.0.1:{}",
                    h.port
                ),
                "serve --yes --https=443 --set-path=/ off".to_string(),
            ]
        );
        let gone = message(h.stop(&id));
        assert!(gone.contains("didn't publish"), "{gone}");
    }
}

#[test]
fn an_address_of_someone_else_is_left_alone() {
    let h = harness();
    let theirs = r#"{"TCP":{"443":{"HTTPS":true}},
        "Web":{"box.tail1.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:9"}}}}}"#;
    h.write("serve.json", theirs);
    let foreign = h.addresses().remove(0);
    assert!(!foreign.managed);
    assert!(message(h.stop(&foreign.id)).contains("didn't publish"));
    // It keeps its port, too.
    let id = h.share(TailscaleServe).unwrap();
    assert_eq!(id, "serve:https://box.tail1.ts.net:8443/");

    // Someone points LocalDeck's own address somewhere else.
    h.write("serve.json", &theirs.replace("443", "8443"));
    assert!(!h.addresses()[0].managed);
    assert!(message(h.stop(&id)).contains("has changed this address"));
    assert_eq!(h.lines("tailscale.args").len(), 1, "nothing was taken back");
    assert_eq!(h.addresses().len(), 1);
}

#[test]
fn a_configuration_that_changes_in_between_is_looked_at_again() {
    let h = harness();
    // Someone takes the port after LocalDeck has chosen it.
    h.write(
        "before.sh",
        r#"case "$last" in *other-machine*"read -r seen"*)
	if [ ! -e "$here/taken" ]; then
		: >"$here/taken"
		echo '{"TCP":{"443":{"HTTPS":true}}}' >"$here/serve.json"
	fi ;;
esac"#,
    );
    let id = h.share(TailscaleServe).unwrap();
    assert_eq!(id, "serve:https://box.tail1.ts.net:8443/");
    assert_eq!(h.lines("tailscale.args").len(), 1);
}

/// An address that was published without LocalDeck knowing it would stay there as someone else's.
#[test]
fn an_address_published_while_the_connection_was_lost_is_still_localdecks() {
    for stays_lost in [false, true] {
        let h = harness();
        h.write(
            "before.sh",
            r#"case "$last" in
*other-machine*"read -r seen"*)
	: >"$here/lost"
	export HOME="$here" PATH="$here:$PATH"
	sh -c "$last" | sed "/ said/q"; exit 255 ;;
*"read -r seen"*)
	[ ! -e "$here/lost" ] || [ ! -e "$here/stays" ] || exit 255 ;;
esac"#,
        );
        if stays_lost {
            h.write("stays", "");
        }
        let shared = h.share(TailscaleServe);
        match stays_lost {
            true => assert!(message(shared).contains("may be published")),
            false => assert_eq!(shared.unwrap(), "serve:https://box.tail1.ts.net/"),
        }
        assert!(h.addresses()[0].managed);
    }
}

#[test]
fn what_tailscale_refuses_comes_with_a_way_out() {
    let h = harness();
    let fix = |result: AppResult<String>| match result.unwrap_err() {
        AppError::RemoteUnavailable { fix_command, .. } => fix_command.unwrap(),
        err => panic!("{err:?}"),
    };
    h.write(
        "tailscale.sh",
        "echo 'sending serve config: Access denied: serve config denied' >&2; exit 1",
    );
    let operator = "sudo tailscale set --operator=$USER";
    assert_eq!(fix(h.share(TailscaleServe)), operator);
    let setup = "https://login.tailscale.com/f/funnel?node=nABC";
    h.write(
        "tailscale.sh",
        &format!("printf '\\nTo enable, visit:\\n\\n         {setup}\\n\\n'"),
    );
    assert_eq!(fix(h.share(TailscaleFunnel)), setup);
    assert!(h.addresses().is_empty());
}

#[test]
fn an_agent_needs_the_permission_for_each_way_to_start_and_to_stop() {
    let h = harness();
    let ways = [
        (SshForward, "forward"),
        (TailscaleServe, "private"),
        (TailscaleFunnel, "public"),
        (CloudflareQuick, "public"),
    ];
    let only = |name: &str| RemoteAgentAccess {
        read_logs: true,
        control: true,
        forward_ports: name == "forward",
        private_tunnels: name == "private",
        public_tunnels: name == "public",
    };
    for (provider, needed) in ways {
        for given in ["none", "forward", "private", "public"] {
            h.allow(only(given));
            if given != needed {
                let denied = h.share_as(Actor::Agent, provider);
                assert!(
                    matches!(denied, Err(AppError::RemoteAccessDenied(_))),
                    "{provider:?} with {given}: {denied:?}"
                );
            }
        }
        h.allow(only(needed));
        let id = h.share_as(Actor::Agent, provider).unwrap();
        let stop = || h.runtime.stop_remote_tunnel(Actor::Agent, h.id, &id);
        h.allow(only("none"));
        assert!(matches!(stop(), Err(AppError::RemoteAccessDenied(_))));
        let there = h.tunnels().len() + h.addresses().len();
        assert_eq!(there, 1, "{provider:?}");
        h.allow(only(needed));
        stop().unwrap();
        assert_eq!(h.tunnels().len() + h.addresses().len(), 0);
    }
}
