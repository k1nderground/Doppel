#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod aux;
mod engine;
use aux::*;
mod jobs;
mod native_menu;
use jobs::*;
use native_menu::set_menu_language;
mod runtime;
mod updates;
mod workspace;
use engine::{EngineManager, EngineStatus};
use std::path::PathBuf;
use tauri::{Emitter, Manager, State};
use updates::*;
use workspace::*;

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
#[tauri::command]
fn toggle_fullscreen(app: tauri::AppHandle, enabled: bool) -> Result<(), &'static str> {
    app.get_webview_window("main")
        .ok_or("WINDOW_UNAVAILABLE")?
        .set_fullscreen(enabled)
        .map_err(|_| "WINDOW_UNAVAILABLE")
}
fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if ["open", "save", "history", "settings", "undo", "redo"].contains(&id) {
                let _ = app.emit_to("main", "menu-action", id.to_string());
            }
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    window.app_handle().exit(0);
                }
                // Tauri routes drops on a normal WebviewWindow to WindowEvent;
                // embedded child webviews use WebviewEvent instead.
                if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop {
                    paths,
                    position,
                    ..
                }) = event
                {
                    window.state::<Workspace>().accept_drop(paths);
                    let _ = window.emit_to(
                        "main",
                        "doppel-drop",
                        serde_json::json!({"paths": paths, "x": position.x, "y": position.y}),
                    );
                }
            }
        })
        .on_webview_event(|view, event| {
            if let tauri::WebviewEvent::DragDrop(tauri::DragDropEvent::Drop {
                paths,
                position,
                ..
            }) = event
            {
                view.state::<Workspace>().accept_drop(paths);
                let _ = view.emit(
                    "doppel-drop",
                    serde_json::json!({"paths":paths,"x":position.x,"y":position.y}),
                );
            }
        })
        .setup(|app| {
            let resources = app.path().resource_dir()?.join("runtime");
            let workspace =
                Workspace::new(app.path().app_cache_dir()?, app.path().app_data_dir()?)?;
            let session = workspace.session.clone();
            app.manage(workspace);
            app.manage(Jobs::default());
            app.manage(Auxiliary::default());
            app.manage(Updates::default());
            if resources.join("uv").is_file() {
                app.manage(
                    EngineManager::packaged(app.path().app_data_dir()?, resources)
                        .with_session(session.clone()),
                );
            } else if cfg!(debug_assertions) {
                let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .expect("project root")
                    .to_path_buf();
                app.manage(EngineManager::new(root).with_session(session));
            } else {
                app.manage(
                    EngineManager::packaged(app.path().app_data_dir()?, resources)
                        .with_session(session.clone()),
                );
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            engine_status,
            model_action,
            repair_runtime,
            pick_image,
            open_granted_image,
            list_folders,
            add_folder,
            remove_folder,
            list_folder,
            thumbnail,
            capture_camera,
            detect_faces,
            start_job,
            cancel_job,
            save_result,
            prune_session,
            toggle_fullscreen,
            update_aux,
            get_aux,
            open_aux,
            aux_action,
            close_aux,
            check_update,
            install_update,
            cancel_update,
            rollback_update,
            restart_app,
            set_menu_language
        ])
        .build(tauri::generate_context!())
        .expect("Doppel shell startup failed");
    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            handle
                .state::<Jobs>()
                .shutdown(&handle.state::<Workspace>());
            if handle.state::<EngineManager>().shutdown() {
                handle.state::<Workspace>().shutdown();
            }
        }
    });
}
