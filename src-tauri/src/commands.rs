use crate::codex::{build_workspace_cards, ensure_codex_integration};
use crate::models::{DashboardState, WorkspaceDefinition};
use crate::storage::{
    load_workspace_definitions, sanitize_workspace_definitions,
    save_workspace_definitions as save_defs,
};

#[tauri::command]
pub fn get_dashboard_state(app: tauri::AppHandle) -> Result<DashboardState, String> {
    ensure_codex_integration(&app)?;
    let definitions = load_workspace_definitions(&app)?;
    let workspaces = build_workspace_cards(&app, &definitions)?;

    Ok(DashboardState {
        codex_hooks_ready: true,
        workspaces,
    })
}

#[tauri::command]
pub fn get_workspace_definitions(
    app: tauri::AppHandle,
) -> Result<Vec<WorkspaceDefinition>, String> {
    load_workspace_definitions(&app)
}

#[tauri::command]
pub fn save_workspace_definitions(
    app: tauri::AppHandle,
    definitions: Vec<WorkspaceDefinition>,
) -> Result<Vec<WorkspaceDefinition>, String> {
    let sanitized = sanitize_workspace_definitions(definitions)?;
    save_defs(&app, &sanitized)?;
    Ok(sanitized)
}
