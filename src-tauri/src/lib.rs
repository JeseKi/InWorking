use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Manager;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceDefinition {
    id: String,
    name: String,
    roots: Vec<String>,
}

#[derive(Clone)]
struct SessionSeed {
    cwd: String,
    agent_type: &'static str,
    session_id: String,
    state: &'static str,
    turn_state: String,
    last_event: &'static str,
    last_activity_seconds_ago: u64,
    current_command: Option<String>,
    heartbeat_fresh: bool,
    current_task: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DemoSnapshot {
    generated_at: u64,
    rules: Vec<String>,
    summary: Summary,
    workspaces: Vec<WorkspaceCard>,
    events: Vec<ActivityEvent>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    total_workspaces: usize,
    working_workspaces: usize,
    active_sessions: usize,
    waiting_sessions: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceCard {
    id: String,
    name: String,
    roots: Vec<String>,
    status: String,
    current_task: Option<String>,
    active_agent_count: usize,
    last_activity_seconds_ago: u64,
    status_reason: String,
    sessions: Vec<AgentSessionView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentSessionView {
    session_id: String,
    agent_type: String,
    state: String,
    turn_state: String,
    last_event: String,
    last_activity_seconds_ago: u64,
    cwd: String,
    matched_root: String,
    current_command: Option<String>,
    heartbeat_fresh: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActivityEvent {
    workspace_name: String,
    session_id: String,
    label: String,
    kind: String,
    seconds_ago: u64,
}

#[derive(Clone)]
struct SessionMatch<'a> {
    session: &'a SessionSeed,
    matched_root: String,
}

#[tauri::command]
fn get_workspace_definitions(app: tauri::AppHandle) -> Result<Vec<WorkspaceDefinition>, String> {
    load_workspace_definitions(&app)
}

#[tauri::command]
fn save_workspace_definitions(
    app: tauri::AppHandle,
    definitions: Vec<WorkspaceDefinition>,
) -> Result<Vec<WorkspaceDefinition>, String> {
    let sanitized = sanitize_workspace_definitions(definitions)?;
    save_workspace_definitions_to_disk(&app, &sanitized)?;
    Ok(sanitized)
}

#[tauri::command]
fn get_demo_snapshot(app: tauri::AppHandle) -> Result<DemoSnapshot, String> {
    let generated_at = unix_now();
    let phase = ((generated_at / 12) % 3) as usize;
    let workspace_definitions = load_workspace_definitions(&app)?;
    let sessions = demo_sessions(phase, &workspace_definitions);
    let workspaces = build_workspaces(&workspace_definitions, &sessions);

    let active_sessions = workspaces
        .iter()
        .map(|workspace| {
            workspace
                .sessions
                .iter()
                .filter(|session| session.state == "working")
                .count()
        })
        .sum();
    let waiting_sessions = workspaces
        .iter()
        .map(|workspace| {
            workspace
                .sessions
                .iter()
                .filter(|session| session.state == "waiting_input")
                .count()
        })
        .sum();
    let working_workspaces = workspaces
        .iter()
        .filter(|workspace| workspace.status == "working")
        .count();

    Ok(DemoSnapshot {
        generated_at,
        rules: vec![
            "Workspace 由一个或多个目录组成；只要任一目录下存在 working 的 Codex session，就视为工作中。"
                .to_string(),
            "SessionStart 只说明 Codex 打开了，不自动算 working；UserPromptSubmit / PreToolUse / PostToolUse 才会进入 working。"
                .to_string(),
            "Stop 或长时间无活动会退回 waiting_input，因此 workspace 重新显示为空闲。".to_string(),
        ],
        summary: Summary {
            total_workspaces: workspace_definitions.len(),
            working_workspaces,
            active_sessions,
            waiting_sessions,
        },
        events: build_events(&workspaces),
        workspaces,
    })
}

fn load_workspace_definitions(app: &tauri::AppHandle) -> Result<Vec<WorkspaceDefinition>, String> {
    let config_path = workspace_config_path(app)?;
    if !config_path.exists() {
        let defaults = default_workspace_definitions();
        save_workspace_definitions_to_disk(app, &defaults)?;
        return Ok(defaults);
    }

    let content = fs::read_to_string(&config_path)
        .map_err(|error| format!("Failed to read workspace config: {error}"))?;
    let parsed: Vec<WorkspaceDefinition> = serde_json::from_str(&content)
        .map_err(|error| format!("Failed to parse workspace config: {error}"))?;
    sanitize_workspace_definitions(parsed)
}

fn save_workspace_definitions_to_disk(
    app: &tauri::AppHandle,
    definitions: &[WorkspaceDefinition],
) -> Result<(), String> {
    let config_path = workspace_config_path(app)?;
    let content = serde_json::to_string_pretty(definitions)
        .map_err(|error| format!("Failed to serialize workspace config: {error}"))?;
    fs::write(&config_path, content)
        .map_err(|error| format!("Failed to write workspace config: {error}"))
}

fn workspace_config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Failed to resolve app config dir: {error}"))?;
    fs::create_dir_all(&config_dir)
        .map_err(|error| format!("Failed to create app config dir: {error}"))?;
    Ok(config_dir.join("workspace-definitions.json"))
}

fn sanitize_workspace_definitions(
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
            return Err("Workspace id cannot be empty.".to_string());
        }
        if !ids.insert(id.clone()) {
            return Err(format!("Workspace id `{id}` is duplicated."));
        }
        if name.is_empty() {
            return Err("Workspace name cannot be empty.".to_string());
        }
        if roots.is_empty() {
            return Err(format!(
                "Workspace `{name}` must include at least one directory."
            ));
        }

        sanitized.push(WorkspaceDefinition { id, name, roots });
    }

    Ok(sanitized)
}

fn default_workspace_definitions() -> Vec<WorkspaceDefinition> {
    vec![
        WorkspaceDefinition {
            id: "alpha".to_string(),
            name: "Alpha API".to_string(),
            roots: vec![
                "/workspaces/alpha-api".to_string(),
                "/workspaces/shared/auth-kit".to_string(),
            ],
        },
        WorkspaceDefinition {
            id: "beta".to_string(),
            name: "Beta Console".to_string(),
            roots: vec!["/workspaces/beta-console".to_string()],
        },
        WorkspaceDefinition {
            id: "gamma".to_string(),
            name: "Gamma Observer".to_string(),
            roots: vec![
                "/workspaces/gamma-observer".to_string(),
                "/workspaces/shared/observer-core".to_string(),
            ],
        },
        WorkspaceDefinition {
            id: "delta".to_string(),
            name: "Delta Shell".to_string(),
            roots: vec!["/workspaces/delta-shell".to_string()],
        },
    ]
}

fn demo_sessions(phase: usize, definitions: &[WorkspaceDefinition]) -> Vec<SessionSeed> {
    const ACTIVE_EVENTS: [&str; 3] = ["UserPromptSubmit", "PreToolUse", "PostToolUse"];
    const ACTIVE_TASKS: [&str; 6] = [
        "重构 hooks 事件聚合",
        "修正 workspace 忙闲判定",
        "补一轮调度面板测试",
        "整理 observer service",
        "跑 codex session 集成验证",
        "接入目录归属规则",
    ];
    const ACTIVE_COMMANDS: [&str; 6] = [
        "pnpm test src/routes/workspaces.spec.ts",
        "cargo test scheduler_state",
        "pnpm tauri dev",
        "cargo fmt --check",
        "pnpm vitest src/observer",
        "cargo test hook_ingest -- --nocapture",
    ];
    const WAITING_TASKS: [&str; 4] = [
        "等待下一轮用户提示词",
        "等待确认目录映射方案",
        "等待补充 hooks 配置",
        "等待批准继续重构",
    ];
    const WAITING_EVENTS: [&str; 3] = ["Stop", "SessionStart", "Stop"];

    definitions
        .iter()
        .enumerate()
        .flat_map(|(index, workspace)| {
            let primary_root = workspace.roots[index % workspace.roots.len()].clone();
            let alternate_root = workspace.roots[(index + phase) % workspace.roots.len()].clone();
            let active = (index + phase) % 3 != 1;
            let active_event = ACTIVE_EVENTS[(index + phase) % ACTIVE_EVENTS.len()];
            let waiting_event = WAITING_EVENTS[(index + phase) % WAITING_EVENTS.len()];
            let active_task = ACTIVE_TASKS[(index + phase) % ACTIVE_TASKS.len()].to_string();
            let waiting_task = WAITING_TASKS[(index + phase) % WAITING_TASKS.len()].to_string();
            let active_command =
                ACTIVE_COMMANDS[(index + phase) % ACTIVE_COMMANDS.len()].to_string();
            let active_age = 4 + ((index * 3 + phase * 5) % 9) as u64;
            let waiting_age = 35 + ((index * 17 + phase * 11) % 70) as u64;

            let mut sessions = vec![if active {
                SessionSeed {
                    cwd: path_with_child(&alternate_root, "demo/active"),
                    agent_type: "codex",
                    session_id: format!("codex-{}-{:03}", workspace.id, 200 + index + phase),
                    state: "working",
                    turn_state: format!("turn_{}_{}", workspace.id, 200 + index + phase),
                    last_event: active_event,
                    last_activity_seconds_ago: active_age,
                    current_command: Some(active_command),
                    heartbeat_fresh: true,
                    current_task: active_task,
                }
            } else {
                SessionSeed {
                    cwd: path_with_child(&alternate_root, "demo/waiting"),
                    agent_type: "codex",
                    session_id: format!("codex-{}-{:03}", workspace.id, 200 + index + phase),
                    state: "waiting_input",
                    turn_state: format!("turn_{}_{}", workspace.id, 200 + index + phase),
                    last_event: waiting_event,
                    last_activity_seconds_ago: waiting_age,
                    current_command: None,
                    heartbeat_fresh: true,
                    current_task: waiting_task,
                }
            }];

            if workspace.roots.len() > 1 || index % 2 == 0 {
                sessions.push(SessionSeed {
                    cwd: path_with_child(&primary_root, "demo/secondary"),
                    agent_type: "codex",
                    session_id: format!("codex-{}-{:03}", workspace.id, 100 + index),
                    state: "waiting_input",
                    turn_state: format!("turn_{}_{}", workspace.id, 100 + index),
                    last_event: "Stop",
                    last_activity_seconds_ago: waiting_age + 18,
                    current_command: None,
                    heartbeat_fresh: true,
                    current_task: "上一轮任务已结束".to_string(),
                });
            }

            sessions
        })
        .collect()
}

fn build_workspaces(
    definitions: &[WorkspaceDefinition],
    sessions: &[SessionSeed],
) -> Vec<WorkspaceCard> {
    let mut grouped = BTreeMap::<String, Vec<SessionMatch>>::new();

    for session in sessions {
        if let Some((workspace_id, matched_root)) =
            match_workspace_for_cwd(&session.cwd, definitions)
        {
            grouped.entry(workspace_id).or_default().push(SessionMatch {
                session,
                matched_root,
            });
        }
    }

    definitions
        .iter()
        .map(|workspace| {
            let mut matches = grouped.remove(&workspace.id).unwrap_or_default();
            matches.sort_by_key(|entry| entry.session.last_activity_seconds_ago);

            let active_agent_count = matches
                .iter()
                .filter(|entry| entry.session.state == "working")
                .count();
            let waiting_sessions = matches
                .iter()
                .filter(|entry| entry.session.state == "waiting_input")
                .count();
            let last_activity_seconds_ago = matches
                .first()
                .map(|entry| entry.session.last_activity_seconds_ago)
                .unwrap_or(300);
            let current_task = matches
                .iter()
                .find(|entry| entry.session.state == "working")
                .map(|entry| entry.session.current_task.clone());
            let status = if active_agent_count > 0 {
                "working"
            } else {
                "idle"
            };
            let status_reason = if active_agent_count > 0 {
                format!(
                    "{} working session(s) matched this workspace by directory prefix. Any matched root can make the workspace busy.",
                    active_agent_count
                )
            } else if waiting_sessions > 0 {
                format!(
                    "{} session(s) matched the configured directories, but all of them are waiting_input after Stop or inactivity.",
                    waiting_sessions
                )
            } else {
                "No Codex session cwd is currently under the configured directories.".to_string()
            };

            WorkspaceCard {
                id: workspace.id.clone(),
                name: workspace.name.clone(),
                roots: workspace.roots.clone(),
                status: status.to_string(),
                current_task,
                active_agent_count,
                last_activity_seconds_ago,
                status_reason,
                sessions: matches
                    .into_iter()
                    .map(|entry| AgentSessionView {
                        session_id: entry.session.session_id.clone(),
                        agent_type: entry.session.agent_type.to_string(),
                        state: entry.session.state.to_string(),
                        turn_state: entry.session.turn_state.clone(),
                        last_event: entry.session.last_event.to_string(),
                        last_activity_seconds_ago: entry.session.last_activity_seconds_ago,
                        cwd: entry.session.cwd.clone(),
                        matched_root: entry.matched_root,
                        current_command: entry.session.current_command.clone(),
                        heartbeat_fresh: entry.session.heartbeat_fresh,
                    })
                    .collect(),
            }
        })
        .collect()
}

fn build_events(workspaces: &[WorkspaceCard]) -> Vec<ActivityEvent> {
    let mut events: Vec<ActivityEvent> = workspaces
        .iter()
        .flat_map(|workspace| {
            workspace.sessions.iter().map(|session| ActivityEvent {
                workspace_name: workspace.name.clone(),
                session_id: session.session_id.clone(),
                label: format!("{} -> {}", session.last_event, session.matched_root),
                kind: match session.last_event.as_str() {
                    "Stop" | "SessionEnd" => "stop".to_string(),
                    _ => match session.state.as_str() {
                        "working" => "activity".to_string(),
                        "waiting_input" => "waiting".to_string(),
                        _ => "stop".to_string(),
                    },
                },
                seconds_ago: session.last_activity_seconds_ago,
            })
        })
        .collect();

    events.sort_by_key(|event| event.seconds_ago);
    events
}

fn match_workspace_for_cwd(
    cwd: &str,
    definitions: &[WorkspaceDefinition],
) -> Option<(String, String)> {
    let normalized_cwd = normalize_path(cwd);
    let mut best_match: Option<(String, String, usize)> = None;

    for workspace in definitions {
        for root in &workspace.roots {
            if path_matches(&normalized_cwd, root) {
                let root_len = normalize_path(root).len();
                if best_match
                    .as_ref()
                    .map(|(_, _, best_root_len)| root_len > *best_root_len)
                    .unwrap_or(true)
                {
                    best_match = Some((workspace.id.clone(), normalize_path(root), root_len));
                }
            }
        }
    }

    best_match.map(|(workspace_id, root, _)| (workspace_id, root))
}

fn normalize_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed == "/" {
        return "/".to_string();
    }

    trimmed.trim_end_matches('/').to_string()
}

fn path_matches(cwd: &str, root: &str) -> bool {
    let normalized_root = normalize_path(root);
    if normalized_root == "/" {
        return cwd.starts_with('/');
    }

    cwd == normalized_root || cwd.starts_with(&format!("{normalized_root}/"))
}

fn path_with_child(root: &str, child: &str) -> String {
    let base = normalize_path(root);
    format!("{base}/{child}")
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_demo_snapshot,
            get_workspace_definitions,
            save_workspace_definitions
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
