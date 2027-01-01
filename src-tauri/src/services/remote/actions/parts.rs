//! The units and containers an action is about: what the machine says about them, and whether that is
//! what was wanted. Nothing here runs anything.

use crate::error::{AppError, AppResult};
use crate::models::{ContainerInfo, ControlAction, ServiceUnit, UnitScope};
use crate::services::remote::probe::clean;
use crate::services::remote::Sections;
use std::collections::HashMap;

/// As long as systemd allows.
const MAX_UNIT_NAME: usize = 255;
const MAX_CONTAINER_ID: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    UserUnit,
    SystemUnit,
    Docker,
    Podman,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::UserUnit, Self::SystemUnit, Self::Docker, Self::Podman];

    /// As the scripts call it.
    pub fn word(self) -> &'static str {
        match self {
            Self::UserUnit => "user",
            Self::SystemUnit => "system",
            Self::Docker => "docker",
            Self::Podman => "podman",
        }
    }

    pub fn is_unit(self) -> bool {
        matches!(self, Self::UserUnit | Self::SystemUnit)
    }

    /// Who answers for it, for a message.
    fn manager(self) -> &'static str {
        match self {
            Self::UserUnit | Self::SystemUnit => "systemd",
            Self::Docker => "Docker",
            Self::Podman => "Podman",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    /// Name of the unit, or the container's id without its engine.
    pub name: String,
    /// What messages call it.
    pub label: String,
    /// Made by LocalDeck for one run: once that has ended, systemd forgets it.
    pub transient: bool,
}

impl Part {
    pub fn unit(unit: &ServiceUnit) -> AppResult<Self> {
        Ok(Self {
            kind: match unit.scope {
                UnitScope::User => Kind::UserUnit,
                UnitScope::System => Kind::SystemUnit,
            },
            name: checked_unit(&unit.name)?.to_string(),
            label: unit.name.clone(),
            transient: unit.managed,
        })
    }

    pub fn container(container: &ContainerInfo) -> AppResult<Self> {
        let (kind, id) = match container.id.split_once(':') {
            Some(("docker", id)) => (Kind::Docker, id),
            Some(("podman", id)) => (Kind::Podman, id),
            _ => return Err(no_container(&container.id)),
        };
        Ok(Self {
            kind,
            name: checked_container(id)?.to_string(),
            label: container.name.clone(),
            transient: false,
        })
    }
}

/// A service by its full name: nothing that `systemctl` could take for an option, a pattern or a
/// unit of another type.
pub fn checked_unit(name: &str) -> AppResult<&str> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || ":-_.\\@".contains(c);
    let valid = name.len() <= MAX_UNIT_NAME
        && !name.starts_with(['-', '.'])
        && name.ends_with(".service")
        && name.chars().all(allowed);
    valid
        .then_some(name)
        .ok_or_else(|| AppError::InvalidInput(format!("`{}` is not a service", clean(name))))
}

fn no_container(id: &str) -> AppError {
    AppError::InvalidInput(format!("`{}` is not the id of a container", clean(id)))
}

fn checked_container(id: &str) -> AppResult<&str> {
    let valid = id.len() <= MAX_CONTAINER_ID
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
    valid.then_some(id).ok_or_else(|| no_container(id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Up,
    /// On its way, in whichever direction.
    Changing,
    Down,
    /// The machine no longer knows it.
    Gone,
}

/// A container's place among those it was defined with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Place {
    project: String,
    service: String,
    needs: Vec<String>,
}

/// What the machine says about one part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub state: State,
    /// Another one for every time it is started.
    run: String,
    /// Why it is down, unless it ended in good order.
    trouble: Option<String>,
    place: Place,
}

impl Look {
    fn gone() -> Self {
        Self {
            state: State::Gone,
            run: String::new(),
            trouble: None,
            place: Place::default(),
        }
    }
}

/// In the order of the parts that were asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Looks {
    pub parts: Vec<Look>,
    /// The time on the machine, in seconds.
    pub at: u64,
}

impl Looks {
    pub fn all_down(&self) -> bool {
        let down = |look: &Look| matches!(look.state, State::Down | State::Gone);
        self.parts.iter().all(down)
    }

    /// Fails when a part is missing in the answer: that says nothing about the part.
    pub fn parse(sections: &Sections, parts: &[Part]) -> AppResult<Self> {
        let mut units: HashMap<(Kind, String), Look> = HashMap::new();
        for kind in [Kind::UserUnit, Kind::SystemUnit] {
            for block in sections.lines(kind.word()).split(|line| line.is_empty()) {
                if let Some((name, look)) = unit(block) {
                    units.insert((kind, name), look);
                }
            }
        }
        for name in sections.lines("loading") {
            if let Some(look) = units.get_mut(&(Kind::UserUnit, name.clone())) {
                if look.state == State::Up {
                    look.state = State::Changing;
                }
            }
        }
        let find = |part: &Part| -> AppResult<Look> {
            let lines = sections.lines(part.kind.word());
            let found = if part.kind.is_unit() {
                units.get(&(part.kind, part.name.clone())).cloned()
            } else {
                let found = lines.iter().find_map(|line| container(line, &part.name));
                // `Error: no such container abc`, `Error: No such container: abc`
                let gone = |line: &String| {
                    line.contains(&part.name) && line.to_lowercase().contains("no such")
                };
                found.or_else(|| lines.iter().any(gone).then(Look::gone))
            };
            found.ok_or_else(|| {
                let why = lines.iter().map(|line| clean(line)).find(|l| !l.is_empty());
                AppError::ToolUnavailable(format!(
                    "{} didn't say how {} is{}",
                    part.kind.manager(),
                    part.label,
                    why.map(|why| format!(": {why}")).unwrap_or_default()
                ))
            })
        };
        Ok(Self {
            parts: parts.iter().map(find).collect::<AppResult<_>>()?,
            at: sections
                .first("now")
                .and_then(|now| now.parse().ok())
                .unwrap_or_default(),
        })
    }
}

/// `Name=value` lines of one unit.
fn unit(block: &[String]) -> Option<(String, Look)> {
    let value = |name: &str| {
        let mut lines = block.iter().filter_map(|line| line.split_once('='));
        lines.find(|(key, _)| *key == name).map(|(_, value)| value)
    };
    let name = value("Id")?;
    let status = value("ExecMainStatus").unwrap_or_default();
    let look = Look {
        state: match (value("LoadState")?, value("ActiveState")?) {
            ("not-found", "inactive" | "failed") => State::Gone,
            (_, "active" | "reloading" | "refreshing") => State::Up,
            (_, "inactive" | "failed") => State::Down,
            _ => State::Changing,
        },
        run: value("InvocationID").unwrap_or_default().to_string(),
        trouble: match value("Result").unwrap_or("success") {
            "success" => None,
            "exit-code" => Some(format!("ended with status {}", clean(status))),
            "signal" | "core-dump" => Some(format!("was ended by signal {}", clean(status))),
            "oom-kill" => Some("was ended because the memory ran out".into()),
            "timeout" => Some("did not answer systemd in time".into()),
            "start-limit-hit" => Some("failed too often in a short time".into()),
            other => Some(format!("failed ({})", clean(other))),
        },
        place: Place::default(),
    };
    Some((name.to_string(), look))
}

/// The id, and then JSON values: state, exit code, start, Compose project, service, dependencies.
fn container(line: &str, id: &str) -> Option<Look> {
    let (found, rest) = line.split_once(' ')?;
    // Docker takes the beginning of an id, and so may the list it came from.
    if !found.starts_with(id) {
        return None;
    }
    let values: Vec<serde_json::Value> = serde_json::Deserializer::from_str(rest)
        .into_iter()
        .collect::<Result<_, _>>()
        .ok()?;
    let text = |index: usize| values.get(index).and_then(|value| value.as_str());
    let code = values.get(1)?.as_i64()?;
    let state = match text(0)? {
        "running" => State::Up,
        "exited" | "dead" | "stopped" | "created" | "configured" | "initialized" => State::Down,
        _ => State::Changing,
    };
    Some(Look {
        state,
        run: text(2)?.to_string(),
        trouble: (code != 0).then(|| format!("ended with status {code}")),
        place: Place {
            project: text(3).unwrap_or_default().to_string(),
            service: text(4).unwrap_or_default().to_string(),
            // `db:service_healthy:false,cache:service_started:true`
            needs: text(5)
                .unwrap_or_default()
                .split(',')
                .filter_map(|need| need.split(':').next())
                .filter(|need| !need.is_empty())
                .map(str::to_string)
                .collect(),
        },
    })
}

/// How far a part is from what was wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Reached,
    NotYet,
    /// Was started, and has ended since, without an error.
    Ended,
    /// Was started and failed.
    Failed(String),
}

/// `begun`: the machine has confirmed that it did what it was asked. Only then does a part it no
/// longer knows mean that it has ended.
pub fn verdict(action: ControlAction, begun: bool, before: &Look, now: &Look) -> Verdict {
    let again = !now.run.is_empty() && now.run != before.run;
    match (action, now.state) {
        (ControlAction::Stop | ControlAction::ForceStop, State::Down | State::Gone) => {
            Verdict::Reached
        }
        (ControlAction::Stop | ControlAction::ForceStop, _) => Verdict::NotYet,
        (ControlAction::Start, State::Up) => Verdict::Reached,
        (ControlAction::Restart, State::Up) if again => Verdict::Reached,
        (_, State::Down) if again => match &now.trouble {
            Some(trouble) => Verdict::Failed(trouble.clone()),
            None => Verdict::Ended,
        },
        (_, State::Gone) if begun => Verdict::Ended,
        _ => Verdict::NotYet,
    }
}

/// The parts in the order they are acted on, those of a group together. To start: containers, each
/// after the ones its Compose label names, and then units. To stop: the other way round. What no
/// label says is not guessed.
pub fn ordered<'a>(
    parts: &'a [Part],
    looks: &[Look],
    action: ControlAction,
) -> Vec<(Kind, Vec<&'a str>)> {
    let mut waiting: Vec<usize> = (0..parts.len())
        .filter(|index| !parts[*index].kind.is_unit())
        .collect();
    let mut levels: Vec<Vec<usize>> = Vec::new();
    while !waiting.is_empty() {
        let needs = |one: usize, other: usize| {
            let (one, other) = (&looks[one].place, &looks[other].place);
            one.project == other.project && one.needs.contains(&other.service)
        };
        let (mut level, mut later): (Vec<usize>, Vec<usize>) = waiting.iter().partition(|one| {
            !waiting
                .iter()
                .any(|other| *one != other && needs(**one, *other))
        });
        if level.is_empty() {
            // They need each other.
            std::mem::swap(&mut level, &mut later);
        }
        levels.push(level);
        waiting = later;
    }
    levels.push(
        (0..parts.len())
            .filter(|index| parts[*index].kind.is_unit())
            .collect(),
    );
    if matches!(action, ControlAction::Stop | ControlAction::ForceStop) {
        levels.reverse();
    }
    levels
        .iter()
        .flat_map(|level| by_kind(parts, level))
        .collect()
}

pub fn by_kind<'a>(parts: &'a [Part], indices: &[usize]) -> Vec<(Kind, Vec<&'a str>)> {
    let of = |kind: Kind| {
        let parts = indices.iter().map(|index| &parts[*index]);
        let names = parts.filter(|part| part.kind == kind);
        (
            kind,
            names.map(|part| part.name.as_str()).collect::<Vec<_>>(),
        )
    };
    let groups = Kind::ALL.into_iter().map(of);
    groups.filter(|(_, names)| !names.is_empty()).collect()
}
