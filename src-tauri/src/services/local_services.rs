//! The systemd units and containers of this machine, Linux only.
//!
//! What is read, changed and logged here goes through the same code as on a remote: the shared
//! sections of `probe.sh` run on this machine through [`Host::Here`], and actions and logs use
//! `control_parts` and `service_log` with the same scripts.

use super::remote::{allowed, control, Actor, Host, Job, Part, Turn};
use crate::error::{AppError, AppResult};
use crate::models::{
    ActionOutcome, ControlAction, ControlTarget, LocalServices, Platform, ServiceLog,
};
use crate::services::runtime::Runtime;
use std::time::Duration;

/// The units, containers and capabilities of this machine, in the sections of the batched probe.
const PROBE: &str = concat!(
    include_str!("remote/probe_shared.sh"),
    include_str!("remote/probe_local.sh")
);
/// For finding out whether this is a Linux machine at all.
const CHECK_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn only_linux() -> AppError {
    AppError::Unsupported(
        "The services and containers of this computer can only be controlled on Linux.".into(),
    )
}

/// Projects are a remote's: here each unit and container is its own target.
fn projects_here() -> AppError {
    AppError::InvalidInput(
        "A project can only be controlled on a remote; here, control a service or a container."
            .into(),
    )
}

/// What an action does here, from a target of the fresh answer.
fn target_of<'a>(
    services: &'a LocalServices,
    target: &ControlTarget,
) -> AppResult<(Part, &'a crate::models::Controls)> {
    match target {
        ControlTarget::Container(id) => {
            let container = services.containers.iter().find(|found| &found.id == id);
            let container = container.ok_or_else(|| {
                AppError::InvalidInput(
                    "This container is no longer here. Refresh the services.".into(),
                )
            })?;
            Ok((Part::container(container)?, &container.controls))
        }
        ControlTarget::Unit(id) => {
            let unit = services.units.iter().find(|found| &found.id == id);
            let unit = unit.ok_or_else(|| {
                AppError::InvalidInput(
                    "This service is no longer here. Refresh the services.".into(),
                )
            })?;
            Ok((Part::unit(unit)?, &unit.controls))
        }
        ControlTarget::Project(_) => Err(projects_here()),
    }
}

impl Runtime {
    /// The units and containers of this machine, read now.
    pub fn local_services(&self) -> AppResult<LocalServices> {
        // The probe's own `uname` check is what tells a Linux machine from another one. On macOS,
        // this quick look keeps the tools untouched unless stand-ins answer as Linux (tests).
        if Platform::current() == Platform::Macos && !self.here_is_linux()? {
            return Err(only_linux());
        }
        self.local_look(PROBE)
    }

    fn here_is_linux(&self) -> AppResult<bool> {
        const SYSTEM: &str = r#"echo "$mark system"; uname -s"#;
        let sections = self.ask_host(Host::Here, SYSTEM, &[], CHECK_TIMEOUT)?;
        Ok(sections.first("system") == Some("Linux"))
    }

    /// `target` is a container or a unit of this machine. A project is refused.
    pub fn control_local_service(
        &self,
        target: &ControlTarget,
        action: ControlAction,
    ) -> AppResult<ActionOutcome> {
        if matches!(target, ControlTarget::Project(_)) {
            return Err(projects_here());
        }
        // One action per target, and nothing stale drives it: the look that decides is fresh.
        let turn: Turn<'_> = self.begin_here_action(target)?;
        let services = self.local_services()?;
        let (part, controls) = target_of(&services, target)?;
        allowed(control(controls, action))?;
        let job = Job {
            host: Host::Here,
            waits: self.here_waits(),
            cancelled: &turn.cancelled,
            actor: Actor::User,
        };
        self.control_parts(&job, &part.label, std::slice::from_ref(&part), action)
    }

    /// Stops waiting for the action on `target`. What was asked for may still happen.
    pub fn cancel_local_service_action(&self, target: &ControlTarget) -> AppResult<()> {
        if matches!(target, ControlTarget::Project(_)) {
            return Err(projects_here());
        }
        self.cancel_here_action(target);
        Ok(())
    }

    pub fn read_local_service_log(
        &self,
        target: &ControlTarget,
        lines: usize,
    ) -> AppResult<ServiceLog> {
        if matches!(target, ControlTarget::Project(_)) {
            return Err(projects_here());
        }
        let services = self.local_services()?;
        match target {
            ControlTarget::Container(id) => {
                let container = services.containers.iter().find(|found| &found.id == id);
                let container = container.ok_or_else(|| {
                    AppError::InvalidInput(
                        "This container is no longer here. Refresh the services.".into(),
                    )
                })?;
                self.log_of_container_here(container, lines)
            }
            ControlTarget::Unit(id) => {
                let unit = services.units.iter().find(|found| &found.id == id);
                let unit = unit.ok_or_else(|| {
                    AppError::InvalidInput(
                        "This service is no longer here. Refresh the services.".into(),
                    )
                })?;
                self.log_of_unit_here(unit, lines)
            }
            ControlTarget::Project(_) => Err(projects_here()),
        }
    }
}
