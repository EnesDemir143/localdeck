//! Reading what `probe.sh` printed. All of it comes from another machine, so nothing here trusts its
//! shape: what can't be read is left out or noted.

use super::containers::{self, Container};
use super::ssh::Failure;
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
    pub place: Place,
    /// On the host's file system only when `place` is the host.
    pub folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Socket {
    pub address: String,
    pub port: u16,
    /// Empty when the account may not see them.
    pub owners: Vec<(u32, String)>,
}

#[derive(Debug, Default)]
pub struct Facts {
    pub host_name: String,
    pub homes: HashSet<String>,
    pub processes: BTreeMap<u32, Process>,
    /// The project folder above a process folder: the nearest Git root, or else the nearest manifest.
    pub roots: HashMap<String, String>,
    /// `None` when they could not be read.
    pub sockets: Option<Vec<Socket>>,
    pub containers: Vec<Container>,
    pub serve: Vec<ServeEntry>,
    pub notes: Vec<String>,
}

/// Without control characters, and not endless.
pub fn clean(text: &str) -> String {
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect()
}

/// The script's sections by name. Lines before the first belong to a login message.
fn sections<'a>(output: &'a str, mark: &str) -> HashMap<&'a str, Vec<&'a str>> {
    let mark = format!("@@ld-{mark} ");
    let mut sections: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut current = None;
    for line in output.lines() {
        if let Some(name) = line.strip_prefix(&mark) {
            // `ports-exit 0` is a section named `ports-exit` with one line.
            let (name, value) = name.split_once(' ').unwrap_or((name, ""));
            let lines = sections.entry(name).or_default();
            if !value.is_empty() {
                lines.push(value);
            }
            current = Some(name);
        } else if let Some(name) = current {
            sections.entry(name).or_default().push(line);
        }
    }
    sections
}

/// `mark` is the one the script was given.
pub fn parse(output: &str, mark: &str) -> Result<Facts, Failure> {
    let sections = sections(output, mark);
    let lines = |name: &str| sections.get(name).map(Vec::as_slice).unwrap_or_default();
    let ended_well = |name: &str| lines(name).first() == Some(&"0");

    let system = lines("system");
    if system.first().is_some_and(|name| *name != "Linux") {
        return Err(Failure::new("LocalDeck can only read servers with Linux."));
    }
    if !sections.contains_key("end") {
        return Err(Failure::new(
            "The connection ended before everything was read.",
        ));
    }

    let homes: HashSet<String> = lines("homes")
        .iter()
        .filter(|home| home.starts_with('/'))
        .map(|home| home.to_string())
        .collect();
    let mut facts = Facts {
        host_name: system.get(1).map(|name| clean(name)).unwrap_or_default(),
        processes: processes(lines("processes"), lines("cgroups"), lines("folders")),
        roots: roots(lines("roots"), &homes),
        homes,
        ..Facts::default()
    };
    if ended_well("ports-exit") {
        facts.sockets = Some(lines("ports").iter().filter_map(|l| socket(l)).collect());
    } else {
        facts.notes.push(
            "The listening ports couldn't be read. The server needs the `ss` command for that."
                .into(),
        );
    }
    let mut seen = HashSet::new();
    for (engine, name) in [("docker", "Docker"), ("podman", "Podman")] {
        if !sections.contains_key(engine) {
            continue;
        }
        if ended_well(&format!("{engine}-exit")) {
            // `docker` may be Podman under another name.
            let found = lines(engine).iter().filter_map(|l| containers::parse(l));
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
    if sections.contains_key("serve") {
        match serve(lines("serve")) {
            Some(entries) => facts.serve = entries,
            None => facts
                .notes
                .push("The addresses of Tailscale Serve couldn't be read.".into()),
        }
    }
    Ok(facts)
}

/// `/proc/<pid>/<file>…` → the number and what follows it.
fn of_process(line: &str) -> Option<(u32, &str)> {
    let (pid, rest) = line.strip_prefix("/proc/")?.split_once('/')?;
    Some((pid.parse().ok()?, rest))
}

fn processes(status: &[&str], cgroups: &[&str], folders: &[&str]) -> BTreeMap<u32, Process> {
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
        let (place, service) = place(path);
        if place != Place::Host {
            process.place = place;
        }
        process.service = service.or(process.service.take());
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

fn is_container_id(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// What a control group such as `/system.slice/docker-<id>.scope` says about its processes.
fn place(path: &str) -> (Place, Option<String>) {
    let mut service = None;
    for part in path.split('/') {
        let name = part.strip_suffix(".scope").unwrap_or(part);
        if name.starts_with("libpod-conmon-") {
            return (Place::Plumbing, None);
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
            return (Place::Container(id.to_string()), None);
        }
        // `user@1000.service` holds everything a user runs.
        if part.ends_with(".service") && !part.starts_with("user@") {
            service = Some(clean(part));
        }
    }
    (Place::Host, service)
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

/// `LISTEN 0 5 127.0.0.1:3000 0.0.0.0:* users:(("node",pid=7,fd=3))`
fn socket(line: &str) -> Option<Socket> {
    let (address, port) = line.split_whitespace().nth(3)?.rsplit_once(':')?;
    let address = address.split('%').next()?;
    let owners = line.split("((").nth(1).unwrap_or_default();
    Some(Socket {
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
    // A client and a daemon of different versions put a warning first.
    let start = lines.iter().position(|line| line.starts_with('{'))?;
    let config: ServeConfig = serde_json::from_str(&lines[start..].join("\n")).ok()?;
    let mut entries = config.entries();
    entries.retain(|entry| is_server_name(&entry.host) && entry.mount.starts_with('/'));
    Some(entries)
}

/// Serve publishes names. An address that is opened must not lead to this computer, so neither
/// `localhost` nor anything that could be read as a number is one.
fn is_server_name(host: &str) -> bool {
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
@@ld-1f folders
lrwxrwxrwx 1 root root 0 Dec 24 18:31 /proc/1/cwd
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/700/cwd -> /home/dev/projects/notes
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/701/cwd -> /home/dev/my shop/apps/web
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/702/cwd -> /home/dev/projects/tool
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/703/cwd -> /home/dev/projects/tool
lrwxrwxrwx 1 dev dev 0 Dec 26 20:44 /proc/704/cwd -> /
@@ld-1f roots
package.json	/home/dev/my shop/apps/web	/home/dev/my shop/apps/web
.git	/home/dev/my shop	/home/dev/my shop/apps/web
package.json	/home/dev/my shop	/home/dev/my shop/apps/web
.git	/home/dev/projects/tool	/home/dev/projects/tool
@@ld-1f ports
LISTEN 0      5                                   127.0.0.1:18780 0.0.0.0:* users:(("python3",pid=700,fd=3))
LISTEN 0      511                                         *:3000        *:* users:(("node",pid=701,fd=20),("node",pid=709,fd=20))
LISTEN 0      4096                100.64.0.1%tailscale0:443   0.0.0.0:*                                     
LISTEN 0      128                                   0.0.0.0:22    0.0.0.0:*                                     
LISTEN 0      128                                      [::]:22       [::]:*                                     
LISTEN 0      4096   [fd7a:115c:a1e0::1]%tailscale0:443      [::]:*                                     
@@ld-1f ports-exit 0
@@ld-1f podman
{ID}	tf-server-1	docker.io/library/server-test:local	running	Up 9 days (healthy)		"tf"	"server"	"/home/dev/projects/wt/deploy"
@@ld-1f podman-exit 0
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
        let facts = parse(&recorded(), MARK).unwrap();
        assert_eq!(facts.host_name, "home-server");
        assert!(facts.notes.is_empty(), "{:?}", facts.notes);
        assert!(!facts.processes.contains_key(&2), "a kernel thread");
        assert_eq!(
            facts.processes[&700],
            Process {
                name: "python3".into(),
                memory_bytes: 28536 * 1024,
                service: Some("notes.service".into()),
                place: Place::Host,
                folder: Some("/home/dev/projects/notes".into()),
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
        assert!(parse(&cut, MARK)
            .unwrap_err()
            .message
            .contains("ended before"));
        let mac = parse("@@ld-1f system\nDarwin\nmac\n@@ld-1f end\n", MARK).unwrap_err();
        assert!(mac.message.contains("Linux"));
    }

    #[test]
    fn what_cannot_be_read_is_noted() {
        let facts = parse(
            "@@ld-1f system\nLinux\nweb\n@@ld-1f docker\npermission denied while trying to connect\n\
             @@ld-1f docker-exit 1\n@@ld-1f podman\n@@ld-1f podman-exit 124\n@@ld-1f serve\nnot running\n\
             @@ld-1f serve-exit 1\n@@ld-1f end\n",
            MARK,
        )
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
        let facts = parse(
            "@@ld-1f system\n@@ld-1f processes\n/proc/x/status:Name:\ta\n/proc/5/status\n/proc/6/status:Name:\n\
             @@ld-1f cgroups\n/proc/5/cgroup\n@@ld-1f folders\n -> /\n/proc/ -> /x\n\
             lrwx /proc/9/cwd -> /gone (deleted)\n@@ld-1f roots\n\n.git\t/a\n@@ld-1f ports\nLISTEN\n\
             LISTEN 0 0 nonsense x\nLISTEN 0 0 :99999 x\nLISTEN 0 0 é:80 x users:((\"a\n@@ld-1f ports-exit 0\n\
             @@ld-1f docker\n\t\t\n@@ld-1f docker-exit 0\n@@ld-1f serve\n{\"Web\":{\"evil/x?:443\":{\"Handlers\":\
             {\"/\":{\"Proxy\":\"3000\"}}}}}\n@@ld-1f end\n",
            MARK,
        )
        .unwrap();
        assert!(facts.processes.is_empty() && facts.roots.is_empty());
        assert_eq!(facts.sockets.unwrap().len(), 1);
        assert!(facts.containers.is_empty());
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
        let facts = parse(&forged, MARK).unwrap();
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
            assert_eq!(place(&path).0, Place::Container(ID.into()), "{path}");
        }
        assert_eq!(
            place("/system.slice/nginx.service"),
            (Place::Host, Some("nginx.service".into()))
        );
    }
}
