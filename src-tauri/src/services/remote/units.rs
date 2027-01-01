//! systemd services as `systemctl show` prints them, and the names of those LocalDeck starts.

use super::probe::clean;
use crate::models::{Availability, Controls, HostCapabilities, ServiceUnit, UnitScope, UnitState};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const MAX_UNITS: usize = 2_000;

/// Without these there is no way back to the server.
const WAY_IN: &[&str] = &["ssh.service", "sshd.service", "tailscaled.service"];

/// Every unit of `project` begins with this; a number and `.service` follow. The same for a project
/// on every start, so its units are found again after LocalDeck was closed.
pub fn unit_prefix(project: &str) -> String {
    // FNV-1a: a hash that stays the same from version to version.
    let hash = project
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("localdeck-{hash:016x}-")
}

/// `user:web.service`, as `ServiceUnit::id`.
pub fn unit_id(scope: UnitScope, name: &str) -> String {
    match scope {
        UnitScope::User => format!("user:{name}"),
        UnitScope::System => format!("system:{name}"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub scope: UnitScope,
    pub name: String,
    pub description: String,
    /// `active` and `running`.
    active: String,
    sub: String,
    pub folder: Option<String>,
    /// 0 without one.
    pub main_pid: u32,
    pub memory_bytes: Option<u64>,
    pub cpu_nanos: Option<u64>,
    /// Does its work and ends, usually started by a timer. Starting its project must not run it.
    pub is_job: bool,
    can_start: bool,
    can_stop: bool,
    file: String,
    /// What systemd made `file` from, such as a `.container` of Podman.
    source: String,
}

/// Blocks of `Key=value`, with an empty line between them.
pub fn parse(scope: UnitScope, lines: &[String]) -> Vec<Unit> {
    let mut seen = HashSet::new();
    lines
        .split(|line| line.is_empty())
        .filter_map(|block| unit(scope, block))
        // One that was asked for by its file may be loaded as well.
        .filter(|unit| seen.insert(unit.name.clone()))
        .take(MAX_UNITS)
        .collect()
}

fn unit(scope: UnitScope, block: &[String]) -> Option<Unit> {
    let values: HashMap<&str, &str> = block
        .iter()
        .filter_map(|line| line.split_once('='))
        .collect();
    let value = |key: &str| values.get(key).copied().unwrap_or_default();
    let name = value("Id");
    if value("LoadState") != "loaded" || !is_service_name(name) || is_health_check(name) {
        return None;
    }
    // A number systemd doesn't have is `[not set]`, or the largest there is.
    let number = |key: &str| value(key).parse().ok().filter(|n| *n != u64::MAX);
    // `!` in front: not there is fine.
    let folder = value("WorkingDirectory").trim_start_matches('!');
    let once = value("Type") == "oneshot" && value("RemainAfterExit") != "yes";
    let timed = value("TriggeredBy")
        .split(' ')
        .any(|by| by.ends_with(".timer"));
    Some(Unit {
        scope,
        name: name.to_string(),
        description: clean(value("Description")),
        active: clean(value("ActiveState")),
        sub: clean(value("SubState")),
        folder: folder.starts_with('/').then(|| folder.to_string()),
        main_pid: value("MainPID").parse().unwrap_or(0),
        memory_bytes: number("MemoryCurrent"),
        cpu_nanos: number("CPUUsageNSec"),
        is_job: once || timed,
        // systemd before these properties allowed it, or says so when asked.
        can_start: value("CanStart") != "no",
        can_stop: value("CanStop") != "no",
        file: value("FragmentPath").to_string(),
        source: value("SourcePath").to_string(),
    })
}

/// The characters systemd allows in a name. Never one that could pass for an option.
fn is_service_name(name: &str) -> bool {
    name.len() <= 255
        && name.ends_with(".service")
        && !name.starts_with(['-', '.'])
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":-_.\\@".contains(&b))
}

/// Podman runs each health check as a service called `<container id>-<number>.service`.
fn is_health_check(name: &str) -> bool {
    let id = name.split(['-', '.']).next().unwrap_or_default();
    super::probe::is_container_id(id)
}

impl Unit {
    pub fn id(&self) -> String {
        unit_id(self.scope, &self.name)
    }

    pub fn state(&self) -> UnitState {
        match self.active.as_str() {
            "active" => UnitState::Running,
            "inactive" => UnitState::Stopped,
            "failed" => UnitState::Failed,
            _ => UnitState::Changing,
        }
    }

    pub fn runs(&self) -> bool {
        matches!(self.state(), UnitState::Running | UnitState::Changing)
    }

    /// Whether someone wrote it for this machine; the others came with the system.
    pub fn is_set_up_by_hand(&self, home: &str) -> bool {
        let inside = |path: &str, folder: &str| Path::new(path).starts_with(folder);
        let at_home = |path: &str| home.len() > 1 && inside(path, home);
        if self.name.starts_with("snap.") {
            return false;
        }
        if self.source.is_empty() {
            return at_home(&self.file) || inside(&self.file, "/etc/systemd");
        }
        // Podman also makes services of networks and volumes, which are no use to anyone.
        let runs_something = [".container", ".kube", ".pod"]
            .iter()
            .any(|kind| self.source.ends_with(kind));
        runs_something && (at_home(&self.source) || inside(&self.source, "/etc/containers"))
    }

    pub fn controls(&self, can: &HostCapabilities, system_log: &Availability) -> Controls {
        let (right, logs) = match self.scope {
            UnitScope::User => (&can.user_units, &can.journal),
            UnitScope::System => (&can.system_units, system_log),
        };
        let allowed = |refusal: Option<&str>| match refusal {
            _ if !right.available => right.clone(),
            Some(reason) => Availability::no(reason),
            None => Availability::yes(),
        };
        let runs = self.runs();
        let resting = (!runs).then_some("It isn't running.");
        let way_in = self.scope == UnitScope::System && WAY_IN.contains(&self.name.as_str());
        let kept = (way_in.then_some("LocalDeck may reach the server through it."))
            .or((!self.can_stop).then_some("systemd doesn't let anyone stop this service."));
        let no_process = (self.sub == "exited").then_some("It has no process that runs.");
        Controls {
            start: allowed(if runs {
                Some("It is running already.")
            } else {
                (!self.can_start).then_some("systemd only starts this service by itself.")
            }),
            stop: allowed(resting.or(kept)),
            restart: allowed(
                resting.or((!self.can_stop || !self.can_start)
                    .then_some("systemd doesn't let anyone restart this service.")),
            ),
            force_stop: allowed(resting.or(kept).or(no_process)),
            logs: logs.clone(),
        }
    }

    pub fn info(
        &self,
        project_id: Option<String>,
        controls: Controls,
        cpu_percent: Option<f32>,
        memory_bytes: Option<u64>,
    ) -> ServiceUnit {
        let prefix = project_id.as_deref().map(unit_prefix);
        ServiceUnit {
            id: self.id(),
            scope: self.scope,
            name: self.name.clone(),
            description: self.description.clone(),
            state: self.state(),
            status: format!("{} ({})", self.active, self.sub),
            managed: self.scope == UnitScope::User
                && prefix.is_some_and(|prefix| self.name.starts_with(&prefix)),
            project_id,
            cpu_percent,
            memory_bytes,
            controls,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_projects_units_never_changes() {
        assert_eq!(unit_prefix("dir:/srv/web"), unit_prefix("dir:/srv/web"));
        assert_ne!(unit_prefix("dir:/srv/web"), unit_prefix("dir:/srv/web2"));
        assert_eq!(unit_prefix(""), "localdeck-cbf29ce484222325-");
    }

    #[test]
    fn the_way_to_the_server_can_be_restarted_but_not_closed() {
        let text = "Id=ssh.service\nLoadState=loaded\nActiveState=active\nSubState=running";
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        let root = HostCapabilities {
            system_units: Availability::yes(),
            ..HostCapabilities::default()
        };
        let units = parse(UnitScope::System, &lines);
        let controls = units[0].controls(&root, &Availability::yes());
        assert!(!controls.stop.available && !controls.force_stop.available);
        assert!(controls.restart.available);
    }
}
