//! From what the script printed to what the page shows. The rules are in "What belongs to a project"
//! of the remotes design.

use super::containers::{Compose, Container};
use super::probe::{clean, Facts, Place, Process, Socket};
use super::sharing;
use super::units::{unit_prefix, Unit};
use super::usage::Usage;
use crate::engine::project_detector::{HOME_CACHES, SYSTEM_LOCATIONS};
use crate::engine::stack_detector::humanize_name;
use crate::engine::tooling::{is_shell_name, is_tooling_name};
use crate::models::{
    Availability, ContainerInfo, ContainerState, Controls, RemoteAddress, RemoteId, RemotePort,
    RemoteProcess, RemoteProject, RemoteSnapshot, RuntimeStatus, ServiceUnit, UnitScope, UnitState,
};
use crate::persistence::RememberedProject;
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
/// Their ports are those of the containers.
const ENGINES: &[&str] = &["containerd.service", "docker.service", "podman.service"];
/// Of the units LocalDeck starts.
const OWN_PREFIX: &str = "localdeck-";
const TEMPORARY: &[&str] = &["/tmp", "/var/tmp", "/run", "/proc", "/sys", "/dev"];

#[derive(Default)]
struct Group {
    name: String,
    root: Option<String>,
    processes: BTreeSet<u32>,
    /// Indices into `Facts::containers`.
    containers: Vec<usize>,
    /// Indices into `Facts::units`.
    units: BTreeSet<usize>,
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

/// The folder as the server gave it, unless a control character keeps it from being sent as one line.
fn raw_root(root: &str) -> Option<&str> {
    (!root.chars().any(char::is_control)).then_some(root)
}

/// The folder of a unit's project. Goes by where the unit itself runs, never by what runs inside it:
/// a terminal server has other projects in its control group.
fn unit_folder<'a>(facts: &'a Facts, unit: &'a Unit) -> Option<&'a str> {
    let main = || facts.processes.get(&unit.main_pid)?.folder.as_ref();
    let folder = unit.folder.as_ref().or_else(main)?;
    let fits = |folder: &&String| can_hold_a_project(folder, &facts.homes);
    let root = facts.roots.get(folder).filter(fits);
    root.or(Some(folder).filter(fits)).map(String::as_str)
}

fn compose_id(compose: &Compose) -> String {
    let folder = compose.folder.as_deref().unwrap_or_default();
    format!("compose:{}:{folder}", compose.project)
}

/// The unit that runs a container. Compose writes a name into every container, which says nothing
/// until there is such a unit.
fn unit_of_container(facts: &Facts, container: &Container) -> Option<usize> {
    let name = container.unit.as_ref()?;
    let scope = match facts.account.is_root() {
        true => UnitScope::System,
        false => UnitScope::User,
    };
    facts.units.iter().position(|unit| {
        unit.scope == scope
            && unit.name == *name
            // A container that is up without its service was started by someone else.
            && (unit.runs() || !container.is_alive())
    })
}

struct Groups {
    /// By project id.
    of: BTreeMap<String, Group>,
    /// The project of each unit that has one, by index into `Facts::units`.
    units: HashMap<usize, String>,
    /// The unit that runs a container, by index into `Facts::containers`.
    managers: HashMap<usize, usize>,
}

impl Groups {
    fn in_folder(&mut self, root: &str) -> (String, &mut Group) {
        let id = format!("dir:{root}");
        let group = self.of.entry(id.clone()).or_insert_with(|| Group {
            name: folder_name(root),
            root: Some(root.to_string()),
            ..Group::default()
        });
        (id, group)
    }
}

fn groups(facts: &Facts, known: &[RememberedProject]) -> Groups {
    let mut groups = Groups {
        of: BTreeMap::new(),
        units: HashMap::new(),
        managers: HashMap::new(),
    };
    // LocalDeck's own units carry their project in their name.
    for (index, unit) in facts.units.iter().enumerate() {
        let own = known.iter().find(|project| {
            unit.scope == UnitScope::User && unit.name.starts_with(&unit_prefix(&project.id))
        });
        if let Some(project) = own {
            groups.units.insert(index, project.id.clone());
            groups
                .of
                .entry(project.id.clone())
                .or_insert_with(|| Group {
                    name: project.name.clone(),
                    root: project.root_path.clone(),
                    ..Group::default()
                });
        } else if !unit.is_job && (unit.runs() || unit.is_set_up_by_hand(&facts.account.home)) {
            if let Some(root) = unit_folder(facts, unit) {
                let (id, _) = groups.in_folder(root);
                groups.units.insert(index, id);
            }
        }
    }

    let by_id: HashMap<String, usize> = (facts.units.iter().enumerate())
        .map(|(index, unit)| (unit.id(), index))
        .collect();
    let listening: HashSet<u32> = facts
        .sockets
        .iter()
        .flatten()
        .flat_map(|socket| socket.owners.iter().map(|(pid, _)| *pid))
        .collect();
    for (pid, process) in &facts.processes {
        let unit = process.unit.as_ref().and_then(|id| by_id.get(id));
        let of_unit = unit.and_then(|index| Some((index, groups.units.get(index)?.clone())));
        let own = |index: &usize| facts.units[*index].name.starts_with(OWN_PREFIX);
        let id = match (project_folder(facts, *pid, process, &listening), of_unit) {
            (_, Some((index, id))) if own(index) => id,
            (Some(root), _) => groups.in_folder(root).0,
            // What a unit runs elsewhere, or where the account can't look, is still its project's.
            (None, Some((_, id))) if runs_for_a_project(process) => id,
            _ => continue,
        };
        if let Some(group) = groups.of.get_mut(&id) {
            group.processes.insert(*pid);
        }
    }

    // A folder that had a project keeps it, so that Compose in it doesn't change its project with
    // every process that comes and goes.
    let remembered = known.iter().filter(|p| p.id.starts_with("dir:"));
    let remembered = remembered.filter_map(|project| project.root_path.as_ref());
    let roots: BTreeSet<String> = (groups.of.values())
        .filter_map(|group| group.root.as_ref())
        .chain(remembered.filter(|root| facts.present.contains(*root)))
        .cloned()
        .collect();
    for (index, container) in facts.containers.iter().enumerate() {
        let manager = unit_of_container(facts, container);
        if let Some(unit) = manager {
            groups.managers.insert(index, unit);
        }
        let of_manager = manager.and_then(|unit| groups.units.get(&unit).cloned());
        let id = match (&container.compose, of_manager) {
            (_, Some(id)) => id,
            (Some(compose), None) => {
                // The innermost one, if projects lie in each other.
                let around = compose.folder.as_ref().and_then(|folder| {
                    let around = roots.iter().filter(|root| inside(folder, root));
                    around.max_by_key(|root| root.len())
                });
                match around {
                    Some(root) => groups.in_folder(root).0,
                    None => {
                        let id = compose_id(compose);
                        groups.of.entry(id.clone()).or_insert_with(|| Group {
                            name: compose.project.clone(),
                            root: compose.folder.clone(),
                            ..Group::default()
                        });
                        id
                    }
                }
            }
            (None, None) => {
                let id = format!("container:{}", container.name);
                groups.of.entry(id.clone()).or_insert_with(|| Group {
                    name: container.name.clone(),
                    ..Group::default()
                });
                id
            }
        };
        if let Some(unit) = manager {
            groups.units.entry(unit).or_insert_with(|| id.clone());
        }
        if let Some(group) = groups.of.get_mut(&id) {
            group.containers.push(index);
        }
    }

    // A job belongs to a project that is there anyway; by itself it is none.
    for (index, unit) in facts.units.iter().enumerate() {
        if unit.is_job && !groups.units.contains_key(&index) {
            let id = unit_folder(facts, unit).map(|root| format!("dir:{root}"));
            if let Some(id) = id.filter(|id| groups.of.contains_key(id)) {
                groups.units.insert(index, id);
            }
        }
    }
    for (index, id) in &groups.units {
        let unit = &facts.units[*index];
        // Otherwise starting the project would run the job now.
        if let Some(group) = groups
            .of
            .get_mut(id)
            .filter(|_| !unit.is_job || unit.runs())
        {
            group.units.insert(*index);
        }
    }

    for project in known {
        let root = project.root_path.as_ref();
        let Some(root) = root.filter(|root| facts.present.contains(*root)) else {
            continue;
        };
        // Its containers are in the project around them by now.
        let elsewhere = facts.containers.iter().filter_map(|c| c.compose.as_ref());
        let is_elsewhere = elsewhere.into_iter().any(|c| compose_id(c) == project.id);
        if !is_elsewhere {
            groups
                .of
                .entry(project.id.clone())
                .or_insert_with(|| Group {
                    name: project.name.clone(),
                    root: Some(root.clone()),
                    ..Group::default()
                });
        }
    }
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

fn ports(facts: &Facts, groups: &Groups) -> Vec<RemotePort> {
    let mut by_pid: HashMap<u32, &String> = HashMap::new();
    let mut by_container: HashMap<&str, (&Container, &String)> = HashMap::new();
    let mut by_published: HashMap<u16, (&Container, &String)> = HashMap::new();
    let by_unit: HashMap<String, &String> = (groups.units.iter())
        .map(|(index, id)| (facts.units[*index].id(), id))
        .collect();
    for (id, group) in &groups.of {
        by_pid.extend(group.processes.iter().map(|pid| (*pid, id)));
        for container in group
            .containers
            .iter()
            .map(|index| &facts.containers[*index])
        {
            by_container.insert(&container.id, (container, id));
            // A stopped one still names the ports it would like to have.
            if container.is_up() {
                by_published.extend(container.ports.iter().map(|port| (*port, (container, id))));
            }
        }
    }
    let owner = |socket: &Socket| {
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
        if let Place::Container(id) = &socket.home.place {
            if let Some((container, project)) = by_container.get(id.as_str()) {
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
            // The process is hidden, but not the service it belongs to.
            None => socket.home.service.clone(),
        };
        let unit = socket.home.unit.as_ref();
        let project = unit.and_then(|unit| by_unit.get(unit));
        Owner {
            name,
            project: project.map(|id| id.to_string()),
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

/// Adds up what can be seen; `None` when nothing can.
fn sum_memory<'a>(processes: impl Iterator<Item = &'a Process>) -> Option<u64> {
    processes
        .map(|process| process.memory_bytes)
        .reduce(u64::saturating_add)
}

fn sum_cpu(percents: impl Iterator<Item = Option<f32>>) -> Option<f32> {
    percents.flatten().reduce(|all, one| all + one)
}

/// What a snapshot is made of, with the answers that several parts of it need.
struct Scene<'a> {
    facts: &'a Facts,
    usage: &'a Usage,
    groups: &'a Groups,
    /// By container id.
    inside: HashMap<&'a str, Vec<u32>>,
    /// The same order as `Facts::units`.
    units: Vec<ServiceUnit>,
}

impl<'a> Scene<'a> {
    fn new(facts: &'a Facts, usage: &'a Usage, groups: &'a Groups) -> Self {
        let mut inside: HashMap<&str, Vec<u32>> = HashMap::new();
        let mut of_unit: HashMap<&str, Vec<u32>> = HashMap::new();
        for (pid, process) in &facts.processes {
            if let Place::Container(id) = &process.place {
                inside.entry(id).or_default().push(*pid);
            }
            if let Some(unit) = &process.unit {
                of_unit.entry(unit).or_default().push(*pid);
            }
        }
        let units = facts.units.iter().enumerate().map(|(index, unit)| {
            let id = unit.id();
            let pids = || of_unit.get(id.as_str()).into_iter().flatten();
            let counted = usage.units.get(&id).copied();
            let cpu =
                counted.or_else(|| sum_cpu(pids().map(|pid| usage.processes.get(pid).copied())));
            let memory = unit
                .memory_bytes
                .or_else(|| sum_memory(pids().filter_map(|pid| facts.processes.get(pid))));
            unit.info(
                groups.units.get(&index).cloned(),
                unit.controls(&facts.capabilities, &facts.system_log),
                cpu.filter(|_| unit.runs()),
                memory.filter(|_| unit.runs()),
            )
        });
        Self {
            units: units.collect(),
            facts,
            usage,
            groups,
            inside,
        }
    }

    fn container(&self, index: usize) -> ContainerInfo {
        let container = &self.facts.containers[index];
        let service = container.compose.as_ref().map(|compose| &compose.service);
        let service = service.filter(|service| !service.is_empty());
        let pids = || self.inside.get(container.id.as_str()).into_iter().flatten();
        let manager = self.groups.managers.get(&index);
        ContainerInfo {
            id: container.target(),
            engine: container.engine,
            name: service.unwrap_or(&container.name).clone(),
            image: container.image.clone(),
            state: container.state,
            status: container.status.clone(),
            ports: container.ports.clone(),
            cpu_percent: sum_cpu(pids().map(|pid| self.usage.processes.get(pid).copied())),
            memory_bytes: sum_memory(pids().filter_map(|pid| self.facts.processes.get(pid))),
            controls: container.controls(manager.map(|unit| self.facts.units[*unit].name.as_str())),
        }
    }

    /// Why a process of a project can't be stopped with it; `None` when it can.
    fn in_the_way(&self, group: &Group, process: &Process) -> Option<String> {
        let name = &process.name;
        let Some(service) = &process.service else {
            return Some(format!(
                "{name} was started by hand. Stop it where it was started."
            ));
        };
        let of_unit =
            |index: &&usize| Some(self.units[**index].id.as_str()) == process.unit.as_deref();
        if group.units.iter().any(|index| of_unit(&index)) {
            // What the unit allows is asked for all units.
            return None;
        }
        Some(if process.unit.is_none() {
            format!("{name} belongs to another user of the server.")
        } else {
            format!("{name} was started inside {service}, which isn't only for this project. Stop it where it was started.")
        })
    }

    fn controls(
        &self,
        group: &Group,
        project: &RemoteProject,
        known: Option<&RememberedProject>,
    ) -> Controls {
        let runs = project.status != RuntimeStatus::Stopped;
        let parts = || {
            let containers = project.containers.iter().map(|c| &c.controls);
            containers.chain(project.units.iter().map(|unit| &unit.controls))
        };
        // All that runs has to be stoppable, in the same way.
        let end = |by: fn(&Controls) -> &Availability| {
            if !runs {
                return Availability::no("It isn't running.");
            }
            let processes = group.processes.iter().map(|pid| &self.facts.processes[pid]);
            let by_hand = processes
                .filter_map(|process| self.in_the_way(group, process))
                .next();
            if let Some(reason) = by_hand {
                return Availability::no(reason);
            }
            let units = group
                .units
                .iter()
                .map(|index| (&self.facts.units[*index], &self.units[*index]));
            let mut refusals = units
                .filter(|(unit, _)| unit.runs())
                .map(|(_, shown)| by(&shown.controls))
                .filter(|right| !right.available);
            refusals.next().cloned().unwrap_or_else(Availability::yes)
        };
        let has_command = project.primary_command.is_some() || !project.launch_profiles.is_empty();
        let start = if parts().any(|part| part.start.available)
            && project.status != RuntimeStatus::Running
        {
            Availability::yes()
        } else if runs {
            Availability::no("It is running already.")
        } else if has_command {
            self.facts.capabilities.start_commands.clone()
        } else {
            let refusal = project
                .units
                .first()
                .map(|unit| unit.controls.start.clone());
            refusal.unwrap_or_else(|| {
                Availability::no(
                    "LocalDeck doesn't know how to start it yet. Choose a command first.",
                )
            })
        };
        // The units of an earlier start are gone, but not what they said.
        let journal = &self.facts.capabilities.journal;
        let was_started = known.is_some_and(|known| known.last_start.is_some());
        let logs = if parts().any(|part| part.logs.available) {
            Availability::yes()
        } else if was_started {
            journal.clone()
        } else {
            let refusal = project.units.first().map(|unit| unit.controls.logs.clone());
            refusal.unwrap_or_else(|| {
                Availability::no("Only containers and services have a log that LocalDeck can read.")
            })
        };
        Controls {
            start,
            stop: end(|controls| &controls.stop),
            restart: end(|controls| &controls.restart),
            force_stop: end(|controls| &controls.force_stop),
            logs,
        }
    }

    fn project(
        &self,
        id: &str,
        group: &Group,
        known: Option<&RememberedProject>,
        ports: &[RemotePort],
        addresses: &[RemoteAddress],
    ) -> RemoteProject {
        let mut containers: Vec<ContainerInfo> = group
            .containers
            .iter()
            .map(|index| self.container(*index))
            .collect();
        containers.sort_by(|a, b| a.name.cmp(&b.name));
        let mut units: Vec<ServiceUnit> = group
            .units
            .iter()
            .map(|index| self.units[*index].clone())
            .collect();
        units.sort_by(|a, b| a.name.cmp(&b.name));
        let processes: Vec<RemoteProcess> = group
            .processes
            .iter()
            .map(|pid| {
                let process = &self.facts.processes[pid];
                RemoteProcess {
                    pid: *pid,
                    name: process.name.clone(),
                    service: process.service.clone(),
                    memory_bytes: process.memory_bytes,
                    cpu_percent: self.usage.processes.get(pid).copied(),
                }
            })
            .collect();

        let alive = |index: &usize| self.facts.containers[*index].is_alive();
        let up = |index: &usize| self.facts.units[*index].runs();
        let runs = !processes.is_empty()
            || group.containers.iter().any(alive)
            || group.units.iter().any(up);
        let troubled = containers.iter().any(|container| {
            matches!(
                container.state,
                ContainerState::Failed | ContainerState::Unhealthy
            )
        }) || units.iter().any(|unit| unit.state == UnitState::Failed);
        let status = match (runs, troubled) {
            (false, _) => RuntimeStatus::Stopped,
            (true, true) => RuntimeStatus::Partial,
            (true, false) => RuntimeStatus::Running,
        };

        let of_project = |project: &Option<String>| project.as_deref() == Some(id);
        let mut own_ports: Vec<u16> = ports
            .iter()
            .filter(|port| of_project(&port.project_id))
            .map(|port| port.port)
            .collect();
        own_ports.dedup();
        let memory = processes.iter().map(|process| process.memory_bytes);
        let memory = memory.chain(containers.iter().filter_map(|c| c.memory_bytes));
        let cpu = processes.iter().map(|process| process.cpu_percent);
        let display_name = known.and_then(|known| known.display_name.clone());
        let mut project = RemoteProject {
            id: id.to_string(),
            name: display_name.unwrap_or_else(|| group.name.clone()),
            detected_name: group.name.clone(),
            favorite: known.is_some_and(|known| known.favorite),
            root_path: group.root.as_deref().and_then(raw_root).map(str::to_string),
            status,
            ports: own_ports,
            url: addresses
                .iter()
                .find(|a| of_project(&a.project_id) && a.listening == Some(true))
                .map(|address| address.url.clone()),
            memory_bytes: memory.fold(0, u64::saturating_add),
            cpu_percent: sum_cpu(cpu.chain(containers.iter().map(|c| c.cpu_percent))),
            processes,
            containers,
            units,
            controls: Controls::default(),
            primary_command: known.and_then(|known| known.primary_command.clone()),
            launch_profiles: known
                .map(|known| known.launch_profiles.clone())
                .unwrap_or_default(),
        };
        project.controls = self.controls(group, &project, known);
        project
    }

    /// The units of a project, set up by someone, or holding a port.
    fn serving(&self) -> HashSet<&str> {
        let mut serving: HashSet<&str> = HashSet::new();
        for socket in self.facts.sockets.iter().flatten() {
            let of_owner =
                |(pid, _): &(u32, String)| self.facts.processes.get(pid)?.unit.as_deref();
            serving.extend(socket.owners.iter().filter_map(of_owner));
            serving.extend(socket.home.unit.as_deref());
        }
        serving
    }

    /// Those worth showing by themselves: of a project, set up by someone, or holding a port.
    fn shown_units(&self) -> Vec<ServiceUnit> {
        let serving = self.serving();
        let home = &self.facts.account.home;
        let mut units: Vec<ServiceUnit> = self
            .facts
            .units
            .iter()
            .zip(&self.units)
            .filter(|(unit, shown)| {
                shown.project_id.is_some()
                    || unit.is_set_up_by_hand(home)
                    || (serving.contains(shown.id.as_str())
                        && !ENGINES.contains(&unit.name.as_str()))
            })
            .map(|(_, shown)| shown.clone())
            .collect();
        units.sort_by(|a, b| a.id.cmp(&b.id));
        units
    }
}

/// The units and containers of this machine, with their controls. No projects are remembered here.
pub(super) fn local(facts: &Facts, usage: &Usage) -> (Vec<ServiceUnit>, Vec<ContainerInfo>) {
    let groups = groups(facts, &[]);
    let scene = Scene::new(facts, usage, &groups);
    let serving = scene.serving();
    let home = &facts.account.home;
    let mut units: Vec<ServiceUnit> = facts
        .units
        .iter()
        .zip(&scene.units)
        .filter(|(unit, shown)| {
            unit.is_set_up_by_hand(home)
                || (serving.contains(shown.id.as_str()) && !ENGINES.contains(&unit.name.as_str()))
        })
        .map(|(_, shown)| ServiceUnit {
            project_id: None,
            ..shown.clone()
        })
        .collect();
    units.sort_by(|a, b| a.id.cmp(&b.id));
    let mut containers: Vec<ContainerInfo> = (0..facts.containers.len())
        .map(|index| scene.container(index))
        .collect();
    containers.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    (units, containers)
}

/// `known` are the projects that were seen on this remote before.
pub fn snapshot(
    remote_id: RemoteId,
    facts: &Facts,
    known: &[RememberedProject],
    usage: &Usage,
    checked_at: i64,
) -> RemoteSnapshot {
    let groups = groups(facts, known);
    let ports = ports(facts, &groups);
    let addresses = addresses(facts, &ports);
    let scene = Scene::new(facts, usage, &groups);
    let known: HashMap<&str, &RememberedProject> = known
        .iter()
        .map(|known| (known.id.as_str(), known))
        .collect();
    let mut projects: Vec<RemoteProject> = groups
        .of
        .iter()
        .map(|(id, group)| {
            let known = known.get(id.as_str()).copied();
            scene.project(id, group, known, &ports, &addresses)
        })
        .collect();
    projects.sort_by_cached_key(|project| {
        let stopped = project.status == RuntimeStatus::Stopped;
        (!project.favorite, stopped, project.name.to_lowercase())
    });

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
        capabilities: facts.capabilities.clone(),
        projects,
        units: scene.shown_units(),
        tunnels: sharing::tunnels(facts, remote_id, checked_at),
        cloudflared: facts.cloudflared.clone(),
        tailscale: facts.tailscale.clone(),
        ports,
        addresses,
        notes,
        checked_at,
    }
}

#[cfg(test)]
mod tests {
    use super::super::probe::tests::{recorded, MARK};
    use super::super::probe::{self, Home};
    use super::super::script::Sections;
    use super::*;
    use crate::models::ContainerEngine;

    fn read(output: &str) -> RemoteSnapshot {
        look(&probe::parse(&Sections::parse(output, MARK)).unwrap())
    }

    fn look(facts: &Facts) -> RemoteSnapshot {
        snapshot(1, facts, &[], &Usage::default(), 5)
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
            engine: ContainerEngine::Docker,
            unit: None,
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
        let snapshot = look(facts);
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
                (22, Some("ssh.service")),
                (443, Some("Tailscale")),
                (3000, Some("node")),
                (18780, Some("python3"))
            ]
        );
        assert_eq!(snapshot.ports[0].addresses, ["0.0.0.0", "::"]);
        let listening: Vec<_> = snapshot.addresses.iter().map(|a| a.listening).collect();
        assert_eq!(listening, [Some(true), Some(false)]);
        assert_eq!(snapshot.addresses[1].project_id, None);
        assert!(snapshot.notes.is_empty(), "{:?}", snapshot.notes);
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
            home: Home::default(),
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
        let snapshot = look(&facts);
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
            (vec![Failed, Finished], Some(RuntimeStatus::Stopped)),
        ] {
            let mut facts = facts(vec![]);
            facts.containers = states
                .iter()
                .enumerate()
                .map(|(i, state)| compose_container(&i.to_string(), *state, "/srv/shop"))
                .collect();
            let snapshot = look(&facts);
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
                home: Home::default(),
            }]);
            let snapshot = look(&facts);
            assert_eq!(snapshot.ports[0].owner.as_deref(), Some("shop-db-1"));
            assert_eq!(snapshot.projects[0].ports, [5432]);
        }
        // Host networking: the process listens itself, from inside the container.
        let (pid, mut process) = running(9, "postgres", "/");
        process.place = Place::Container("id-db".into());
        facts.processes.insert(pid, process);
        facts.containers[0].ports.clear();
        facts.sockets.as_mut().unwrap()[0].owners = vec![(9, "postgres".into())];
        assert_eq!(look(&facts).projects[0].ports, [5432]);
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
            home: Home::default(),
        }]);
        assert_eq!(look(&facts).ports[0].owner, None);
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
    fn a_root_path_is_kept_as_the_server_gave_it() {
        let root = format!("/srv/{}/web shop ", "a".repeat(320));
        let mut facts = facts(vec![running(1, "node", &root)]);
        facts.roots = HashMap::from([(root.clone(), root.clone())]);
        let snapshot = look(&facts);
        let project = &snapshot.projects[0];
        assert_eq!(project.id, format!("dir:{root}"));
        assert_eq!(project.root_path.as_deref(), Some(root.as_str()));
        assert!(root.len() > 300 && root.ends_with(' '), "{root}");
    }

    #[test]
    fn a_root_path_with_a_control_character_is_not_used() {
        let root = "/srv/bad\x1bpath";
        let mut facts = facts(vec![running(1, "node", root)]);
        facts.roots = HashMap::from([(root.to_string(), root.to_string())]);
        let snapshot = look(&facts);
        assert_eq!(snapshot.projects[0].root_path, None);
    }

    #[test]
    fn listening_only_on_another_interface_is_not_behind_a_loopback_address() {
        let elsewhere = recorded().replace("127.0.0.1:18780 0", "192.168.1.5:18780 0");
        assert_eq!(read(&elsewhere).addresses[0].listening, Some(false));
    }
}
