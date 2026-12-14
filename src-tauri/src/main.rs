#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;
mod runtime;
use engine::{EngineManager, EngineStatus};
use std::path::PathBuf;
use tauri::{Emitter, Manager, State};

#[tauri::command]
async fn engine_status(state: State<'_, EngineManager>) -> Result<EngineStatus, &'static str> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || manager.status())
        .await
        .map_err(|_| "ENGINE_UNAVAILABLE")
}
#[tauri::command]
async fn model_action(
    app: tauri::AppHandle,
    state: State<'_, EngineManager>,
    action: String,
    bundle: Option<String>,
    restoration: Option<bool>,
) -> Result<serde_json::Value, &'static str> {
    let method = match action.as_str() {
        "list" => "list_bundles",
        "install" => "install_bundle",
        "select" => "select_bundle",
        "remove" => "remove_bundle",
        _ => return Err("INVALID_REQUEST"),
    };
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        manager.model_action(
            method,
            serde_json::json!({"bundle":bundle,"restoration":restoration}),
            |progress| {
                let _ = app.emit("model-download", progress);
            },
        )
    })
    .await
    .map_err(|_| "ENGINE_UNAVAILABLE")?
}
#[tauri::command]
async fn repair_runtime(state: State<'_, EngineManager>) -> Result<EngineStatus, &'static str> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || manager.repair())
        .await
        .map_err(|_| "ENGINE_UNAVAILABLE")
}
fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let resources = app.path().resource_dir()?.join("runtime");
            if resources.join("uv").is_file() {
                app.manage(EngineManager::packaged(
                    app.path().app_data_dir()?,
                    resources,
                ));
            } else if cfg!(debug_assertions) {
                let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .expect("project root")
                    .to_path_buf();
                app.manage(EngineManager::new(root));
            } else {
                app.manage(EngineManager::packaged(
                    app.path().app_data_dir()?,
                    resources,
                ));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            engine_status,
            model_action,
            repair_runtime
        ])
        .build(tauri::generate_context!())
        .expect("Doppel shell startup failed");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            handle.state::<EngineManager>().shutdown();
        }
    });
}
