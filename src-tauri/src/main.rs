#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;
use engine::{EngineManager, EngineStatus};
use std::path::PathBuf;
use tauri::{Manager, State};

#[tauri::command]
async fn engine_status(state: State<'_, EngineManager>) -> Result<EngineStatus, &'static str> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || manager.status())
        .await
        .map_err(|_| "ENGINE_UNAVAILABLE")
}
fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let root = if cfg!(debug_assertions) {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .expect("project root")
                    .to_path_buf()
            } else {
                app.path().app_data_dir()?
            };
            app.manage(EngineManager::new(root));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![engine_status])
        .build(tauri::generate_context!())
        .expect("Doppel shell startup failed");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            handle.state::<EngineManager>().shutdown();
        }
    });
}
