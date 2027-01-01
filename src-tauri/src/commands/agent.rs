use crate::error::{AppError, AppResult};
use crate::mcp::AgentServer;
use crate::models::AgentSetup;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime as TauriRuntime, State};

/// What connects an agent, and whether it can connect now.
#[tauri::command]
pub async fn get_agent_setup<R: TauriRuntime>(
    app: AppHandle<R>,
    agents: State<'_, Arc<AgentServer>>,
) -> AppResult<AgentSetup> {
    // Of an AppImage the image itself: the program in it has another path at every start.
    let program = tauri::process::current_binary(&app.env())
        .map_err(|err| AppError::Internal(format!("could not find LocalDeck's program: {err}")))?;
    let (listening, error) = agents.status();
    Ok(AgentSetup {
        program: program.to_string_lossy().into_owned(),
        args: vec!["mcp".into()],
        listening,
        error,
    })
}
