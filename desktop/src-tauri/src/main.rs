#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use sps_forge_core::{classify_command, oom_watchdog, os_sandbox_backend, CommandDecision, OomStatus, PermissionMode};
use tauri::{LogicalSize, Manager, Size, WebviewWindow};

#[tauri::command]
fn forge_get_sandbox_backend() -> &'static str {
    os_sandbox_backend()
}

#[tauri::command]
fn forge_classify_cmd(cmd: String, mode: String) -> &'static str {
    let pm = match mode.as_str() {
        "manual" => PermissionMode::Manual,
        "full_auto" => PermissionMode::FullAuto,
        _ => PermissionMode::SafeAuto,
    };
    match classify_command(&cmd, pm) {
        CommandDecision::Allow => "allow",
        CommandDecision::AskUser => "ask",
        CommandDecision::Block => "block",
    }
}

#[tauri::command]
fn forge_oom_check(avail_mb: u64, model_mb: u64, ctx_tokens: u64, reserve_mb: u64) -> &'static str {
    match oom_watchdog(avail_mb, model_mb, ctx_tokens, reserve_mb) {
        OomStatus::Ok => "ok",
        OomStatus::Warning => "warn",
        OomStatus::Block => "block",
    }
}

/// Real OS window transition for Do Live mode: shrinks to a floating always-on-top bar.
#[tauri::command]
fn forge_enter_do_live(window: WebviewWindow) -> Result<(), String> {
    window.set_always_on_top(true).map_err(|e| e.to_string())?;
    window.set_decorations(false).map_err(|e| e.to_string())?;
    window
        .set_size(Size::Logical(LogicalSize { width: 780.0, height: 158.0 }))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Restore full standalone desktop window when leaving Do Live mode.
#[tauri::command]
fn forge_exit_do_live(window: WebviewWindow) -> Result<(), String> {
    window.set_always_on_top(false).map_err(|e| e.to_string())?;
    window.set_decorations(true).map_err(|e| e.to_string())?;
    window
        .set_size(Size::Logical(LogicalSize { width: 1320.0, height: 840.0 }))
        .map_err(|e| e.to_string())?;
    let _ = window.center();
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_title("SPS Forge — Standalone Desktop");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            forge_get_sandbox_backend,
            forge_classify_cmd,
            forge_oom_check,
            forge_enter_do_live,
            forge_exit_do_live,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SPS Forge desktop application");
}
