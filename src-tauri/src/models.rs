use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDefinition {
    pub id: String,
    pub name: String,
    pub roots: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCard {
    pub id: String,
    pub name: String,
    pub roots: Vec<String>,
    pub status: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardState {
    pub codex_hooks_ready: bool,
    pub workspaces: Vec<WorkspaceCard>,
}

#[derive(Clone, Deserialize)]
pub struct HookEvent {
    pub timestamp: u64,
    pub session_id: String,
    pub cwd: String,
    pub hook_event_name: String,
}

#[derive(Clone)]
pub struct SessionActivity {
    pub cwd: String,
    pub last_event: String,
    pub timestamp: u64,
}
