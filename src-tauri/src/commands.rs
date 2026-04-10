use crate::codex::{build_workspace_cards, ensure_codex_integration};
use crate::models::{DashboardState, WorkspaceDefinition};
use crate::storage::{
    load_workspace_definitions, sanitize_workspace_definitions,
    save_workspace_definitions as save_defs,
};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const MAIN_WINDOW_LABEL: &str = "main";
const FOCUS_WINDOW_LABEL: &str = "focus";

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

#[tauri::command]
pub fn enter_focus_mode(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(FOCUS_WINDOW_LABEL) {
        window.show().map_err(|error| format!("显示小窗失败: {error}"))?;
        window
            .set_focus()
            .map_err(|error| format!("聚焦小窗失败: {error}"))?;
    } else {
        let main = main_window(&app)?;
        let main_on_close = main.clone();
        let focus = WebviewWindowBuilder::new(
            &app,
            FOCUS_WINDOW_LABEL,
            WebviewUrl::App("index.html?mode=focus".into()),
        )
        .title("工作状态")
        .inner_size(420.0, 320.0)
        .min_inner_size(320.0, 220.0)
        .always_on_top(true)
        .resizable(true)
        .skip_taskbar(false)
        .build()
        .map_err(|error| format!("创建小窗失败: {error}"))?;

        focus.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed | WindowEvent::CloseRequested { .. }) {
                let _ = main_on_close.show();
                let _ = main_on_close.set_focus();
            }
        });
    }

    let main = main_window(&app)?;
    main.hide().map_err(|error| format!("隐藏主窗口失败: {error}"))
}

#[tauri::command]
pub fn exit_focus_mode(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(focus) = app.get_webview_window(FOCUS_WINDOW_LABEL) {
        focus.close().map_err(|error| format!("关闭小窗失败: {error}"))?;
    }

    let main = main_window(&app)?;
    main.show().map_err(|error| format!("显示主窗口失败: {error}"))?;
    main.set_focus()
        .map_err(|error| format!("聚焦主窗口失败: {error}"))
}

fn main_window(app: &tauri::AppHandle) -> Result<tauri::WebviewWindow, String> {
    app.get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "未找到主窗口".to_string())
}
