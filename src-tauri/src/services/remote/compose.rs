//! From what the script printed to what the page shows. The rules are in "What belongs to a project"
//! of the remotes design.

use super::containers::Container;
use super::probe::{clean, Facts, Place, Process};
use crate::engine::project_detector::{HOME_CACHES, SYSTEM_LOCATIONS};
use crate::engine::stack_detector::humanize_name;
use crate::engine::tooling::{is_shell_name, is_tooling_name};
use crate::models::{
    ContainerEngine, ContainerInfo, ContainerState, Controls, HostCapabilities, RemoteAddress,
    RemoteId, RemotePort, RemoteProcess, RemoteProject, RemoteSnapshot, RuntimeStatus, TunnelTool,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::net::IpAddr;
use std::path::Path;

/// Keeps containers running, but is not part of any project.
const PLUMBING: &[&str] = &[
    "aardvark-dns",
    "catatonit",
    "conmon",
    "containerd",
    "containerd-shim",
    "docker-proxy",
    "dockerd",
    "netavark",
    "podman",
    "rootlesskit",
    "rootlessport",
    "slirp4netns",
];
const TEMPORARY: &[&str] = &["/tmp", "/var/tmp", "/run", "/proc", "/sys", "/dev"];

#[derive(Default)]
struct Group {
    name: String,
    root: Option<String>,
    processes: BTreeSet<u32>,
    /// Indices into `Facts::containers`.
    containers: Vec<usize>,
}

fn inside(path: &str, folder: &str) -> bool {
    Path::new(path).starts_with(folder)
}

/// Neither part of the system nor a home folder itself.
fn can_hold_a_project(folder: &str, homes: &HashSet<String>) -> bool {
    if folder == "/" || folder == "/root" || homes.contains(folder) {
        return false;
    }
    if [SYSTEM_LOCATIONS, TEMPORARY]
        .concat()
        .iter()
        .any(|place| inside(folder, place))
    {
        return false;
    }
    !homes.iter().filter(|home| *home != "/").any(|home| {
        let below = Path::new(folder).strip_prefix(home);
        below.is_ok_and(|below| HOME_CACHES.iter().any(|cache| below.starts_with(cache)))
    })
}

/// Whether a process is something that was started to run in its folder.
fn runs_for_a_project(process: &Process) -> bool {
    let name = process.name.as_str();
    process.place == Place::Host
        && !is_tooling_name(name)
        && !PLUMBING.contains(&name)
        && !name.starts_with("pasta")
        // A service may well be a shell script.
        && (!is_shell_name(name) || process.service.is_some())
}

fn project_folder<'a>(
    facts: &'a Facts,
    pid: u32,
    process: &'a Process,
    listening: &HashSet<u32>,
) -> Option<&'a str> {
    if !runs_for_a_project(process) {
        return None;
    }
    let folder = process.folder.as_ref()?;
    let root = facts.roots.get(folder);
    if let Some(root) = root.filter(|root| can_hold_a_project(root, &facts.homes)) {
        return Some(root);
    }
    // Without a marker, only something that serves proves that this is more than any folder.
    let serves = process.service.is_some() || listening.contains(&pid);
    (serves && can_hold_a_project(folder, &facts.homes)).then_some(folder)
}

fn folder_name(path: &str) -> String {
    humanize_name(&clean(path.rsplit('/').next().unwrap_or(path)))
}

fn is_up(container: &Container) -> bool {
    matches!(
        container.state,
        ContainerState::Running | ContainerState::Unhealthy
    )
}

/// By project id.
fn groups(facts: &Facts) -> BTreeMap<String, Group> {
    let listening: HashSet<u32> = facts
        .sockets
        .iter()
        .flatten()
        .flat_map(|socket| socket.owners.iter().map(|(pid, _)| *pid))
        .collect();
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for (pid, process) in &facts.processes {
        if let Some(root) = project_folder(facts, *pid, process, &listening) {
            let group = groups.entry(format!("dir:{root}")).or_default();
            group.processes.insert(*pid);
            if group.root.is_none() {
                group.name = folder_name(root);
                group.root = Some(root.to_string());
            }
        }
    }
    let roots: Vec<String> = groups.values().filter_map(|g| g.root.clone()).collect();
    for (index, container) in facts.containers.iter().enumerate() {
        let (id, name, root) = match &container.compose {
            Some(compose) => {
                let folder = compose.folder.as_deref();
                // The innermost one, if projects lie in each other.
                let around = folder.and_then(|folder| {
                    let around = roots.iter().filter(|root| inside(folder, root));
                    around.max_by_key(|root| root.len())
                });
                match around {
                    Some(root) => (format!("dir:{root}"), String::new(), None),
                    None => (
                        format!("compose:{}:{}", compose.project, folder.unwrap_or_default()),
                        compose.project.clone(),
                        compose.folder.clone(),
                    ),
                }
            }
            None => (
                format!("container:{}", container.name),
                container.name.clone(),
                None,
            ),
        };
        let group = groups.entry(id).or_insert_with(|| Group {
            name,
            root,
            ..Group::default()
        });
        group.containers.push(index);
    }
    let up = |index: &usize| is_up(&facts.containers[*index]);
    groups.retain(|_, group| !group.processes.is_empty() || group.containers.iter().any(up));
    groups
}

/// Addresses in the ranges Tailscale gives out.
fn is_tailnet(address: &str) -> bool {
    match address.parse().map(|ip: IpAddr| ip.to_canonical()) {
        Ok(IpAddr::V4(ip)) => {
            let [a, b, ..] = ip.octets();
            a == 100 && (64..128).contains(&b)
        }
        Ok(IpAddr::V6(ip)) => ip.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
        Err(_) => false,
    }
}

struct Owner {
    name: Option<String>,
    project: Option<String>,
}

fn ports(facts: &Facts, groups: &BTreeMap<String, Group>) -> Vec<RemotePort> {
    let mut by_pid: HashMap<u32, &String> = HashMap::new();
    let mut by_container: HashMap<&str, (&Container, &String)> = HashMap::new();
    let mut by_published: HashMap<u16, (&Container, &String)> = HashMap::new();
    for (id, group) in groups {
        by_pid.extend(group.processes.iter().map(|pid| (*pid, id)));
        for container in group
            .containers
            .iter()
            .map(|index| &facts.containers[*index])
        {
            by_container.insert(&container.id, (container, id));
            // A stopped one still names the ports it would like to have.
            if is_up(container) {
                by_published.extend(container.ports.iter().map(|port| (*port, (container, id))));
            }
        }
    }
    let owner = |socket: &super::probe::Socket| {
        for (pid, name) in &socket.owners {
            let place = facts.processes.get(pid).map(|process| &process.place);
            if let Some(Place::Container(id)) = place {
                if let Some((container, project)) = by_container.get(id.as_str()) {
                    return Owner {
                        name: Some(container.name.clone()),
                        project: Some(project.to_string()),
                    };
                }
            }
            if let Some(project) = by_pid.get(pid) {
                return Owner {
                    name: Some(name.clone()),
                    project: Some(project.to_string()),
                };
            }
        }
        // What listens for a container is the engine's own process, often of another user.
        let engine = |name: &str| PLUMBING.contains(&name) || name.starts_with("pasta");
        if socket.owners.iter().all(|(_, name)| engine(name)) {
            if let Some((container, project)) = by_published.get(&socket.port) {
                return Owner {
                    name: Some(container.name.clone()),
                    project: Some(project.to_string()),
                };
            }
        }
        let served = facts.serve.iter().any(|entry| entry.port == socket.port);
        let name = match socket.owners.first() {
            Some((_, name)) => Some(name.clone()),
            None if served && is_tailnet(&socket.address) => Some("Tailscale".to_string()),
            None => None,
        };
        Owner {
            name,
            project: None,
        }
    };

    let mut ports: BTreeMap<(u16, Option<String>, Option<String>), Vec<String>> = BTreeMap::new();
    for socket in facts.sockets.iter().flatten() {
        let Owner { name, project } = owner(socket);
        let addresses = ports.entry((socket.port, name, project)).or_default();
        if !addresses.contains(&socket.address) {
            addresses.push(socket.address.clone());
        }
    }
    ports
        .into_iter()
        .map(|((port, owner, project_id), addresses)| RemotePort {
            id: format!(
                "tcp:{port}:{}:{}",
                owner.as_deref().unwrap_or_default(),
                project_id.as_deref().unwrap_or_default()
            ),
            port,
            on_loopback: addresses.iter().any(|address| on_loopback(address)),
            addresses,
            owner,
            project_id,
        })
        .collect()
}

/// Whether what listens on `address` answers on the loopback, where Tailscale looks for it.
fn on_loopback(address: &str) -> bool {
    address == "*"
        || address
            .parse::<IpAddr>()
            // Programs that listen on both families show `::ffff:127.0.0.1`.
            .map(|ip| ip.to_canonical())
            .is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified())
}

fn addresses(facts: &Facts, ports: &[RemotePort]) -> Vec<RemoteAddress> {
    let mut addresses: Vec<RemoteAddress> = Vec::new();
    for entry in &facts.serve {
        let local_port = entry.route.local_port;
        let behind = ports
            .iter()
            .find(|p| Some(p.port) == local_port && p.addresses.iter().any(|a| on_loopback(a)));
        let id = format!("serve:{}", entry.route.url);
        if addresses.iter().any(|address| address.id == id) {
            continue;
        }
        addresses.push(RemoteAddress {
            id,
            url: entry.route.url.clone(),
            reach: entry.reach,
            service: clean(&entry.route.service),
            local_port,
            listening: local_port
                .filter(|_| facts.sockets.is_some())
                .map(|_| behind.is_some()),
            project_id: behind.and_then(|port| port.project_id.clone()),
            managed: false,
        });
    }
    addresses
}

fn container(container: &Container) -> ContainerInfo {
    let service = container
        .compose
        .as_ref()
        .map(|compose| &compose.service)
        .filter(|service| !service.is_empty());
    ContainerInfo {
        id: container.id.clone(),
        engine: ContainerEngine::Podman,
        name: service.unwrap_or(&container.name).clone(),
        image: container.image.clone(),
        state: container.state,
        status: container.status.clone(),
        ports: container.ports.clone(),
        cpu_percent: None,
        memory_bytes: None,
        controls: Controls::default(),
    }
}

pub fn snapshot(remote_id: RemoteId, facts: &Facts, checked_at: i64) -> RemoteSnapshot {
    let groups = groups(facts);
    let ports = ports(facts, &groups);
    let addresses = addresses(facts, &ports);
    let mut projects: Vec<RemoteProject> = groups
        .iter()
        .map(|(id, group)| {
            let mut containers: Vec<ContainerInfo> = group
                .containers
                .iter()
                .map(|index| container(&facts.containers[*index]))
                .collect();
            containers.sort_by(|a, b| a.name.cmp(&b.name));
            let troubled = containers.iter().any(|container| {
                matches!(
                    container.state,
                    ContainerState::Failed | ContainerState::Unhealthy
                )
            });
            let processes: Vec<RemoteProcess> = group
                .processes
                .iter()
                .map(|pid| {
                    let process = &facts.processes[pid];
                    RemoteProcess {
                        pid: *pid,
                        name: process.name.clone(),
                        service: process.service.clone(),
                        memory_bytes: process.memory_bytes,
                        cpu_percent: None,
                    }
                })
                .collect();
            let of_project = |project: &Option<String>| project.as_ref() == Some(id);
            let mut own_ports: Vec<u16> = ports
                .iter()
                .filter(|port| of_project(&port.project_id))
                .map(|port| port.port)
                .collect();
            own_ports.dedup();
            RemoteProject {
                id: id.clone(),
                name: group.name.clone(),
                detected_name: group.name.clone(),
                favorite: false,
                root_path: group.root.as_deref().map(clean),
                status: if troubled {
                    RuntimeStatus::Partial
                } else {
                    RuntimeStatus::Running
                },
                ports: own_ports,
                url: addresses
                    .iter()
                    .find(|a| of_project(&a.project_id) && a.listening == Some(true))
                    .map(|address| address.url.clone()),
                memory_bytes: processes.iter().map(|process| process.memory_bytes).sum(),
                processes,
                containers,
                units: Vec::new(),
                cpu_percent: None,
                controls: Controls::default(),
                primary_command: None,
                launch_profiles: Vec::new(),
            }
        })
        .collect();
    projects.sort_by_cached_key(|project| project.name.to_lowercase());

    let mut notes = facts.notes.clone();
    if ports.iter().any(|port| port.owner.is_none()) {
        notes.push(
            "Some ports belong to other users of the server, so their owners aren't visible."
                .into(),
        );
    }
    RemoteSnapshot {
        remote_id,
        host_name: facts.host_name.clone(),
        capabilities: HostCapabilities::default(),
        projects,
        units: Vec::new(),
        ports,
        addresses,
        tunnels: Vec::new(),
        cloudflared: TunnelTool::default(),
        tailscale: TunnelTool::default(),
        notes,
        checked_at,
    }
}

#[cfg(test)]
mod tests {
    use super::super::probe::tests::{recorded, MARK};
    use super::super::probe::{self, Socket};
    use super::super::script::Sections;
    use super::*;
    use crate::services::remote::containers::Compose;

    fn read(output: &str) -> RemoteSnapshot {
        snapshot(1, &probe::parse(&Sections::parse(output, MARK)).unwrap(), 5)
    }

    fn project<'a>(snapshot: &'a RemoteSnapshot, name: &str) -> &'a RemoteProject {
        let found = snapshot.projects.iter().find(|p| p.name == name);
        found.unwrap_or_else(|| panic!("{name}: {:#?}", snapshot.projects))
    }

    fn running(pid: u32, name: &str, folder: &str) -> (u32, Process) {
        let process = Process {
            name: name.into(),
            memory_bytes: 1024,
            folder: Some(folder.into()),
            ..Process::default()
        };
        (pid, process)
    }

    fn compose_container(name: &str, state: ContainerState, folder: &str) -> Container {
        Container {
            id: format!("id-{name}"),
            name: format!("shop-{name}-1"),
            image: "x".into(),
            state,
            status: "Up".into(),
            ports: vec![],
            compose: Some(Compose {
                project: "shop".into(),
                service: name.into(),
                folder: Some(folder.into()),
            }),
        }
    }

    fn facts(processes: Vec<(u32, Process)>) -> Facts {
        Facts {
            homes: HashSet::from(["/home/dev".to_string(), "/root".to_string()]),
            processes: processes.into_iter().collect(),
            sockets: Some(vec![]),
            ..Facts::default()
        }
    }

    fn names(facts: &Facts) -> Vec<String> {
        let snapshot = snapshot(1, facts, 0);
        snapshot.projects.into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn a_recorded_server_from_folders_to_addresses() {
        let snapshot = read(&recorded());
        let all: Vec<&str> = snapshot.projects.iter().map(|p| p.name.as_str()).collect();
        // The shell and the container's watcher in `projects/tool` don't make it a project.
        assert_eq!(all, ["my shop", "Notes", "tf"]);

        let notes = project(&snapshot, "Notes");
        assert_eq!(notes.ports, [18780]);
        assert_eq!(
            notes.url.as_deref(),
            Some("https://home-server.tail1234.ts.net/")
        );
        assert_eq!(notes.processes[0].service.as_deref(), Some("notes.service"));
        let shop = project(&snapshot, "my shop");
        assert_eq!(shop.root_path.as_deref(), Some("/home/dev/my shop"));
        assert_eq!((&shop.ports[..], &shop.url), (&[3000][..], &None));
        let tf = project(&snapshot, "tf");
        assert_eq!(tf.containers[0].name, "server");
        assert!(
            tf.processes.is_empty(),
            "what is in a container stays there"
        );

        let owners: Vec<(u16, Option<&str>)> = snapshot
            .ports
            .iter()
            .map(|p| (p.port, p.owner.as_deref()))
            .collect();
        assert_eq!(
            owners,
            [
                (22, None),
                (443, Some("Tailscale")),
                (3000, Some("node")),
                (18780, Some("python3"))
            ]
        );
        assert_eq!(snapshot.ports[0].addresses, ["0.0.0.0", "::"]);
        let listening: Vec<_> = snapshot.addresses.iter().map(|a| a.listening).collect();
        assert_eq!(listening, [Some(true), Some(false)]);
        assert_eq!(snapshot.addresses[1].project_id, None);
        assert_eq!(snapshot.notes.len(), 1, "hidden owners");
    }

    #[test]
    fn a_folder_without_a_marker_needs_something_that_serves() {
        let mut facts = facts(vec![
            running(1, "python3", "/srv/listens"),
            running(2, "python3", "/srv/idle"),
            running(3, "myapp", "/srv/unit"),
            running(4, "myapp", "/home/dev"),
            running(5, "postgres", "/var/lib/postgresql/17/main"),
            running(6, "node", "/home/dev/.cache/tool"),
            running(7, "node", "/"),
        ]);
        for pid in 3..=7 {
            facts.processes.get_mut(&pid).unwrap().service = Some("x.service".into());
        }
        facts.sockets = Some(vec![Socket {
            address: "127.0.0.1".into(),
            port: 80,
            owners: vec![(1, "python3".into())],
        }]);
        assert_eq!(names(&facts), ["Listens", "Unit"]);
    }

    #[test]
    fn shells_and_tools_in_a_project_folder_are_not_the_project() {
        let mut facts = facts(vec![
            running(1, "bash", "/srv/a"),
            running(2, "tmux: server", "/srv/a"),
            running(3, "claude", "/srv/a"),
            running(4, "conmon", "/srv/a"),
            running(5, "pasta.avx2", "/srv/a"),
        ]);
        facts.roots = HashMap::from([("/srv/a".into(), "/srv/a".into())]);
        assert!(names(&facts).is_empty());
        facts.processes.get_mut(&1).unwrap().service = Some("run.service".into());
        assert_eq!(names(&facts), ["A"], "a service written as a shell script");
    }

    #[test]
    fn a_home_folder_under_git_is_no_project() {
        let mut facts = facts(vec![running(1, "node", "/home/dev/x")]);
        facts.roots = HashMap::from([("/home/dev/x".into(), "/home/dev".into())]);
        assert!(names(&facts).is_empty());
    }

    #[test]
    fn compose_projects_join_the_folder_they_are_in() {
        let mut facts = facts(vec![running(1, "node", "/srv/shop")]);
        facts.roots = HashMap::from([("/srv/shop".into(), "/srv/shop".into())]);
        facts.containers = vec![
            compose_container("db", ContainerState::Running, "/srv/shop/deploy"),
            compose_container("old", ContainerState::Running, "/srv/shop-old"),
        ];
        let snapshot = snapshot(1, &facts, 0);
        assert_eq!(snapshot.projects.len(), 2);
        let shop = project(&snapshot, "Shop");
        assert_eq!((shop.processes.len(), shop.containers.len()), (1, 1));
    }

    #[test]
    fn containers_decide_whether_a_group_is_listed_and_well() {
        use ContainerState::{Failed, Finished, Idle, Running, Unhealthy};
        for (states, expected) in [
            (vec![Running, Finished], Some(RuntimeStatus::Running)),
            (vec![Running, Idle], Some(RuntimeStatus::Running)),
            (vec![Running, Failed], Some(RuntimeStatus::Partial)),
            (vec![Unhealthy], Some(RuntimeStatus::Partial)),
            (vec![Failed, Finished], None),
        ] {
            let mut facts = facts(vec![]);
            facts.containers = states
                .iter()
                .enumerate()
                .map(|(i, state)| compose_container(&i.to_string(), *state, "/srv/shop"))
                .collect();
            let snapshot = snapshot(1, &facts, 0);
            let status = snapshot.projects.first().map(|p| p.status);
            assert_eq!(status, expected, "{states:?}");
        }
    }

    #[test]
    fn a_published_port_belongs_to_its_container_whoever_holds_it() {
        let mut facts = facts(vec![]);
        let mut db = compose_container("db", ContainerState::Running, "/srv/shop");
        db.ports = vec![5432];
        facts.containers = vec![db];
        for owners in [vec![], vec![(9, "docker-proxy".to_string())]] {
            facts.sockets = Some(vec![Socket {
                address: "0.0.0.0".into(),
                port: 5432,
                owners,
            }]);
            let snapshot = snapshot(1, &facts, 0);
            assert_eq!(snapshot.ports[0].owner.as_deref(), Some("shop-db-1"));
            assert_eq!(snapshot.projects[0].ports, [5432]);
        }
        // Host networking: the process listens itself, from inside the container.
        let (pid, mut process) = running(9, "postgres", "/");
        process.place = Place::Container("id-db".into());
        facts.processes.insert(pid, process);
        facts.containers[0].ports.clear();
        facts.sockets.as_mut().unwrap()[0].owners = vec![(9, "postgres".into())];
        assert_eq!(snapshot(1, &facts, 0).projects[0].ports, [5432]);
    }

    #[test]
    fn a_stopped_container_does_not_take_a_port() {
        let mut facts = facts(vec![]);
        let mut db = compose_container("db", ContainerState::Failed, "/srv/shop");
        db.ports = vec![5432];
        let web = compose_container("web", ContainerState::Running, "/srv/shop");
        facts.containers = vec![db, web];
        facts.sockets = Some(vec![Socket {
            address: "127.0.0.1".into(),
            port: 5432,
            owners: vec![],
        }]);
        assert_eq!(snapshot(1, &facts, 0).ports[0].owner, None);
    }

    #[test]
    fn a_program_that_listens_on_both_families_is_found_behind_an_address() {
        let both = recorded().replace("127.0.0.1:18780 0", "[::ffff:127.0.0.1]:18780 0");
        assert_eq!(read(&both).addresses[0].listening, Some(true));
    }

    #[test]
    fn whether_an_address_works_is_unknown_without_ports() {
        let hidden = recorded().replace("@@ld-1f ports-exit 0", "@@ld-1f ports-exit 1");
        let snapshot = read(&hidden);
        assert!(snapshot.addresses.iter().all(|a| a.listening.is_none()));
        assert!(snapshot.ports.is_empty());
    }

    #[test]
    fn listening_only_on_another_interface_is_not_behind_a_loopback_address() {
        let elsewhere = recorded().replace("127.0.0.1:18780 0", "192.168.1.5:18780 0");
        assert_eq!(read(&elsewhere).addresses[0].listening, Some(false));
    }
}
