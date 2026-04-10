use crate::models::{HookEvent, SessionActivity, WorkspaceCard, WorkspaceDefinition};
use crate::storage::{codex_event_log_path, normalize_path, path_matches, repo_hook_script_path};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const ACTIVE_WINDOW_SECONDS: u64 = 30;
const ACTIVE_EVENTS: &[&str] = &["UserPromptSubmit", "PreToolUse", "PostToolUse"];

pub fn ensure_codex_integration(app: &tauri::AppHandle) -> Result<(), String> {
    ensure_codex_hooks_enabled(&codex_home()?.join("config.toml"))?;
    ensure_hooks_json(&codex_home()?.join("hooks.json"), &hook_command(app)?)?;
    Ok(())
}

pub fn build_workspace_cards(
    app: &tauri::AppHandle,
    definitions: &[WorkspaceDefinition],
) -> Result<Vec<WorkspaceCard>, String> {
    let sessions = load_session_activity(app)?;
    let now = unix_now();

    Ok(definitions
        .iter()
        .map(|workspace| WorkspaceCard {
            id: workspace.id.clone(),
            name: workspace.name.clone(),
            roots: workspace.roots.clone(),
            status: if sessions.values().any(|session| {
                ACTIVE_EVENTS.contains(&session.last_event.as_str())
                    && now.saturating_sub(session.timestamp) <= ACTIVE_WINDOW_SECONDS
                    && workspace
                        .roots
                        .iter()
                        .any(|root| path_matches(&session.cwd, root))
            }) {
                "working".to_string()
            } else {
                "idle".to_string()
            },
        })
        .collect())
}

fn load_session_activity(
    app: &tauri::AppHandle,
) -> Result<BTreeMap<String, SessionActivity>, String> {
    let log_path = codex_event_log_path(app)?;
    if !log_path.exists() {
        return Ok(BTreeMap::new());
    }

    let content = fs::read_to_string(&log_path)
        .map_err(|error| format!("读取 Codex 事件日志失败: {error}"))?;
    let mut sessions = BTreeMap::new();

    for line in content.lines().filter(|line| !line.trim().is_empty()) {
        if let Ok(event) = serde_json::from_str::<HookEvent>(line) {
            sessions
                .entry(event.session_id)
                .and_modify(|session: &mut SessionActivity| {
                    if event.timestamp >= session.timestamp {
                        *session = SessionActivity {
                            cwd: normalize_path(&event.cwd),
                            last_event: event.hook_event_name.clone(),
                            timestamp: event.timestamp,
                        };
                    }
                })
                .or_insert(SessionActivity {
                    cwd: normalize_path(&event.cwd),
                    last_event: event.hook_event_name,
                    timestamp: event.timestamp,
                });
        }
    }

    Ok(sessions)
}

fn ensure_codex_hooks_enabled(config_path: &Path) -> Result<(), String> {
    if !config_path.exists() {
        fs::write(config_path, "[features]\ncodex_hooks = true\n")
            .map_err(|error| format!("写入 ~/.codex/config.toml 失败: {error}"))?;
        return Ok(());
    }

    let content = fs::read_to_string(config_path)
        .map_err(|error| format!("读取 ~/.codex/config.toml 失败: {error}"))?;
    let updated = inject_codex_hooks_flag(&content);
    if updated != content {
        fs::write(config_path, updated)
            .map_err(|error| format!("更新 ~/.codex/config.toml 失败: {error}"))?;
    }
    Ok(())
}

fn inject_codex_hooks_flag(content: &str) -> String {
    let mut lines = Vec::new();
    let mut in_features = false;
    let mut inserted = false;

    for line in content.lines() {
        let trimmed = line.trim();
        let is_section = trimmed.starts_with('[') && trimmed.ends_with(']');

        if in_features && is_section && !inserted {
            lines.push("codex_hooks = true".to_string());
            inserted = true;
        }

        if in_features && trimmed.starts_with("codex_hooks") {
            lines.push("codex_hooks = true".to_string());
            inserted = true;
            in_features = true;
            continue;
        }

        lines.push(line.to_string());

        if trimmed == "[features]" {
            in_features = true;
            continue;
        }

        if is_section {
            in_features = false;
        }
    }

    if in_features && !inserted {
        lines.push("codex_hooks = true".to_string());
        inserted = true;
    }

    if inserted {
        format!("{}\n", lines.join("\n"))
    } else if content.trim().is_empty() {
        "[features]\ncodex_hooks = true\n".to_string()
    } else {
        format!("{}\n\n[features]\ncodex_hooks = true\n", content.trim_end())
    }
}

fn ensure_hooks_json(hooks_path: &Path, command: &str) -> Result<(), String> {
    let mut root = if hooks_path.exists() {
        let content = fs::read_to_string(hooks_path)
            .map_err(|error| format!("读取 ~/.codex/hooks.json 失败: {error}"))?;
        serde_json::from_str::<Value>(&content)
            .map_err(|error| format!("解析 ~/.codex/hooks.json 失败: {error}"))?
    } else {
        json!({ "hooks": {} })
    };

    for (event, matcher) in [
        ("SessionStart", Some("startup|resume")),
        ("UserPromptSubmit", None),
        ("PreToolUse", Some("Bash")),
        ("PostToolUse", Some("Bash")),
        ("Stop", None),
    ] {
        ensure_hook_group(&mut root, event, matcher, command);
    }

    let content = serde_json::to_string_pretty(&root)
        .map_err(|error| format!("序列化 ~/.codex/hooks.json 失败: {error}"))?;
    fs::write(hooks_path, content)
        .map_err(|error| format!("写入 ~/.codex/hooks.json 失败: {error}"))
}

fn ensure_hook_group(root: &mut Value, event: &str, matcher: Option<&str>, command: &str) {
    if !root["hooks"][event].is_array() {
        root["hooks"][event] = Value::Array(Vec::new());
    }
    let event_array = root["hooks"][event].as_array_mut().expect("event array");

    let exists = event_array.iter().any(|group| {
        group["hooks"].as_array().map(|hooks| {
            hooks
                .iter()
                .any(|hook| hook["command"].as_str() == Some(command))
        }) == Some(true)
    });
    if exists {
        return;
    }

    let mut group = json!({
        "hooks": [{
            "type": "command",
            "command": command
        }]
    });
    if let Some(matcher) = matcher {
        group["matcher"] = Value::String(matcher.to_string());
    }
    event_array.push(group);
}

fn hook_command(app: &tauri::AppHandle) -> Result<String, String> {
    let script_path = repo_hook_script_path()?;
    let event_log_path = codex_event_log_path(app)?;
    Ok(format!(
        "python3 {} {}",
        shell_quote(script_path.as_os_str().to_string_lossy().as_ref()),
        shell_quote(event_log_path.as_os_str().to_string_lossy().as_ref())
    ))
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn codex_home() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|error| format!("读取 HOME 失败: {error}"))?;
    let path = PathBuf::from(home).join(".codex");
    fs::create_dir_all(&path).map_err(|error| format!("创建 ~/.codex 目录失败: {error}"))?;
    Ok(path)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::inject_codex_hooks_flag;

    #[test]
    fn injects_features_section_when_missing() {
        let updated = inject_codex_hooks_flag("model = \"gpt-5.4\"\n");
        assert!(updated.contains("[features]\ncodex_hooks = true"));
    }

    #[test]
    fn replaces_existing_false_flag() {
        let updated = inject_codex_hooks_flag("[features]\ncodex_hooks = false\n");
        assert!(updated.contains("codex_hooks = true"));
        assert!(!updated.contains("codex_hooks = false"));
    }
}
