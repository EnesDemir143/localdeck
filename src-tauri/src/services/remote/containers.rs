//! Containers as `docker ps` and `podman ps` print them.

use super::probe::clean;
use crate::models::{Availability, ContainerEngine, ContainerState, Controls};
use std::collections::BTreeSet;

/// More than anyone publishes one by one; a server could claim any number.
const MAX_PORTS: usize = 1_024;
const MAX_RANGES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    pub engine: ContainerEngine,
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: ContainerState,
    pub status: String,
    /// Published on the server, ascending.
    pub ports: Vec<u16>,
    pub compose: Option<Compose>,
    /// The service Podman says it is started by. Compose names one that often isn't there.
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compose {
    pub project: String,
    pub service: String,
    /// Where the Compose file is.
    pub folder: Option<String>,
}

/// One line of the format in `probe.sh`.
pub fn parse(engine: ContainerEngine, line: &str) -> Option<Container> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [id, name, image, state, status, ports, project, service, folder, ref unit @ ..] =
        fields[..]
    else {
        return None;
    };
    if id.is_empty() || name.is_empty() {
        return None;
    }
    // Labels can hold anything, so they come as JSON texts.
    let label = |text: &str| serde_json::from_str::<String>(text).unwrap_or_default();
    let (project, service, folder) = (label(project), label(service), label(folder));
    let unit = unit.first().map(|unit| clean(&label(unit)));
    Some(Container {
        engine,
        id: clean(id),
        name: clean(name),
        image: clean(image),
        state: container_state(state, status),
        status: clean(status),
        ports: published(ports),
        compose: (!project.is_empty()).then(|| Compose {
            project: clean(&project),
            service: clean(&service),
            folder: folder.starts_with('/').then(|| clean(&folder)),
        }),
        unit: unit.filter(|unit| unit.ends_with(".service")),
    })
}

impl Container {
    /// What `ContainerInfo` and the actions call it.
    pub fn target(&self) -> String {
        let engine = match self.engine {
            ContainerEngine::Docker => "docker",
            ContainerEngine::Podman => "podman",
        };
        format!("{engine}:{}", self.id)
    }

    pub fn is_up(&self) -> bool {
        matches!(
            self.state,
            ContainerState::Running | ContainerState::Unhealthy
        )
    }

    /// Up, paused or about to start again: there is something to stop.
    pub fn is_alive(&self) -> bool {
        let status = self.status.to_ascii_lowercase();
        let signs = ["up ", "paused", "restarting", "stopping"];
        self.is_up() || signs.iter().any(|sign| status.starts_with(sign))
    }

    /// `unit` is the service that runs it. Stopping the container itself would only make the
    /// service start it again, or fail.
    pub fn controls(&self, unit: Option<&str>) -> Controls {
        let allowed = |now: bool, otherwise: &str| match unit {
            Some(unit) => {
                Availability::no(format!("{unit} runs it. Control that service instead."))
            }
            None if now => Availability::yes(),
            None => Availability::no(otherwise),
        };
        let alive = self.is_alive();
        let stop = allowed(alive, "It isn't running.");
        Controls {
            start: allowed(!alive, "It is running already."),
            restart: stop.clone(),
            force_stop: stop.clone(),
            stop,
            logs: Availability::yes(),
        }
    }
}

fn container_state(state: &str, status: &str) -> ContainerState {
    // Podman before 4.6 prints the status as the state.
    let state = match state {
        state if state.starts_with("Up ") => "running",
        state if state.starts_with("Exited ") => "exited",
        state => state,
    };
    match state {
        "running" if status.contains("(unhealthy)") => ContainerState::Unhealthy,
        "running" => ContainerState::Running,
        "exited" if status.starts_with("Exited (0)") => ContainerState::Finished,
        "exited" | "restarting" | "dead" => ContainerState::Failed,
        _ => ContainerState::Idle,
    }
}

/// `0.0.0.0:8080->80/tcp, [::]:8080->80/tcp, 0.0.0.0:9000-9002->9000-9002/tcp, 5432/tcp`
fn published(ports: &str) -> Vec<u16> {
    let mut all = BTreeSet::new();
    for entry in ports.split(',').map(str::trim).take(MAX_RANGES) {
        let Some((host, inside)) = entry.split_once("->") else {
            continue;
        };
        if inside.ends_with("/udp") {
            continue;
        }
        let range = host.rsplit(':').next().unwrap_or(host);
        let (first, last) = range.split_once('-').unwrap_or((range, range));
        if let (Ok(first), Ok(last)) = (first.parse::<u16>(), last.parse::<u16>()) {
            all.extend((first..=last).take(MAX_PORTS));
        }
    }
    all.into_iter().take(MAX_PORTS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_ports_with_ranges_and_both_address_families() {
        let ports = "0.0.0.0:8080->80/tcp, [::]:8080->80/tcp, :::9000-9002->9000-9002/tcp, \
                     5432/tcp, 0.0.0.0:53->53/udp";
        assert_eq!(published(ports), [8080, 9000, 9001, 9002]);
        assert!(published("").is_empty());
        assert!(published("->, x->y, 9-1->2").is_empty());
        let endless = "0-65535->1,".repeat(100_000);
        assert_eq!(published(&endless).len(), MAX_PORTS);
    }

    #[test]
    fn a_container_without_compose_and_its_state() {
        let line = "abc\tweb\tnginx\texited\tExited (137) 2 days ago\t\t\"\"\t\"\"\t\"\"";
        let container = parse(ContainerEngine::Docker, line).unwrap();
        assert_eq!(container.compose, None);
        assert_eq!(container.state, ContainerState::Failed);
        for (state, status, expected) in [
            ("running", "Up 9 days", ContainerState::Running),
            (
                "running",
                "Up 1 hour (unhealthy)",
                ContainerState::Unhealthy,
            ),
            ("exited", "Exited (0) 9 days ago", ContainerState::Finished),
            ("restarting", "Restarting (1)", ContainerState::Failed),
            (
                "Up 5 minutes ago",
                "Up 5 minutes ago",
                ContainerState::Running,
            ),
            (
                "Exited (1) 1 hour ago",
                "Exited (1) 1 hour ago",
                ContainerState::Failed,
            ),
            ("paused", "Up 2 hours (Paused)", ContainerState::Idle),
        ] {
            assert_eq!(container_state(state, status), expected, "{status}");
        }
        assert_eq!(parse(ContainerEngine::Docker, "only\ttwo"), None);
    }
}
