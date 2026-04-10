use crate::models::WorkspaceDefinition;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Manager;

pub fn load_workspace_definitions(
    app: &tauri::AppHandle,
) -> Result<Vec<WorkspaceDefinition>, String> {
    let config_path = workspace_config_path(app)?;
    if !config_path.exists() {
        save_workspace_definitions(app, &[])?;
        return Ok(Vec::new());
    }

    let content =
        fs::read_to_string(&config_path).map_err(|error| format!("读取工作区配置失败: {error}"))?;
    let parsed: Vec<WorkspaceDefinition> =
        serde_json::from_str(&content).map_err(|error| format!("解析工作区配置失败: {error}"))?;
    sanitize_workspace_definitions(parsed)
}

pub fn save_workspace_definitions(
    app: &tauri::AppHandle,
    definitions: &[WorkspaceDefinition],
) -> Result<(), String> {
    let config_path = workspace_config_path(app)?;
    let content = serde_json::to_string_pretty(definitions)
        .map_err(|error| format!("序列化工作区配置失败: {error}"))?;
    fs::write(&config_path, content).map_err(|error| format!("写入工作区配置失败: {error}"))
}

pub fn sanitize_workspace_definitions(
    definitions: Vec<WorkspaceDefinition>,
) -> Result<Vec<WorkspaceDefinition>, String> {
    let mut ids = BTreeSet::new();
    let mut sanitized = Vec::new();

    for definition in definitions {
        let id = definition.id.trim().to_string();
        let name = definition.name.trim().to_string();
        let roots = definition
            .roots
            .into_iter()
            .map(|root| normalize_path(&root))
            .filter(|root| !root.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();

        if id.is_empty() {
            return Err("工作区 ID 不能为空".to_string());
        }
        if !ids.insert(id.clone()) {
            return Err(format!("工作区 ID 重复: {id}"));
        }
        if name.is_empty() {
            return Err("工作区名称不能为空".to_string());
        }
        if roots.is_empty() {
            return Err(format!("工作区 `{name}` 至少需要一个目录"));
        }

        sanitized.push(WorkspaceDefinition { id, name, roots });
    }

    Ok(sanitized)
}

pub fn workspace_config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let config_dir = app_config_dir(app)?;
    Ok(config_dir.join("workspace-definitions.json"))
}

pub fn codex_event_log_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let config_dir = app_config_dir(app)?;
    Ok(config_dir.join("codex-events.jsonl"))
}

pub fn repo_hook_script_path() -> Result<PathBuf, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../scripts/codex_hook_bridge.py")
        .canonicalize()
        .map_err(|error| format!("解析 Hook 脚本路径失败: {error}"))?;
    Ok(path)
}

pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed == "/" {
        return "/".to_string();
    }
    trimmed.trim_end_matches('/').to_string()
}

pub fn path_matches(cwd: &str, root: &str) -> bool {
    let root = normalize_path(root);
    root == "/" || cwd == root || cwd.starts_with(&format!("{root}/"))
}

fn app_config_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("解析应用配置目录失败: {error}"))?;
    fs::create_dir_all(&config_dir).map_err(|error| format!("创建应用配置目录失败: {error}"))?;
    Ok(config_dir)
}
