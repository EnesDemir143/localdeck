//! Starting and stopping what runs on a remote.
//!
//! Every action looks at the server first and only does what its `controls` allow at that moment.
//! `parts` are the containers and units it is about, `wait` acts on them and looks until the server
//! shows the result, `start` runs a project's commands, `files` finds the ones it offers, and `turns`
//! keeps two actions off the same thing. What they run on the server is in `scripts`.

mod files;
mod parts;
mod scripts;
mod start;
#[cfg(test)]
mod tests;
mod turns;
mod wait;

pub use wait::Waits;

use super::access::{Actor, Permission};
use super::activity::NewRemoteActivity;
use super::Host;
use crate::engine::start_options;
use crate::error::{AppError, AppResult};
use crate::models::{
    ActionOutcome, ActionResult, Availability, ContainerState, ControlAction, ControlTarget,
    Controls, LaunchProfileInput, PackageManager, PrimaryCommand, ProjectScripts, Remote,
    RemoteActivityKind, RemoteId, RemoteProject, RemoteSnapshot, UnitState,
};
use crate::persistence::{LastStart, RememberedProject};
use crate::services::free_port::first_free;
use crate::services::managed::checked_profiles;
use crate::services::runtime::{lock, unix_ms, Runtime};
use files::Commands;
use start::{foreign_parts, plan, unit_names, Plan};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use turns::Turns;
use wait::done;

pub(crate) use parts::Part;
pub(crate) use turns::Turn;
pub(crate) use wait::Job;

const PORTS_TIMEOUT: Duration = Duration::from_secs(10);
/// How often another port is looked for when somebody has just taken the one found.
const PORT_ATTEMPTS: usize = 3;
/// The id local actions are kept under, apart from any remote's.
const HERE: RemoteId = 0;

#[derive(Default)]
pub struct Actions {
    turns: Turns,
    waits: Mutex<Waits>,
}

/// An action that is allowed and has its turn.
struct Action<'a> {
    actor: Actor,
    remote: &'a Remote,
    snapshot: &'a RemoteSnapshot,
    turn: &'a Turn<'a>,
}

/// What an action is called in the activity.
struct Entry<'a> {
    action: ControlAction,
    target: &'a str,
    project_id: Option<&'a str>,
}

pub(crate) fn allowed(availability: &Availability) -> AppResult<()> {
    if availability.available {
        return Ok(());
    }
    let reason = availability.reason.clone();
    Err(AppError::Unsupported(reason.unwrap_or_else(|| {
        "This can't be done on the server right now.".into()
    })))
}

pub(crate) fn control(controls: &Controls, action: ControlAction) -> &Availability {
    match action {
        ControlAction::Start => &controls.start,
        ControlAction::Stop => &controls.stop,
        ControlAction::Restart => &controls.restart,
        ControlAction::ForceStop => &controls.force_stop,
    }
}

fn project<'a>(snapshot: &'a RemoteSnapshot, id: &str) -> AppResult<&'a RemoteProject> {
    let found = snapshot.projects.iter().find(|project| project.id == id);
    found.ok_or_else(|| AppError::InvalidInput("This project is no longer on the server".into()))
}

fn root(project: &RemoteProject) -> AppResult<&str> {
    project.root_path.as_deref().ok_or_else(|| {
        AppError::Unsupported("LocalDeck doesn't know the folder of this project.".into())
    })
}

fn unit_target(name: &str) -> ControlTarget {
    ControlTarget::Unit(format!("user:{name}"))
}

/// Everything an action on `project` may touch.
fn belongings(project: &RemoteProject) -> Vec<ControlTarget> {
    let containers = project.containers.iter().map(|c| c.id.clone());
    let units = project.units.iter().map(|unit| unit.id.clone());
    containers
        .map(ControlTarget::Container)
        .chain(units.map(ControlTarget::Unit))
        .collect()
}

/// Not what has done its work, or was never started: a restart would do that again.
fn worth_restarting(project: &RemoteProject) -> RemoteProject {
    let mut project = project.clone();
    project.containers.retain(|container| {
        !matches!(
            container.state,
            ContainerState::Finished | ContainerState::Idle
        )
    });
    project
        .units
        .retain(|unit| unit.state != UnitState::Stopped);
    project
}

impl Action<'_> {
    fn job(&self, runtime: &Runtime) -> Job<'_> {
        Job {
            host: Host::Remote(self.remote),
            waits: *lock(&runtime.remotes.actions.waits),
            cancelled: &self.turn.cancelled,
            actor: self.actor,
        }
    }
}

impl Runtime {
    fn check_permission(&self, job: &Job, permission: Permission) -> AppResult<()> {
        if let Host::Remote(remote) = job.host {
            self.allow_on_remote(job.actor, remote.id, permission)?;
        }
        Ok(())
    }

    /// How long actions wait (tests).
    pub fn set_remote_waits(&self, waits: Waits) {
        *lock(&self.remotes.actions.waits) = waits;
    }

    pub fn control_remote(
        &self,
        actor: Actor,
        id: RemoteId,
        target: &ControlTarget,
        action: ControlAction,
    ) -> AppResult<ActionOutcome> {
        if actor == Actor::Agent && action == ControlAction::ForceStop {
            return Err(AppError::RemoteAccessDenied(
                "Only you can force a stop in LocalDeck.".into(),
            ));
        }
        self.with_turn(actor, id, target, |begun| match target {
            ControlTarget::Project(project) => match action {
                ControlAction::Start => self.start_in(begun, project, LastStart::default()),
                ControlAction::Restart => self.restart_in(begun, project),
                ControlAction::Stop | ControlAction::ForceStop => {
                    self.stop_in(begun, project, action)
                }
            },
            ControlTarget::Container(_) | ControlTarget::Unit(_) => {
                self.control_part(begun, target, action)
            }
        })
    }

    /// With neither a profile nor a port: whatever the project was last started with, or else its
    /// containers and units, or else its primary command.
    pub fn start_remote_project(
        &self,
        actor: Actor,
        id: RemoteId,
        project_id: &str,
        profile_id: Option<String>,
        port: Option<u16>,
    ) -> AppResult<ActionOutcome> {
        self.start_or_restart_remote_project(actor, id, project_id, profile_id, port, false)
    }

    /// Starts a project, or with `restart` stops LocalDeck's own command and starts what `profile_id`
    /// and `port` ask for. Containers and services that are not LocalDeck's are left alone.
    pub fn start_or_restart_remote_project(
        &self,
        actor: Actor,
        id: RemoteId,
        project_id: &str,
        profile_id: Option<String>,
        port: Option<u16>,
        restart: bool,
    ) -> AppResult<ActionOutcome> {
        let target = ControlTarget::Project(project_id.to_string());
        let wanted = LastStart { profile_id, port };
        self.with_turn(actor, id, &target, |begun| {
            if !restart {
                self.start_in(begun, project_id, wanted)
            } else if wanted.profile_id.is_none() && wanted.port.is_none() {
                self.restart_in(begun, project_id)
            } else {
                self.restart_start_in(begun, project_id, wanted)
            }
        })
    }

    /// Stops waiting for the action on `target`. What was asked for may still happen.
    pub fn cancel_remote_action(&self, id: RemoteId, target: &ControlTarget) -> AppResult<()> {
        self.remotes.actions.turns.cancel(id, target);
        Ok(())
    }

    /// Alone on `target` among the actions on this machine, and apart from a remote's.
    pub(crate) fn begin_here_action(&self, target: &ControlTarget) -> AppResult<Turn<'_>> {
        self.remotes.actions.turns.begin(HERE, target)
    }

    /// Stops waiting for a local action on `target`.
    pub(crate) fn cancel_here_action(&self, target: &ControlTarget) {
        self.remotes.actions.turns.cancel(HERE, target);
    }

    /// How long local actions wait for something to happen.
    pub(crate) fn here_waits(&self) -> Waits {
        *lock(&self.remotes.actions.waits)
    }

    /// Runs `act` if `actor` may, with what the server looks like now, and alone on `target`.
    fn with_turn(
        &self,
        actor: Actor,
        id: RemoteId,
        target: &ControlTarget,
        act: impl FnOnce(&Action) -> AppResult<ActionOutcome>,
    ) -> AppResult<ActionOutcome> {
        self.allow_on_remote(actor, id, Permission::Control)?;
        let turn = self.remotes.actions.turns.begin(id, target)?;
        let snapshot = self.refresh_remote(id)?;
        let remote = self.allow_on_remote(actor, id, Permission::Control)?;
        act(&Action {
            actor,
            remote: &remote,
            snapshot: &snapshot,
            turn: &turn,
        })
    }

    /// Runs `act` and keeps how it went. What a program said stays out of the activity.
    fn recorded(
        &self,
        begun: &Action,
        entry: Entry,
        act: impl FnOnce(&Job) -> AppResult<ActionOutcome>,
    ) -> AppResult<ActionOutcome> {
        let result = act(&begun.job(self));
        let first_line = |text: &str| text.lines().next().map(str::to_string);
        let (outcome, detail) = match &result {
            Ok(outcome) if outcome.result == ActionResult::Done => (ActionResult::Done, None),
            Ok(outcome) => (outcome.result, first_line(&outcome.message)),
            Err(AppError::Cancelled) => (
                ActionResult::Unconfirmed,
                first_line(&AppError::Cancelled.to_string()),
            ),
            Err(err) => (ActionResult::Failed, first_line(&err.to_string())),
        };
        let activity = NewRemoteActivity {
            actor: begun.actor,
            kind: match entry.action {
                ControlAction::Start => RemoteActivityKind::Started,
                ControlAction::Stop => RemoteActivityKind::Stopped,
                ControlAction::Restart => RemoteActivityKind::Restarted,
                ControlAction::ForceStop => RemoteActivityKind::ForceStopped,
            },
            target: entry.target.to_string(),
            project_id: entry.project_id.map(str::to_string),
            result: outcome,
            detail,
        };
        self.record_remote_activity(begun.remote.id, activity);
        result
    }

    fn control_part(
        &self,
        begun: &Action,
        target: &ControlTarget,
        action: ControlAction,
    ) -> AppResult<ActionOutcome> {
        let gone = || AppError::InvalidInput("This is no longer on the server".into());
        let projects = &begun.snapshot.projects;
        let (part, controls, project_id) = match target {
            ControlTarget::Container(id) => {
                let mut all = projects
                    .iter()
                    .flat_map(|project| project.containers.iter().map(move |c| (project, c)));
                let (project, container) = all.find(|(_, c)| &c.id == id).ok_or_else(gone)?;
                let part = Part::container(container)?;
                (part, &container.controls, Some(project.id.as_str()))
            }
            ControlTarget::Unit(id) => {
                let of_projects = projects.iter().flat_map(|project| &project.units);
                let mut all = begun.snapshot.units.iter().chain(of_projects);
                let unit = all.find(|unit| &unit.id == id).ok_or_else(gone)?;
                let part = Part::unit(unit)?;
                (part, &unit.controls, unit.project_id.as_deref())
            }
            ControlTarget::Project(_) => return Err(gone()),
        };
        allowed(control(controls, action))?;
        let entry = Entry {
            action,
            target: &part.label,
            project_id,
        };
        self.recorded(begun, entry, |job| {
            self.control_parts(job, &part.label, std::slice::from_ref(&part), action)
        })
    }

    fn stop_in(&self, begun: &Action, id: &str, action: ControlAction) -> AppResult<ActionOutcome> {
        let project = project(begun.snapshot, id)?;
        allowed(control(&project.controls, action))?;
        let can = |controls: &Controls| control(controls, action).available;
        let mut parts = foreign_parts(project, can)?;
        parts.extend(own_units(project, can)?);
        if parts.is_empty() {
            return Err(nothing_to_control());
        }
        begun.turn.claim(belongings(project))?;
        let entry = Entry {
            action,
            target: &project.name,
            project_id: Some(id),
        };
        self.recorded(begun, entry, |job| {
            self.control_parts(job, &project.name, &parts, action)
        })
    }

    fn start_in(&self, begun: &Action, id: &str, wanted: LastStart) -> AppResult<ActionOutcome> {
        let project = project(begun.snapshot, id)?;
        allowed(&project.controls.start)?;
        begun.turn.claim(belongings(project))?;
        let known = self.known_project(begun.remote.id, id)?;
        let entry = Entry {
            action: ControlAction::Start,
            target: &project.name,
            project_id: Some(id),
        };
        let start = match plan(project, known.as_ref(), wanted)? {
            Plan::Parts(parts) => {
                return self.recorded(begun, entry, |job| {
                    self.control_parts(job, &project.name, &parts, ControlAction::Start)
                })
            }
            Plan::Commands(start) => start,
        };
        if !own_units(project, |_| true)?.is_empty() {
            return Err(AppError::ProjectAlreadyRunning);
        }
        allowed(&begun.snapshot.capabilities.start_commands)?;
        let root = root(project)?;
        let commands = self.resolve_remote_start(begun.remote, root, known.as_ref(), &start)?;
        let units = unit_names(id, commands.len());
        begun
            .turn
            .claim(units.iter().map(|name| unit_target(name)))?;
        self.recorded(begun, entry, |job| {
            let outcome = self.run_on_remote(job, project, root, &commands)?;
            self.keep_last_start(begun.remote.id, id, &start);
            Ok(outcome)
        })
    }

    /// Repeats what LocalDeck last started, and restarts the containers and units that run.
    fn restart_in(&self, begun: &Action, id: &str) -> AppResult<ActionOutcome> {
        let project = project(begun.snapshot, id)?;
        allowed(&project.controls.restart)?;
        begun.turn.claim(belongings(project))?;
        let can = |controls: &Controls| controls.restart.available;
        let mut parts = foreign_parts(&worth_restarting(project), can)?;
        let own = own_units(project, can)?;
        let known = self.known_project(begun.remote.id, id)?;
        let last = known.as_ref().and_then(|known| {
            let last = known.last_start.clone()?;
            let there = |id: &String| known.launch_profiles.iter().any(|p| &p.id == id);
            last.profile_id.as_ref().is_none_or(there).then_some(last)
        });
        // Read before anything is stopped, in case that fails.
        let again = match (&last, root(project)) {
            (Some(last), Ok(root)) if !own.is_empty() => {
                match self.resolve_remote_start(begun.remote, root, known.as_ref(), last) {
                    Ok(commands) => Some((root, commands)),
                    Err(AppError::NoPrimaryCommand) => None,
                    Err(err) => return Err(err),
                }
            }
            _ => None,
        };
        if again.is_some() {
            allowed(&begun.snapshot.capabilities.start_commands)?;
        }
        match &again {
            Some((_, commands)) => {
                let units = unit_names(id, commands.len());
                begun
                    .turn
                    .claim(units.iter().map(|name| unit_target(name)))?;
            }
            // Nobody remembers what it was, but systemd does.
            None => parts.extend(own.iter().cloned()),
        }
        if parts.is_empty() && again.is_none() {
            return Err(nothing_to_control());
        }
        let entry = Entry {
            action: ControlAction::Restart,
            target: &project.name,
            project_id: Some(id),
        };
        let name = &project.name;
        self.recorded(begun, entry, |job| {
            if again.is_some() {
                let mut end = self.control_parts(job, name, &own, ControlAction::Stop)?;
                if end.result != ActionResult::Done {
                    end.message += " It was not started again.";
                    return Ok(end);
                }
            }
            if !parts.is_empty() {
                let end = self.control_parts(job, name, &parts, ControlAction::Restart)?;
                if end.result != ActionResult::Done {
                    return Ok(end);
                }
            }
            if let Some((root, commands)) = &again {
                let end = self.run_on_remote(job, project, root, commands)?;
                if end.result != ActionResult::Done {
                    return Ok(end);
                }
            }
            Ok(done(format!("{name} was restarted.")))
        })
    }

    /// Restarts a project's own command with the chosen profile or port. Services, containers and
    /// units LocalDeck did not start are left alone; one that runs only those is not started as a
    /// command.
    fn restart_start_in(
        &self,
        begun: &Action,
        id: &str,
        wanted: LastStart,
    ) -> AppResult<ActionOutcome> {
        let project = project(begun.snapshot, id)?;
        // Everything that can be refused is checked before anything is stopped.
        allowed(&project.controls.restart)?;
        allowed(&begun.snapshot.capabilities.start_commands)?;
        let known = self.known_project(begun.remote.id, id)?;
        let root = root(project)?;
        let commands = self.resolve_remote_start(begun.remote, root, known.as_ref(), &wanted)?;
        let own = own_units(project, |controls| controls.stop.available)?;
        if own.is_empty() {
            return Err(AppError::Unsupported(
                "This project is not running a LocalDeck command. Restart it from Restart instead."
                    .into(),
            ));
        }
        begun.turn.claim(belongings(project))?;
        let units = unit_names(id, commands.len());
        begun
            .turn
            .claim(units.iter().map(|name| unit_target(name)))?;
        let entry = Entry {
            action: ControlAction::Restart,
            target: &project.name,
            project_id: Some(id),
        };
        let name = &project.name;
        self.recorded(begun, entry, |job| {
            let mut end = self.control_parts(job, name, &own, ControlAction::Stop)?;
            if end.result != ActionResult::Done {
                end.message += " It was not started again.";
                return Ok(end);
            }
            let outcome = self.run_on_remote(job, project, root, &commands)?;
            self.keep_last_start(begun.remote.id, id, &wanted);
            Ok(match outcome.result {
                ActionResult::Done => done(format!("{name} was restarted.")),
                _ => outcome,
            })
        })
    }

    fn known_project(&self, id: RemoteId, project: &str) -> AppResult<Option<RememberedProject>> {
        let known = lock(&self.db).list_remote_projects(id)?;
        Ok(known.into_iter().find(|known| known.id == project))
    }

    fn keep_last_start(&self, id: RemoteId, project: &str, start: &LastStart) {
        if let Err(err) = lock(&self.db).set_remote_last_start(id, project, start) {
            tracing::warn!("could not keep what a remote project was started with: {err}");
        }
    }

    /// A project as it was seen last. Good enough for reading its files and for what the user
    /// decides about it, but not for an action.
    fn seen_project(&self, id: RemoteId, project_id: &str) -> AppResult<RemoteProject> {
        self.remote(id)?;
        let seen = lock(&self.remotes.visit(id).state).snapshot.clone();
        if let Some(Ok(project)) = seen.as_deref().map(|seen| project(seen, project_id)) {
            return Ok(project.clone());
        }
        project(&self.refresh_remote(id)?, project_id).cloned()
    }

    fn remote_commands(&self, id: RemoteId, project: &RemoteProject) -> AppResult<Commands> {
        self.commands_of(&self.remote(id)?, root(project)?)
    }

    pub fn remote_project_scripts(
        &self,
        id: RemoteId,
        project_id: &str,
    ) -> AppResult<ProjectScripts> {
        let project = self.seen_project(id, project_id)?;
        let Commands {
            fingerprint,
            options,
        } = self.remote_commands(id, &project)?;
        let primary = self.known_project(id, project_id)?;
        Ok(ProjectScripts {
            package_manager: fingerprint.package_manager.unwrap_or(PackageManager::Npm),
            package_manager_detected: fingerprint.package_manager_detected,
            // What runs already isn't known: command lines of a server are never read.
            suggested_option: start_options::suggest(&options, &[])
                .map(|spec| spec.option.id.clone()),
            options: options.into_iter().map(|spec| spec.option).collect(),
            primary_option: primary
                .and_then(|known| known.primary_command)
                .and_then(|command| command.script),
        })
    }

    pub fn set_remote_primary_command(
        &self,
        id: RemoteId,
        project_id: &str,
        option: Option<String>,
    ) -> AppResult<()> {
        let project = self.seen_project(id, project_id)?;
        let option = option.map(|option| option.trim().to_string());
        let command = match option.filter(|option| !option.is_empty()) {
            None => None,
            Some(option) => {
                let commands = self.remote_commands(id, &project)?;
                Some(command(&commands, root(&project)?, &option)?)
            }
        };
        self.remember(id, &project)?;
        lock(&self.db).set_remote_primary_command(id, project_id, command.as_ref())
    }

    pub fn set_remote_launch_profiles(
        &self,
        id: RemoteId,
        project_id: &str,
        profiles: Vec<LaunchProfileInput>,
    ) -> AppResult<()> {
        let project = self.seen_project(id, project_id)?;
        let known = self.known_project(id, project_id)?;
        let existing: Vec<String> = known
            .iter()
            .flat_map(|known| &known.launch_profiles)
            .map(|profile| profile.id.clone())
            .collect();
        let profiles = if profiles.is_empty() {
            Vec::new()
        } else {
            let commands = self.remote_commands(id, &project)?;
            let root = root(&project)?;
            checked_profiles(&profiles, &existing, |option| {
                command(&commands, root, option)
            })?
        };
        self.remember(id, &project)?;
        lock(&self.db).set_remote_launch_profiles(id, project_id, &profiles)
    }

    /// So that there is something to keep the user's decision with.
    fn remember(&self, id: RemoteId, project: &RemoteProject) -> AppResult<()> {
        let seen = (
            project.id.as_str(),
            project.detected_name.as_str(),
            project.root_path.as_deref(),
        );
        lock(&self.db).touch_remote_projects(id, &[seen], unix_ms())
    }

    /// Free on the server at this moment; nothing is reserved.
    pub fn suggest_remote_free_port(&self, id: RemoteId, preferred: u16) -> AppResult<u16> {
        let remote = self.remote(id)?;
        let mut taken = self.listening_on(&remote)?;
        for _ in 0..PORT_ATTEMPTS {
            let port = first_free(preferred, |port| taken.contains(&port))?;
            taken = self.listening_on(&remote)?;
            if !taken.contains(&port) {
                return Ok(port);
            }
        }
        Err(AppError::InvalidInput(format!(
            "No free port found near {preferred}"
        )))
    }

    fn listening_on(&self, remote: &Remote) -> AppResult<HashSet<u16>> {
        let sections =
            self.ask_host(Host::Remote(remote), scripts::LISTENING, &[], PORTS_TIMEOUT)?;
        if !sections.has("listening") {
            return Err(AppError::PortScanFailed(
                "the server doesn't show which ports are in use".into(),
            ));
        }
        let lines = sections.lines("listening").iter();
        Ok(lines.filter_map(|line| listening_port(line)).collect())
    }
}

/// `0: 0100007F:0BB8 00000000:0000 0A …`, as the kernel prints it. `0A` is a port that listens.
fn listening_port(line: &str) -> Option<u16> {
    let mut words = line.split_whitespace().skip(1);
    let (_, port) = words.next()?.rsplit_once(':')?;
    let listens = words.nth(1)? == "0A";
    u16::from_str_radix(port, 16).ok().filter(|_| listens)
}

/// The units LocalDeck started for the project that have not ended.
fn own_units(project: &RemoteProject, can: impl Fn(&Controls) -> bool) -> AppResult<Vec<Part>> {
    let units = project.units.iter().filter(|unit| {
        unit.managed
            && matches!(unit.state, UnitState::Running | UnitState::Changing)
            && can(&unit.controls)
    });
    units.map(Part::unit).collect()
}

fn nothing_to_control() -> AppError {
    AppError::Unsupported("Nothing of this project can be controlled from here.".into())
}

fn command(commands: &Commands, root: &str, option: &str) -> AppResult<PrimaryCommand> {
    let spec = commands
        .options
        .iter()
        .find(|spec| spec.option.id == option);
    let spec = spec.ok_or_else(|| {
        AppError::InvalidInput(format!(
            "'{}' is not a start option of this project",
            super::probe::clean(option)
        ))
    })?;
    Ok(start_options::to_command(Path::new(root), spec))
}
