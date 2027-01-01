//! Reading what `probe.sh` printed. All of it comes from another machine, so nothing here trusts its
//! shape: what can't be read is left out or noted.

use super::capabilities::{self, Account};
use super::containers::{self, Container};
use super::script::Sections;
use super::sharing;
use super::ssh::Failure;
use super::units::{self, unit_id, Unit};
use crate::models::{Availability, ContainerEngine, HostCapabilities, TunnelTool, UnitScope};
use crate::services::tunnels::tailscale::ServeConfig;
use crate::services::tunnels::types::ServeEntry;
use std::collections::{BTreeMap, HashMap, HashSet};

const MAX_TEXT: usize = 300;
const MAX_CONTAINERS: usize = 1_000;

/// Where a process runs, from its control group.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Host,
    /// By container id.
    Container(String),
    /// Watches over a container from outside.
    Plumbing,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Process {
    pub name: String,
    pub memory_bytes: u64,
    pub service: Option<String>,
    /// The id of `service`, unless it is another user's.
    pub unit: Option<String>,
    pub place: Place,
    /// On the host's file system only when `place` is the host.
    pub folder: Option<String>,
    /// In ticks since the machine started; tells it from a later process with the same number.
    pub started: u64,
    /// Ticks of processor time it has used.
    pub ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Socket {
    pub address: String,
    pub port: u16,
    /// Empty when the account may not see them.
    pub owners: Vec<(u32, String)>,
    /// From its control group, which shows even then.
    pub home: Home,
}

/// What a control group says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Home {
    pub place: Place,
    pub service: Option<String>,
    /// The id of `service`, unless it is another user's.
    pub unit: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// Seconds since the machine started.
    pub uptime: f64,
    pub ticks_per_second: f64,
}

#[derive(Debug, Default)]
pub struct Facts {
    /// Tells this machine from any other, without saying which it is.
    pub identity: String,
    pub host_name: String,
    pub account: Account,
    pub capabilities: HostCapabilities,
    /// Whether the log of system services can be read.
    pub system_log: Availability,
    pub clock: Option<Clock>,
    /// Of the folders that were asked about, those that are there.
    pub present: HashSet<String>,
    pub homes: HashSet<String>,
    pub processes: BTreeMap<u32, Process>,
    /// The project folder above a process folder: the nearest Git root, or else the nearest manifest.
    pub roots: HashMap<String, String>,
    /// `None` when they could not be read.
    pub sockets: Option<Vec<Socket>>,
    pub containers: Vec<Container>,
    pub units: Vec<Unit>,
    pub serve: Vec<ServeEntry>,
    pub tailscale: TunnelTool,
    pub cloudflared: TunnelTool,
    pub named_tunnels: Vec<sharing::Named>,
    pub tunnel_runs: Vec<sharing::Run>,
    pub notes: Vec<String>,
}

impl Facts {
    /// Epoch milliseconds, if these facts were read at `now_ms`.
    pub fn started_at(&self, pid: u32, now_ms: i64) -> Option<i64> {
        let clock = self.clock?;
        let process = self.processes.get(&pid).filter(|p| p.started > 0)?;
        let ago = clock.uptime - process.started as f64 / clock.ticks_per_second;
        (ago >= 0.0).then(|| now_ms - (ago * 1000.0) as i64)
    }
}

/// Without control characters, and not endless.
pub fn clean(text: &str) -> String {
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect()
}

/// What `identity()` prints: 32 hex characters of a machine hash, never empty.
pub fn valid_identity(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Reads a remote's answer, which must say which machine it is.
pub fn parse_remote(sections: &Sections) -> Result<Facts, Failure> {
    let facts = parse(sections)?;
    if !valid_identity(&facts.identity) {
        return Err(Failure::new(
            "The server's machine identity couldn't be read.",
        ));
    }
    Ok(facts)
}

pub fn parse(sections: &Sections) -> Result<Facts, Failure> {
    let lines =
        |name: &str| -> Vec<&str> { sections.lines(name).iter().map(String::as_str).collect() };
    let ended_well = |name: &str| sections.first(name) == Some("0");

    let system = lines("system");
    if system.first().is_some_and(|name| *name != "Linux") {
        return Err(Failure::new("LocalDeck can only read servers with Linux."));
    }
    if !sections.has("end") {
        return Err(Failure::new(
            "The connection ended before everything was read.",
        ));
    }

    let homes: HashSet<String> = lines("homes")
        .iter()
        .filter(|home| home.starts_with('/'))
        .map(|home| home.to_string())
        .collect();
    let account = Account::parse(sections);
    let capabilities = capabilities::parse(sections, &account);
    let mut units = units::parse(UnitScope::User, sections.lines("user-units"));
    units.extend(units::parse(
        UnitScope::System,
        sections.lines("system-units"),
    ));
    let mut facts = Facts {
        identity: sections.first("identity").map(clean).unwrap_or_default(),
        host_name: system.get(1).map(|name| clean(name)).unwrap_or_default(),
        capabilities: capabilities.shown,
        system_log: capabilities.system_log,
        clock: clock(&lines("clock")),
        present: lines("present").iter().map(|l| l.to_string()).collect(),
        processes: processes(
            &lines("processes"),
            &lines("cgroups"),
            &lines("folders"),
            &lines("ticks"),
            account.uid,
        ),
        units,
        roots: roots(&lines("roots"), &homes),
        homes,
        cloudflared: sharing::cloudflared_tool(sections),
        named_tunnels: sharing::named(sections),
        tunnel_runs: sharing::runs(sections),
        ..Facts::default()
    };
    if ended_well("ports-exit") {
        facts.sockets = Some(
            lines("ports")
                .iter()
                .filter_map(|l| socket(l, account.uid))
                .collect(),
        );
    } else {
        facts.notes.push(
            "The listening ports couldn't be read. The server needs the `ss` command for that."
                .into(),
        );
    }
    let mut seen = HashSet::new();
    for (kind, engine, name) in [
        (ContainerEngine::Docker, "docker", "Docker"),
        (ContainerEngine::Podman, "podman", "Podman"),
    ] {
        if !sections.has(engine) {
            continue;
        }
        if ended_well(&format!("{engine}-exit")) {
            // `docker` may be Podman under another name.
            let found = sections.lines(engine).iter();
            let found = found.filter_map(|line| containers::parse(kind, line));
            facts
                .containers
                .extend(found.filter(|container| seen.insert(container.id.clone())));
            facts.containers.truncate(MAX_CONTAINERS);
        } else if lines(engine)
            .iter()
            .any(|l| l.contains("permission denied"))
        {
            facts.notes.push(format!(
                "This account may not use {name}, so its containers aren't shown."
            ));
        } else {
            facts.notes.push(format!(
                "{name} gave no answer, so its containers aren't shown."
            ));
        }
    }
    let serve = serve(&lines("serve"));
    facts.tailscale = sharing::tailscale_tool(sections, &account, serve.is_some());
    if sections.has("serve") && serve.is_none() {
        facts
            .notes
            .push("The addresses of Tailscale Serve couldn't be read.".into());
    }
    facts.serve = serve.unwrap_or_default();
    facts.account = account;
    Ok(facts)
}

/// `/proc/<pid>/<file>…` → the number and what follows it.
fn of_process(line: &str) -> Option<(u32, &str)> {
    let (pid, rest) = line.strip_prefix("/proc/")?.split_once('/')?;
    Some((pid.parse().ok()?, rest))
}

/// The first two lines of `/proc/uptime` and `getconf CLK_TCK`.
fn clock(lines: &[&str]) -> Option<Clock> {
    let number = |at: usize| -> Option<f64> {
        let number = lines.get(at)?.split(' ').next()?.parse().ok()?;
        Some(number).filter(|n: &f64| n.is_finite() && *n > 0.0)
    };
    Some(Clock {
        uptime: number(0)?,
        // Linux says 100 to programs wherever `getconf` is missing.
        ticks_per_second: number(1).unwrap_or(100.0),
    })
}

fn processes(
    status: &[&str],
    cgroups: &[&str],
    folders: &[&str],
    ticks: &[&str],
    uid: Option<u32>,
) -> BTreeMap<u32, Process> {
    let mut processes: BTreeMap<u32, Process> = BTreeMap::new();
    for (pid, rest) in status.iter().filter_map(|line| of_process(line)) {
        let Some((key, value)) = rest
            .strip_prefix("status:")
            .and_then(|rest| rest.split_once(':'))
        else {
            continue;
        };
        let process = processes.entry(pid).or_default();
        match key {
            "Name" => process.name = clean(value),
            "VmRSS" => {
                let kilobytes = value.trim().trim_end_matches(" kB").parse().unwrap_or(0u64);
                process.memory_bytes = kilobytes.saturating_mul(1024);
            }
            _ => {}
        }
    }
    // Threads of the kernel have no memory of their own.
    processes.retain(|_, process| !process.name.is_empty() && process.memory_bytes > 0);

    for (pid, rest) in cgroups.iter().filter_map(|line| of_process(line)) {
        // `cgroup:<number>:<controllers>:<path>`
        let Some((process, path)) = processes.get_mut(&pid).zip(rest.splitn(4, ':').nth(3)) else {
            continue;
        };
        let home = home(path, uid);
        if home.place != Place::Host {
            process.place = home.place;
        }
        if home.service.is_some() {
            (process.service, process.unit) = (home.service, home.unit);
        }
    }
    for line in ticks {
        // `<pid> <parent> … <in user mode> <in the kernel> … <start>`, as in `man proc_pid_stat`.
        let numbers: Vec<&str> = line.split(' ').collect();
        let number = |at: usize| numbers.get(at).and_then(|n| n.parse::<u64>().ok());
        let process = number(0).and_then(|pid| processes.get_mut(&pid.try_into().ok()?));
        if let (Some(process), Some(user), Some(kernel), Some(started)) =
            (process, number(11), number(12), number(19))
        {
            process.ticks = user.saturating_add(kernel);
            process.started = started;
        }
    }
    for line in folders {
        let Some((at, folder)) = line.split_once(" -> /") else {
            continue;
        };
        let pid = at
            .rfind("/proc/")
            .and_then(|start| of_process(&at[start..]));
        let process = pid.and_then(|(pid, _)| processes.get_mut(&pid));
        if let Some(process) = process.filter(|_| !folder.ends_with(" (deleted)")) {
            process.folder = Some(format!("/{folder}"));
        }
    }
    processes
}

pub fn is_container_id(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// What a control group such as `/system.slice/docker-<id>.scope` says about its processes. `uid` is
/// the account's.
fn home(path: &str, uid: Option<u32>) -> Home {
    let elsewhere = |place| Home {
        place,
        ..Home::default()
    };
    let mut service = None;
    let mut unit = None;
    // `user@1000.service` holds everything a user runs; above it are the system's own.
    let mut manager = None;
    for part in path.split('/') {
        let name = part.strip_suffix(".scope").unwrap_or(part);
        if name.starts_with("libpod-conmon-") {
            return elsewhere(Place::Plumbing);
        }
        let id = [
            // With `--cgroups=split`, as Quadlet does.
            "libpod-payload-",
            "libpod-",
            "docker-",
            "cri-containerd-",
            "crio-",
        ]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))
        .unwrap_or(name);
        if is_container_id(id) {
            return elsewhere(Place::Container(id.to_string()));
        }
        if let Some(user) = part.strip_prefix("user@") {
            manager = user.strip_suffix(".service");
        } else if part.ends_with(".service") {
            unit = match manager {
                None => Some(unit_id(UnitScope::System, part)),
                Some(user) => (uid.is_some() && user.parse().ok() == uid)
                    .then(|| unit_id(UnitScope::User, part)),
            };
            service = Some(clean(part));
        }
    }
    Home {
        place: Place::Host,
        service,
        unit,
    }
}

fn roots(lines: &[&str], homes: &HashSet<String>) -> HashMap<String, String> {
    let mut roots: HashMap<String, (bool, String)> = HashMap::new();
    for line in lines {
        let mut parts = line.splitn(3, '\t');
        let (Some(marker), Some(root), Some(folder)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        // A home folder under Git holds settings; what lies in it is still a project.
        if homes.contains(root) {
            continue;
        }
        // Nearest first, so the first of its kind wins. Git wins over a nearer manifest.
        let git = marker == ".git";
        let known = roots.get(folder);
        if known.is_none_or(|(known_git, _)| git && !known_git) {
            roots.insert(folder.to_string(), (git, root.to_string()));
        }
    }
    roots
        .into_iter()
        .map(|(folder, (_, root))| (folder, root))
        .collect()
}

/// `LISTEN 0 5 127.0.0.1:3000 0.0.0.0:* users:(("node",pid=7,fd=3)) ino:1 sk:2 cgroup:/x.service <->`
fn socket(line: &str, uid: Option<u32>) -> Option<Socket> {
    let (address, port) = line.split_whitespace().nth(3)?.rsplit_once(':')?;
    let address = address.split('%').next()?;
    let owners = line.split("((").nth(1).unwrap_or_default();
    // The last one: the name of a program comes before it.
    let group = line.rsplit_once(" cgroup:").map(|(_, rest)| rest);
    let group = group.and_then(|rest| rest.split(' ').next());
    Some(Socket {
        home: group.map(|group| home(group, uid)).unwrap_or_default(),
        address: clean(address.trim_start_matches('[').trim_end_matches(']')),
        port: port.parse().ok()?,
        owners: owners
            .split("),(")
            .filter_map(|owner| {
                let (name, rest) = owner.strip_prefix('"')?.rsplit_once("\",pid=")?;
                let pid = rest.split(',').next()?.parse().ok()?;
                Some((pid, clean(name)))
            })
            .collect(),
    })
}

fn serve(lines: &[&str]) -> Option<Vec<ServeEntry>> {
    // A client and a daemon of different versions put a warning first. No configuration is `null`.
    let start = lines
        .iter()
        .position(|line| line.starts_with('{') || *line == "null")?;
    let config: Option<ServeConfig> = serde_json::from_str(&lines[start..].join("\n")).ok()?;
    let mut entries = config.unwrap_or_default().entries();
    entries.retain(|entry| is_server_name(&entry.host) && entry.mount.starts_with('/'));
    Some(entries)
}

/// Serve publishes names. An address that is opened must not lead to this computer, so neither
/// `localhost` nor anything that could be read as a number is one.
pub fn is_server_name(host: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-.".contains(c);
    let last = host.trim_end_matches('.').rsplit('.').next();
    host.chars().all(plain)
        && last.is_some_and(|last| {
            last.starts_with(|c: char| c.is_ascii_alphabetic())
                && !last.eq_ignore_ascii_case("localhost")
        })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub const MARK: &str = "1f";
    pub const ID: &str = "446e43f87bc64c347893824cdc3803412117183fd5c79fb3b0ba75586a57bdbc";

    /// Recorded from a Debian server with rootless Podman; names changed.
    pub fn recorded() -> String {
        format!(
            r#"Welcome to Debian!
@@ld-1f system
Linux
home-server
@@ld-1f account
1001
dev
/home/dev
@@ld-1f homes
/home/dev
/root
/nonexistent
@@ld-1f processes
/proc/1/status:Name:	systemd
/proc/1/status:VmRSS:	   13000 kB
/proc/2/status:Name:	kthreadd
/proc/700/status:Name:	python3
/proc/700/status:VmRSS:	   28536 kB
/proc/701/status:Name:	node
/proc/701/status:VmRSS:	  100000 kB
/proc/702/status:Name:	bash
/proc/702/status:VmRSS:	    4000 kB
/proc/703/status:Name:	conmon
/proc/703/status:VmRSS:	    2000 kB
/proc/704/status:Name:	server
/proc/704/status:VmRSS:	    9000 kB
@@ld-1f cgroups
/proc/1/cgroup:0::/init.scope
/proc/2/cgroup:0::/
/proc/700/cgroup:0::/user.slice/user-1001.slice/user@1001.service/app.slice/notes.service
/proc/701/cgroup:0::/user.slice/user-1001.slice/session-4.scope
/proc/702/cgroup:0::/user.slice/user-1001.slice/session-4.scope
/proc/703/cgroup:0::/user.slice/user-1001.slice/user@1001.service/user.slice/libpod-conmon-{ID}.scope
/proc/704/cgroup:0::/user.slice/user-1001.slice/user@1001.service/user.slice/libpod-{ID}.scope/container
@@ld-1f clock
843798.44 3223881.42
100
@@ld-1f ticks
1 0 1 1 0 -1 4194560 10581752 8409283 1333 4447 4983 13118 42017 7201 20 0 1 0 15
700 1 700 700 0 -1 4194560 1 2 3 4 1000 200 0 0 20 0 1 0 84044800
704 1 704 704 0 -1 4194560 1 2 3 4 50 50 0 0 20 0 1 0 500
@@ld-1f folders
lrwxrwxrwx 1 root root 0 Dec 24 18:31 /proc/1/cwd
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/700/cwd -> /home/dev/projects/notes
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/701/cwd -> /home/dev/my shop/apps/web
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/702/cwd -> /home/dev/projects/tool
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/703/cwd -> /home/dev/projects/tool
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/704/cwd -> /
@@ld-1f systemd
@@ld-1f user-units-exit 0
@@ld-1f user-units
Type=simple
RemainAfterExit=no
MainPID=700
MemoryCurrent=17432576
CPUUsageNSec=84268613000
WorkingDirectory=/home/dev/projects/notes
Id=notes.service
TriggeredBy=
Description=Notes (PWA)
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/home/dev/.config/systemd/user/notes.service
SourcePath=
CanStart=yes
CanStop=yes

Type=simple
RemainAfterExit=no
MainPID=710
MemoryCurrent=2107064320
CPUUsageNSec=25989488695000
WorkingDirectory=!/home/dev
Id=terminals.service
TriggeredBy=
Description=Terminals
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/home/dev/.config/systemd/user/terminals.service
SourcePath=
CanStart=yes
CanStop=yes

Type=notify
RemainAfterExit=no
MainPID=711
MemoryCurrent=[not set]
CPUUsageNSec=[not set]
WorkingDirectory=!/home/dev
Id=dbus.service
TriggeredBy=
Description=D-Bus User Message Bus
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/usr/lib/systemd/user/dbus.service
SourcePath=
CanStart=yes
CanStop=yes

Type=simple
RemainAfterExit=no
MainPID=0
MemoryCurrent=[not set]
CPUUsageNSec=[not set]
WorkingDirectory=
Id={ID}-4f493c583bb51776.service
TriggeredBy=
Description=[systemd-run] /usr/bin/podman healthcheck run {ID}
LoadState=loaded
ActiveState=inactive
SubState=dead
FragmentPath=/run/user/1001/systemd/transient/{ID}-4f493c583bb51776.service
SourcePath=
CanStart=yes
CanStop=yes

Type=oneshot
RemainAfterExit=no
MainPID=0
MemoryCurrent=[not set]
CPUUsageNSec=[not set]
WorkingDirectory=/home/dev/projects/notes
Id=notes-letter.service
TriggeredBy=notes-letter.timer
Description=Weekly letter
LoadState=loaded
ActiveState=inactive
SubState=dead
FragmentPath=/home/dev/.config/systemd/user/notes-letter.service
SourcePath=
CanStart=yes
CanStop=yes
@@ld-1f system-units
Type=notify
RemainAfterExit=no
MainPID=530
MemoryCurrent=659456
CPUUsageNSec=2944543000
WorkingDirectory=
Id=ssh.service
TriggeredBy=
Description=OpenBSD Secure Shell server
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/usr/lib/systemd/system/ssh.service
SourcePath=
CanStart=yes
CanStop=yes

Type=simple
RemainAfterExit=no
MainPID=531
MemoryCurrent=[not set]
CPUUsageNSec=[not set]
WorkingDirectory=
Id=cron.service
TriggeredBy=
Description=Regular background program processing daemon
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/usr/lib/systemd/system/cron.service
SourcePath=
CanStart=yes
CanStop=yes

Type=notify
RemainAfterExit=no
MainPID=532
MemoryCurrent=[not set]
CPUUsageNSec=[not set]
WorkingDirectory=
Id=tailscaled.service
TriggeredBy=
Description=Tailscale node agent
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/usr/lib/systemd/system/tailscaled.service
SourcePath=
CanStart=yes
CanStop=yes

Type=
Id=gone.service
LoadState=not-found
ActiveState=inactive
SubState=dead
@@ld-1f roots
package.json	/home/dev/my shop/apps/web	/home/dev/my shop/apps/web
.git	/home/dev/my shop	/home/dev/my shop/apps/web
package.json	/home/dev/my shop	/home/dev/my shop/apps/web
.git	/home/dev/projects/tool	/home/dev/projects/tool
@@ld-1f ports
LISTEN 0      5                                   127.0.0.1:18780 0.0.0.0:* users:(("python3",pid=700,fd=3)) uid:1001 ino:27341941 sk:f cgroup:/user.slice/user-1001.slice/user@1001.service/app.slice/notes.service <->
LISTEN 0      511                                         *:3000        *:* users:(("node",pid=701,fd=20),("node",pid=709,fd=20)) uid:1001 ino:9 sk:10 cgroup:/user.slice/user-1001.slice/session-4.scope v6only:0 <->
LISTEN 0      4096                100.64.0.1%tailscale0:443   0.0.0.0:*                                      ino:27066195 sk:2003 cgroup:/system.slice/tailscaled.service <->                       
LISTEN 0      128                                   0.0.0.0:22    0.0.0.0:*                                      ino:5924 sk:1003 cgroup:/system.slice/ssh.service <->                                  
LISTEN 0      128                                      [::]:22       [::]:*                                      ino:5926 sk:1006 cgroup:/system.slice/ssh.service v6only:1 <->                         
LISTEN 0      4096   [fd7a:115c:a1e0::1]%tailscale0:443      [::]:*                                      ino:27067993 sk:2004 cgroup:/system.slice/tailscaled.service v6only:1 <->              
@@ld-1f ports-exit 0
@@ld-1f podman
{ID}	tf-server-1	docker.io/library/server-test:local	running	Up 9 days (healthy)		"tf"	"server"	"/home/dev/projects/wt/deploy"	"podman-compose@tf.service"
@@ld-1f podman-exit 0
@@ld-1f present
@@ld-1f linger
Linger=yes
@@ld-1f journal
user
@@ld-1f tailscale
{{
  "Version": "1.106.6-1-t30c547a20-g232ccd588",
  "BackendState": "Running",
  "AuthURL": ""
}}
@@ld-1f tailscale-exit 0
@@ld-1f operator
@@ld-1f serve
{{"TCP":{{"443":{{"HTTPS":true}},"8443":{{"HTTPS":true}}}},"Web":{{
"home-server.tail1234.ts.net:443":{{"Handlers":{{"/":{{"Proxy":"http://127.0.0.1:18780"}}}}}},
"home-server.tail1234.ts.net:8443":{{"Handlers":{{"/":{{"Proxy":"http://127.0.0.1:11470"}}}}}}}}}}
@@ld-1f serve-exit 0
@@ld-1f end
"#
        )
    }

    #[test]
    fn a_recorded_answer_is_read_completely() {
        let facts = parse(&Sections::parse(&recorded(), MARK)).unwrap();
        assert_eq!(facts.host_name, "home-server");
        assert!(facts.notes.is_empty(), "{:?}", facts.notes);
        assert!(!facts.processes.contains_key(&2), "a kernel thread");
        assert_eq!(
            facts.processes[&700],
            Process {
                name: "python3".into(),
                memory_bytes: 28536 * 1024,
                service: Some("notes.service".into()),
                unit: Some("user:notes.service".into()),
                place: Place::Host,
                folder: Some("/home/dev/projects/notes".into()),
                started: 84_044_800,
                ticks: 1_200,
            }
        );
        assert_eq!(facts.processes[&1].folder, None, "not readable");
        assert_eq!(facts.processes[&703].place, Place::Plumbing);
        assert_eq!(facts.processes[&704].place, Place::Container(ID.into()));
        assert_eq!(
            facts.roots["/home/dev/my shop/apps/web"], "/home/dev/my shop",
            "the Git root wins over a nearer manifest"
        );
        let sockets = facts.sockets.unwrap();
        assert_eq!(sockets.len(), 6);
        assert_eq!((sockets[1].address.as_str(), sockets[1].port), ("*", 3000));
        assert_eq!(sockets[1].owners.len(), 2);
        assert_eq!(sockets[2].address, "100.64.0.1");
        assert!(sockets[2].owners.is_empty());
        assert_eq!(sockets[5].address, "fd7a:115c:a1e0::1");
        assert_eq!(facts.containers.len(), 1);
        assert_eq!(facts.serve.len(), 2);
    }

    #[test]
    fn a_cut_answer_and_another_system_are_failures() {
        let cut = recorded().replace("@@ld-1f end\n", "");
        assert!(parse(&Sections::parse(&cut, MARK))
            .unwrap_err()
            .message
            .contains("ended before"));
        let mac = parse(&Sections::parse(
            "@@ld-1f system\nDarwin\nmac\n@@ld-1f end\n",
            MARK,
        ))
        .unwrap_err();
        assert!(mac.message.contains("Linux"));
    }

    #[test]
    fn a_server_without_a_serve_configuration_is_not_unreadable() {
        let sections = Sections::parse(
            "@@ld-1 system\nLinux\nweb\n@@ld-1 identity\n\
             0123456789abcdef0123456789abcdef\n@@ld-1 account\n1000\ndev\n/home/dev\n\
             @@ld-1 tailscale\n{\"Version\":\"1.80.0\",\"BackendState\":\"Running\"}\n\
             @@ld-1 tailscale-exit 0\n\
             @@ld-1 operator\n{\"OperatorUser\":\"dev\"}\n@@ld-1 serve\nnull\n\
             @@ld-1 serve-exit 0\n@@ld-1 ports-exit 0\n@@ld-1 end\n",
            "1",
        );
        let facts = parse(&sections).unwrap();
        assert!(facts.serve.is_empty());
        assert!(facts.notes.is_empty(), "{:?}", facts.notes);
        assert_eq!(facts.tailscale.state, crate::models::ToolState::Ready);
        assert_eq!(
            serve(&["Warning: versions differ", "null"]),
            Some(Vec::new())
        );
        assert_eq!(serve(&["not json"]), None);
    }

    #[test]
    fn a_remote_identity_is_32_hex_characters() {
        for good in [
            "0123456789abcdef0123456789abcdef",
            "ABCDEF0123456789abcdef0123456789",
        ] {
            assert!(valid_identity(good), "{good}");
        }
        for bad in [
            "",
            "machine-one",
            "0123456789abcdef0123456789abcde",
            "0123456789abcdef0123456789abcdef0",
            "g123456789abcdef0123456789abcdef",
        ] {
            assert!(!valid_identity(bad), "{bad:?}");
        }
        let local = "@@ld-1 system\nLinux\nweb\n@@ld-1 end\n";
        assert!(parse(&Sections::parse(local, "1")).is_ok());
        assert!(super::parse_remote(&Sections::parse(local, "1")).is_err());
        let bad = local.replace("@@ld-1 end", "@@ld-1 identity\nmachine-one\n@@ld-1 end");
        assert!(parse(&Sections::parse(&bad, "1")).is_ok());
        assert!(super::parse_remote(&Sections::parse(&bad, "1")).is_err());
        let good = local.replace(
            "@@ld-1 end",
            "@@ld-1 identity\n0123456789abcdef0123456789abcdef\n@@ld-1 end",
        );
        assert_eq!(
            super::parse_remote(&Sections::parse(&good, "1"))
                .unwrap()
                .identity,
            "0123456789abcdef0123456789abcdef"
        );
    }

    #[test]
    fn what_cannot_be_read_is_noted() {
        let facts = parse(&Sections::parse(
            "@@ld-1f system\nLinux\nweb\n@@ld-1f docker\npermission denied while trying to connect\n\
             @@ld-1f docker-exit 1\n@@ld-1f podman\n@@ld-1f podman-exit 124\n@@ld-1f serve\nnot running\n\
             @@ld-1f serve-exit 1\n@@ld-1f end\n",
            MARK,
        ))
        .unwrap();
        assert!(facts.sockets.is_none());
        let notes = facts.notes.join("\n");
        for part in [
            "`ss`",
            "may not use Docker",
            "Podman gave no",
            "Tailscale Serve",
        ] {
            assert!(notes.contains(part), "{part}: {notes}");
        }
    }

    #[test]
    fn nonsense_never_panics_and_is_left_out() {
        let facts = parse(&Sections::parse(
            "@@ld-1f system\n@@ld-1f account\n-1\n$(id)\n@@ld-1f systemd\n\
             @@ld-1f user-units\nId=-x.service\nLoadState=loaded\n\nId=a b.service\nLoadState=loaded\n\n=\n\
             @@ld-1f clock\nNaN x\n-1\n@@ld-1f ticks\n1 2\n\n@@ld-1f tunnel-configs\nline x\nfile\nfile /a\n\
             @@ld-1f tunnel-processes\npid\npid x\npid 7\nargument --config\n@@ld-1f cloudflared\n\
             @@ld-1f processes\n/proc/x/status:Name:\ta\n/proc/5/status\n/proc/6/status:Name:\n\
             @@ld-1f cgroups\n/proc/5/cgroup\n@@ld-1f folders\n -> /\n/proc/ -> /x\n\
             lrwx /proc/9/cwd -> /gone (deleted)\n@@ld-1f roots\n\n.git\t/a\n@@ld-1f ports\nLISTEN\n\
             LISTEN 0 0 nonsense x\nLISTEN 0 0 :99999 x\nLISTEN 0 0 é:80 x users:((\"a\n@@ld-1f ports-exit 0\n\
             @@ld-1f docker\n\t\t\n@@ld-1f docker-exit 0\n@@ld-1f serve\n{\"Web\":{\"evil/x?:443\":{\"Handlers\":\
             {\"/\":{\"Proxy\":\"3000\"}}}}}\n@@ld-1f end\n",
            MARK,
        ))
        .unwrap();
        assert!(facts.processes.is_empty() && facts.roots.is_empty());
        assert_eq!(facts.sockets.unwrap().len(), 1);
        assert!(facts.containers.is_empty() && facts.units.is_empty());
        assert!(facts.clock.is_none() && facts.named_tunnels.is_empty());
        assert_eq!(
            facts.account.name, "$USER",
            "never a command of the server's"
        );
        assert!(facts.serve.is_empty(), "a host name that isn't one");
    }

    #[test]
    fn a_home_folder_under_git_does_not_hide_the_projects_in_it() {
        let homes = HashSet::from(["/home/dev".to_string()]);
        let lines = [
            "package.json\t/home/dev/shop\t/home/dev/shop/api",
            ".git\t/home/dev\t/home/dev/shop/api",
        ];
        assert_eq!(
            roots(&lines, &homes)["/home/dev/shop/api"],
            "/home/dev/shop"
        );
    }

    #[test]
    fn a_text_on_the_server_does_not_pass_for_a_section() {
        let forged = recorded().replace(
            "Up 9 days",
            "Up\n@@ld serve\n{}\n@@ld- end\n@@ld-2f end\nUp 9 days",
        );
        let facts = parse(&Sections::parse(&forged, MARK)).unwrap();
        assert_eq!(facts.serve.len(), 2);
    }

    #[test]
    fn no_address_leads_to_this_computer() {
        for host in ["a.ts.net", "box", "a1.b2.example"] {
            assert!(is_server_name(host), "{host}");
        }
        for host in [
            "",
            ".",
            "localhost",
            "LOCALHOST.",
            "x.localhost",
            "127.0.0.1",
            "127.1",
            "2130706433",
            "0x7f.1",
            "a.0x7f000001",
            "a@b",
            "a/b",
            "a:1",
        ] {
            assert!(!is_server_name(host), "{host}");
        }
        let mount = |mount: &str| {
            let config = format!(
                r#"{{"Web":{{"a.ts.net:443":{{"Handlers":{{"{mount}":{{"Proxy":"3000"}}}}}}}}}}"#
            );
            serve(&[&config]).unwrap().len()
        };
        assert_eq!((mount("/x"), mount("@localhost/x"), mount("")), (1, 0, 0));
    }

    #[test]
    fn docker_control_groups_of_both_generations() {
        for path in [
            format!("/system.slice/docker-{ID}.scope"),
            format!("/docker/{ID}"),
            format!("/kubepods.slice/cri-containerd-{ID}.scope"),
            format!("/system.slice/web.service/libpod-payload-{ID}"),
        ] {
            assert_eq!(
                home(&path, None).place,
                Place::Container(ID.into()),
                "{path}"
            );
        }
        let nginx = home("/system.slice/nginx.service", None);
        assert_eq!(nginx.place, Place::Host);
        assert_eq!(nginx.unit.as_deref(), Some("system:nginx.service"));
    }
}
