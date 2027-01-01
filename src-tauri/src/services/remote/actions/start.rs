//! Starting a project: what there is to start, and running its commands as units of the user's own
//! service manager, which outlive the connection.

use super::files::no_folder;
use super::parts::{Kind, Part};
use super::scripts::RUN;
use super::wait::{unconfirmed, Job, Wanted};
use crate::engine::start_options;
use crate::error::{AppError, AppResult};
use crate::models::{
    ActionOutcome, ActionResult, ControlAction, Controls, PrimaryCommand, Remote, RemoteProject,
    RuntimeStatus,
};
use crate::persistence::{LastStart, RememberedProject};
use crate::services::remote::probe::clean;
use crate::services::remote::units::unit_prefix;
use crate::services::remote::{Answer, Permission};
use crate::services::runtime::Runtime;
use std::time::Instant;

/// What is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Containers and units that are there already.
    Parts(Vec<Part>),
    Commands(LastStart),
}

/// One command, ready to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// Has to be on the `PATH` there.
    program: String,
    /// With what goes in front of it.
    words: Vec<String>,
    label: String,
}

/// The containers and units of `project` that `allowed` lets through. LocalDeck's own units are left
/// out: a command is started anew instead.
pub fn foreign_parts(
    project: &RemoteProject,
    allowed: impl Fn(&Controls) -> bool,
) -> AppResult<Vec<Part>> {
    let containers = project.containers.iter();
    let containers = containers.filter(|container| allowed(&container.controls));
    let units = project.units.iter();
    let units = units.filter(|unit| !unit.managed && allowed(&unit.controls));
    containers
        .map(Part::container)
        .chain(units.map(Part::unit))
        .collect()
}

/// What a request without a profile and a port repeats. A profile that is gone can't be.
pub fn last_start(known: &RememberedProject) -> Option<LastStart> {
    let last = known.last_start.clone()?;
    let there = |id: &String| {
        known
            .launch_profiles
            .iter()
            .any(|profile| &profile.id == id)
    };
    match &last.profile_id {
        Some(profile) => there(profile).then_some(last),
        None => (last.port.is_some() && known.primary_command.is_some()).then_some(last),
    }
}

pub fn plan(
    project: &RemoteProject,
    known: Option<&RememberedProject>,
    wanted: LastStart,
) -> AppResult<Plan> {
    if wanted != LastStart::default() {
        return Ok(Plan::Commands(wanted));
    }
    let rests = project.status == RuntimeStatus::Stopped;
    if let Some(last) = known.and_then(last_start).filter(|_| rests) {
        return Ok(Plan::Commands(last));
    }
    let parts = foreign_parts(project, |controls| controls.start.available)?;
    if !parts.is_empty() {
        return Ok(Plan::Parts(parts));
    }
    if !rests {
        return Err(AppError::ProjectAlreadyRunning);
    }
    let primary = known.and_then(|known| known.primary_command.as_ref());
    primary.ok_or(AppError::NoPrimaryCommand)?;
    Ok(Plan::Commands(wanted))
}

/// The unit that each command of a project runs in.
pub fn unit_names(project: &str, count: usize) -> Vec<String> {
    let prefix = unit_prefix(project);
    (1..=count)
        .map(|n| format!("{prefix}{n}.service"))
        .collect()
}

impl Runtime {
    /// The commands of `start`. Nothing runs yet.
    pub(super) fn resolve_remote_start(
        &self,
        remote: &Remote,
        root: &str,
        known: Option<&RememberedProject>,
        start: &LastStart,
    ) -> AppResult<Vec<Command>> {
        let known = known.ok_or(AppError::NoPrimaryCommand)?;
        let commands: Vec<&PrimaryCommand> = match &start.profile_id {
            Some(id) => {
                let profile = known.launch_profiles.iter().find(|p| &p.id == id);
                let profile = profile.ok_or_else(|| {
                    AppError::InvalidInput(format!("Unknown launch profile '{}'", clean(id)))
                })?;
                profile.commands.iter().collect()
            }
            None => known.primary_command.iter().collect(),
        };
        if commands.is_empty() {
            return Err(AppError::NoPrimaryCommand);
        }
        let stack = match start.port {
            Some(0) => return Err(AppError::InvalidInput("Port must be 1–65535".into())),
            Some(port) => Some((port, self.commands_of(remote, root)?.fingerprint)),
            None => None,
        };
        let ready = commands.into_iter().map(|command| {
            let (command, env) = match &stack {
                Some((port, stack)) => start_options::with_port(command, stack, *port),
                None => (command.clone(), Vec::new()),
            };
            let mut words = Vec::new();
            if !env.is_empty() {
                // Set after the login files were read, which might set it too.
                words.push("env".to_string());
                words.extend(env.iter().map(|(name, value)| format!("{name}={value}")));
            }
            words.push(command.program.clone());
            words.extend(command.args);
            Command {
                program: command.program,
                words,
                label: command.label,
            }
        });
        Ok(ready.collect())
    }

    /// Starts all commands of `project`, or none, and waits until they run.
    pub(super) fn run_on_remote(
        &self,
        job: &Job,
        project: &RemoteProject,
        root: &str,
        commands: &[Command],
    ) -> AppResult<ActionOutcome> {
        let units = unit_names(&project.id, commands.len());
        let parts: Vec<Part> = units
            .iter()
            .zip(commands)
            .map(|(unit, command)| Part {
                kind: Kind::UserUnit,
                name: unit.clone(),
                label: command.label.clone(),
                transient: true,
            })
            .collect();
        let before = self.look_at(job, &parts)?;
        self.check_permission(job, Permission::Control)?;

        let mut programs: Vec<&str> = commands
            .iter()
            .map(|command| command.program.as_str())
            .collect();
        programs.sort_unstable();
        programs.dedup();
        // The units' manager would take `$NAME` for a variable.
        let words: Vec<Vec<String>> = commands
            .iter()
            .map(|command| {
                let words = command.words.iter();
                words.map(|word| word.replace('$', "$$")).collect()
            })
            .collect();
        let counts: Vec<String> = words.iter().map(|words| words.len().to_string()).collect();
        let all_units = format!("{}*.service", unit_prefix(&project.id));
        let mut input = vec![root, &all_units];
        input.extend(programs);
        input.push("");
        for (index, part) in parts.iter().enumerate() {
            input.extend([part.name.as_str(), &part.label, &counts[index]]);
            input.extend(words[index].iter().map(String::as_str));
        }
        input.push("");

        let time = job.waits.of(ControlAction::Start);
        let until = Instant::now() + time;
        let answer = self.act_on_host(job.host, RUN, &input, time, job.cancelled)?;
        let begun = match answer {
            Answer::Lost(_) => false,
            Answer::Complete(sections) => {
                if sections.has("no-folder") {
                    return Err(no_folder(root));
                }
                if let Some(program) = sections.first("absent") {
                    return Err(AppError::ToolUnavailable(format!(
                        "`{}` was not found on the server.",
                        clean(program)
                    )));
                }
                if sections.has("refused") {
                    let started = sections.lines("started");
                    let started = parts.iter().filter(|part| started.contains(&part.name));
                    let started: Vec<Part> = started.cloned().collect();
                    return self.undo_start(job, &started, sections.lines("refused"));
                }
                true
            }
        };
        self.await_parts(
            job,
            &Wanted {
                action: ControlAction::Start,
                name: &project.name,
                parts: &parts,
                before: &before,
                begun,
                until,
            },
        )
    }

    /// Ends the commands that were started before the one that systemd refused.
    fn undo_start(&self, job: &Job, started: &[Part], said: &[String]) -> AppResult<ActionOutcome> {
        let said: Vec<String> = said.iter().map(|line| clean(line)).collect();
        // Another LocalDeck was quicker: the unit of a command has the same name everywhere.
        let running = said.iter().any(|line| line.contains("already loaded"));
        let refusal = if running {
            AppError::ProjectAlreadyRunning
        } else {
            AppError::ToolUnavailable(format!("The server did not start it: {}", said.join(" ")))
        };
        if !started.is_empty() {
            let stopped = self.control_parts(job, "it", started, ControlAction::Stop);
            if !stopped.is_ok_and(|end| end.result == ActionResult::Done) {
                return Ok(unconfirmed(format!(
                    "{refusal} Some of its commands were started and may still run."
                )));
            }
        }
        Err(refusal)
    }
}
