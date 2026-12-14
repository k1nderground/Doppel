use serde_json::{json, Value};
use std::{collections::HashMap, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
#[derive(Default)]
pub struct Auxiliary(Mutex<HashMap<String, Value>>);
fn kind_valid(kind: &str) -> bool {
    matches!(kind, "settings" | "history")
}
#[tauri::command]
pub fn update_aux(
    app: AppHandle,
    state: State<'_, Auxiliary>,
    kind: String,
    data: Value,
) -> Result<(), &'static str> {
    if !kind_valid(&kind)
        || serde_json::to_vec(&data).map_err(|_| "INVALID_AUX")?.len() > 256 * 1024
    {
        return Err("INVALID_AUX");
    }
    state
        .0
        .lock()
        .map_err(|_| "AUX_LOCK")?
        .insert(kind.clone(), data.clone());
    if let Some(window) = app.get_webview_window(&kind) {
        if let Some(title) = data.get("title").and_then(Value::as_str) {
            let _ = window.set_title(title);
        }
        let _ = app.emit_to(kind.as_str(), "aux-state", data);
    }
    Ok(())
}
#[tauri::command]
pub fn get_aux(state: State<'_, Auxiliary>, kind: String) -> Result<Value, &'static str> {
    if !kind_valid(&kind) {
        return Err("INVALID_AUX");
    }
    Ok(state
        .0
        .lock()
        .map_err(|_| "AUX_LOCK")?
        .get(&kind)
        .cloned()
        .unwrap_or(Value::Null))
}
#[tauri::command]
pub async fn open_aux(app: AppHandle, kind: String, title: String) -> Result<bool, &'static str> {
    if !kind_valid(&kind) {
        return Err("INVALID_AUX");
    }
    if let Some(window) = app.get_webview_window(&kind) {
        window.show().map_err(|_| "WINDOW_UNAVAILABLE")?;
        window.set_focus().map_err(|_| "WINDOW_UNAVAILABLE")?;
        return Ok(true);
    }
    let url = WebviewUrl::App(format!("index.html?window={kind}").into());
    WebviewWindowBuilder::new(&app, &kind, url)
        .title(title)
        .inner_size(460., if kind == "history" { 600. } else { 560. })
        .min_inner_size(360., 350.)
        .build()
        .map_err(|_| "WINDOW_UNAVAILABLE")?;
    Ok(true)
}
#[tauri::command]
pub fn aux_action(app: AppHandle, kind: String, action: Value) -> Result<(), &'static str> {
    if !kind_valid(&kind)
        || serde_json::to_vec(&action)
            .map_err(|_| "INVALID_AUX")?
            .len()
            > 8192
    {
        return Err("INVALID_AUX");
    }
    app.emit_to("main", "aux-action", json!({"kind":kind,"action":action}))
        .map_err(|_| "WINDOW_UNAVAILABLE")
}
#[tauri::command]
pub fn close_aux(app: AppHandle, kind: String) -> Result<(), &'static str> {
    if !kind_valid(&kind) {
        return Err("INVALID_AUX");
    }
    if let Some(window) = app.get_webview_window(&kind) {
        window.close().map_err(|_| "WINDOW_UNAVAILABLE")?;
    }
    Ok(())
}
