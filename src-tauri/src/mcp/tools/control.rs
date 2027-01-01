//! Tools that start and stop projects on this machine.

use super::{find_project, listed, same_name, Tools, FRESH};
use crate::error::{AppError, AppResult};
use crate::mcp::view::ActionResult;
use crate::models::Project;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::{self, JsonSchema};
use rmcp::{tool, tool_router, Json};
use serde::Deserialize;
use std::time::Duration;

const START_TIMEOUT: Duration = Duration::from_secs(45);
const STOP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Deserialize, JsonSchema)]
struct Start {
    /// Id, name, or absolute path of a folder in the project.
    project: String,
    /// Name of a launch profile. Default: the project's start command.
    profile: Option<String>,
    /// Port to start it on. Default: what the project itself uses.
    port: Option<u16>,
}

#[derive(Deserialize, JsonSchema)]
struct Restart {
    /// Id, name, or absolute path of a folder in the project.
    project: String,
    /// Name of a launch profile. Without profile and port, LocalDeck repeats its last start.
    profile: Option<String>,
    /// Port to start it on.
    port: Option<u16>,
}

#[derive(Deserialize, JsonSchema)]
struct Stop {
    /// Id, name, or absolute path of a folder in the project.
    project: String,
}

#[tool_router(router = control_tools, vis = "pub(super)")]
impl Tools {
    /// Start a project and wait until it listens on a port, ends, or 45 seconds have passed. If it
    /// runs already, nothing is started and you get its address.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = false,
        open_world_hint = false
    ))]
    async fn start_project(
        &self,
        Parameters(wanted): Parameters<Start>,
    ) -> Result<Json<ActionResult>, String> {
        self.run(move |runtime| {
            let snapshot = runtime.fresh_snapshot(FRESH);
            let project = find_project(&snapshot, &wanted.project)?;
            let profile = profile_id(project, wanted.profile.as_deref())?;
            match runtime.start_and_wait(project.id, profile, wanted.port, START_TIMEOUT) {
                Ok(outcome) => Ok(ActionResult::started(&project.name, outcome)),
                Err(AppError::ProjectAlreadyRunning) => {
                    // Another agent may have started it a moment ago.
                    let current = runtime.started_by_then(project.id, START_TIMEOUT)?;
                    Ok(ActionResult::already_running(current))
                }
                Err(err) => Err(err),
            }
        })
        .await
    }

    /// Stop a project, start it again, and wait until it listens on a port, ends, or 45 seconds have
    /// passed. It is stopped even if the user started it in a terminal.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        open_world_hint = false
    ))]
    async fn restart_project(
        &self,
        Parameters(wanted): Parameters<Restart>,
    ) -> Result<Json<ActionResult>, String> {
        self.run(move |runtime| {
            let snapshot = runtime.fresh_snapshot(FRESH);
            let project = find_project(&snapshot, &wanted.project)?;
            let profile = profile_id(project, wanted.profile.as_deref())?;
            let outcome =
                runtime.restart_and_wait(project.id, profile, wanted.port, START_TIMEOUT)?;
            Ok(ActionResult::started(&project.name, outcome))
        })
        .await
    }

    /// Ask all processes of a project to end and wait up to 10 seconds for them. This includes
    /// processes that the user started in a terminal. Nothing is forced.
    #[tool(annotations(
        read_only_hint = false,
        destructive_hint = true,
        idempotent_hint = true,
        open_world_hint = false
    ))]
    async fn stop_project(
        &self,
        Parameters(Stop { project }): Parameters<Stop>,
    ) -> Result<Json<ActionResult>, String> {
        self.run(move |runtime| {
            let snapshot = runtime.fresh_snapshot(FRESH);
            let project = find_project(&snapshot, &project)?;
            let outcome = runtime.stop_and_wait(project.id, STOP_TIMEOUT)?;
            Ok(ActionResult::stopped(&project.name, outcome))
        })
        .await
    }
}

fn profile_id(project: &Project, wanted: Option<&str>) -> AppResult<Option<String>> {
    let Some(wanted) = wanted else {
        return Ok(None);
    };
    let profiles = &project.launch_profiles;
    // Names are unique in a project, whatever their case.
    let found = profiles.iter().find(|p| same_name(&p.name, wanted));
    found.map(|p| Some(p.id.clone())).ok_or_else(|| {
        let names = listed(profiles.iter().map(|p| p.name.clone()));
        AppError::InvalidInput(format!(
            "{} has no launch profile \"{wanted}\". Its profiles: {names}",
            project.name
        ))
    })
}
