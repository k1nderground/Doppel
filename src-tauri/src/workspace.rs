//! File access is authorized by native pickers, a connected folder, or an OS drop.
use crate::engine::EngineManager;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::{
    ipc::{InvokeBody, Request},
    AppHandle, State,
};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;
const IMAGE_EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp"];
#[derive(Clone)]
pub struct Workspace {
    pub session: PathBuf,
    persisted: PathBuf,
    roots: Arc<Mutex<Vec<PathBuf>>>,
    drops: Arc<Mutex<HashSet<PathBuf>>>,
}
#[derive(Serialize)]
pub struct Folder {
    path: PathBuf,
    name: String,
    available: bool,
}
#[derive(Serialize)]
pub struct Entry {
    path: PathBuf,
    name: String,
    directory: bool,
}
fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
fn image_path(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}
impl Workspace {
    pub fn new(cache: PathBuf, data: PathBuf) -> std::io::Result<Self> {
        let base = cache.join("doppel-session");
        fs::create_dir_all(&base)?;
        // The application is single-instance. Remove only older session directories created by Doppel.
        if let Ok(entries) = fs::read_dir(&base) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.len() == 32
                    && name.bytes().all(|c| c.is_ascii_hexdigit())
                    && entry.file_type().is_ok_and(|f| f.is_dir())
                {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
        let session = base.join(Uuid::new_v4().simple().to_string());
        fs::create_dir(&session)?;
        fs::create_dir_all(&data)?;
        let persisted = data.join("folders.json");
        let roots = fs::read(&persisted)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<PathBuf>>(&bytes).ok())
            .unwrap_or_default();
        Ok(Self {
            session,
            persisted,
            roots: Arc::new(Mutex::new(roots)),
            drops: Arc::new(Mutex::new(HashSet::new())),
        })
    }
    pub fn shutdown(&self) {
        let _ = fs::remove_dir_all(&self.session);
    }
    fn roots(&self) -> Vec<Folder> {
        self.roots
            .lock()
            .map(|roots| {
                roots
                    .iter()
                    .map(|p| Folder {
                        path: p.clone(),
                        name: display_name(p),
                        available: p.is_dir(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn persist(&self, roots: &[PathBuf]) -> Result<(), &'static str> {
        let temp = self.persisted.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec(roots).map_err(|_| "FOLDER_SAVE")?)
            .map_err(|_| "FOLDER_SAVE")?;
        fs::rename(temp, &self.persisted).map_err(|_| "FOLDER_SAVE")
    }
    fn add(&self, path: PathBuf) -> Result<Vec<Folder>, &'static str> {
        let path = path.canonicalize().map_err(|_| "FOLDER_UNAVAILABLE")?;
        if !path.is_dir() {
            return Err("FOLDER_UNAVAILABLE");
        }
        let mut roots = self.roots.lock().map_err(|_| "FOLDER_LOCK")?;
        if !roots.contains(&path) {
            if roots.len() >= 64 {
                return Err("FOLDER_LIMIT");
            }
            roots.push(path);
            self.persist(&roots)?;
        }
        drop(roots);
        Ok(self.roots())
    }
    fn remove(&self, path: &Path) -> Result<Vec<Folder>, &'static str> {
        let mut roots = self.roots.lock().map_err(|_| "FOLDER_LOCK")?;
        roots.retain(|p| p != path);
        self.persist(&roots)?;
        drop(roots);
        Ok(self.roots())
    }
    fn allowed_folder(&self, path: &Path) -> Result<PathBuf, &'static str> {
        let canonical = path.canonicalize().map_err(|_| "FOLDER_UNAVAILABLE")?;
        let roots = self.roots.lock().map_err(|_| "FOLDER_LOCK")?;
        if roots
            .iter()
            .filter_map(|root| root.canonicalize().ok())
            .any(|root| canonical.starts_with(root))
        {
            Ok(canonical)
        } else {
            Err("PATH_NOT_GRANTED")
        }
    }
    pub fn accept_drop(&self, paths: &[PathBuf]) {
        if let Ok(mut drops) = self.drops.lock() {
            drops.clear();
            for path in paths.iter().take(16) {
                if let Ok(path) = path.canonicalize() {
                    if image_path(&path) {
                        drops.insert(path);
                    }
                }
            }
        }
    }
    fn approved_image(&self, path: &Path) -> Result<PathBuf, &'static str> {
        let canonical = path.canonicalize().map_err(|_| "IMAGE_UNAVAILABLE")?;
        if !image_path(&canonical) {
            return Err("INVALID_IMAGE");
        }
        if self
            .drops
            .lock()
            .map_err(|_| "FOLDER_LOCK")?
            .remove(&canonical)
        {
            return Ok(canonical);
        }
        self.allowed_folder(&canonical)
    }
    fn entries(&self, path: &Path) -> Result<Vec<Entry>, &'static str> {
        let folder = self.allowed_folder(path)?;
        if !folder.is_dir() {
            return Err("FOLDER_UNAVAILABLE");
        }
        let mut result = Vec::new();
        for entry in fs::read_dir(folder)
            .map_err(|_| "FOLDER_UNAVAILABLE")?
            .flatten()
            .take(5000)
        {
            let path = entry.path();
            if path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
                || self.allowed_folder(&path).is_err()
            {
                continue;
            }
            if path.is_dir() || image_path(&path) {
                result.push(Entry {
                    name: display_name(&path),
                    directory: path.is_dir(),
                    path,
                });
            }
        }
        result.sort_by(|a, b| {
            b.directory
                .cmp(&a.directory)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(result)
    }
}
fn load(engine: &EngineManager, path: PathBuf) -> Result<Value, &'static str> {
    if !image_path(&path) {
        return Err("INVALID_IMAGE");
    }
    engine.model_action("open_image", json!({"path":path}), |_| {})
}
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, &'static str> + Send + 'static,
) -> Result<T, &'static str> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "WORKSPACE_UNAVAILABLE")?
}
#[tauri::command]
pub async fn pick_image(
    app: AppHandle,
    engine: State<'_, EngineManager>,
) -> Result<Option<Value>, &'static str> {
    let engine = engine.inner().clone();
    blocking(move || {
        let path = app
            .dialog()
            .file()
            .add_filter("Images", &IMAGE_EXTENSIONS)
            .blocking_pick_file();
        match path {
            None => Ok(None),
            Some(p) => load(&engine, p.into_path().map_err(|_| "INVALID_IMAGE")?).map(Some),
        }
    })
    .await
}
#[tauri::command]
pub async fn open_granted_image(
    workspace: State<'_, Workspace>,
    engine: State<'_, EngineManager>,
    path: PathBuf,
) -> Result<Value, &'static str> {
    let ws = workspace.inner().clone();
    let engine = engine.inner().clone();
    blocking(move || load(&engine, ws.approved_image(&path)?)).await
}
#[tauri::command]
pub async fn list_folders(workspace: State<'_, Workspace>) -> Result<Vec<Folder>, &'static str> {
    let ws = workspace.inner().clone();
    blocking(move || Ok(ws.roots())).await
}
#[tauri::command]
pub async fn add_folder(
    app: AppHandle,
    workspace: State<'_, Workspace>,
) -> Result<Vec<Folder>, &'static str> {
    let ws = workspace.inner().clone();
    blocking(move || match app.dialog().file().blocking_pick_folder() {
        Some(p) => ws.add(p.into_path().map_err(|_| "FOLDER_UNAVAILABLE")?),
        None => Ok(ws.roots()),
    })
    .await
}
#[tauri::command]
pub async fn remove_folder(
    workspace: State<'_, Workspace>,
    path: PathBuf,
) -> Result<Vec<Folder>, &'static str> {
    let ws = workspace.inner().clone();
    blocking(move || ws.remove(&path)).await
}
#[tauri::command]
pub async fn list_folder(
    workspace: State<'_, Workspace>,
    path: PathBuf,
) -> Result<Vec<Entry>, &'static str> {
    let ws = workspace.inner().clone();
    blocking(move || ws.entries(&path)).await
}
#[tauri::command]
pub async fn thumbnail(
    workspace: State<'_, Workspace>,
    engine: State<'_, EngineManager>,
    path: PathBuf,
    size: u32,
) -> Result<Value, &'static str> {
    let ws = workspace.inner().clone();
    let engine = engine.inner().clone();
    blocking(move || {
        let path = ws.allowed_folder(&path)?;
        if !image_path(&path) {
            return Err("INVALID_IMAGE");
        }
        engine.model_action(
            "thumbnail",
            json!({"path":path,"size":size.clamp(64,384)}),
            |_| {},
        )
    })
    .await
}
#[tauri::command]
pub async fn capture_camera(
    workspace: State<'_, Workspace>,
    engine: State<'_, EngineManager>,
    request: Request<'_>,
) -> Result<Value, &'static str> {
    let raw = match request.body() {
        InvokeBody::Raw(raw)
            if raw.len() <= 20 * 1024 * 1024 && raw.starts_with(b"\x89PNG\r\n\x1a\n") =>
        {
            raw.clone()
        }
        _ => return Err("INVALID_IMAGE"),
    };
    let ws = workspace.inner().clone();
    let engine = engine.inner().clone();
    blocking(move || {
        let path = ws
            .session
            .join(format!("capture-{}.png", Uuid::new_v4().simple()));
        fs::write(&path, raw).map_err(|_| "IMAGE_WRITE_FAILED")?;
        let result = load(&engine, path.clone());
        let _ = fs::remove_file(path);
        result
    })
    .await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_grants_do_not_escape_or_delete() {
        let root = std::env::temp_dir().join(format!("doppel-test-{}", Uuid::new_v4()));
        let allowed = root.join("allowed");
        let other = root.join("other");
        fs::create_dir_all(&allowed).unwrap();
        fs::create_dir_all(&other).unwrap();
        let target = other.join("test.png");
        fs::write(&target, b"test").unwrap();
        let ws = Workspace::new(root.join("cache"), root.join("data")).unwrap();
        ws.add(allowed.clone()).unwrap();
        assert!(ws.allowed_folder(&allowed).is_ok());
        assert!(ws.allowed_folder(&target).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&target, allowed.join("escape.png")).unwrap();
            assert!(ws.allowed_folder(&allowed.join("escape.png")).is_err());
        }
        ws.remove(&allowed.canonicalize().unwrap()).unwrap();
        assert!(target.exists());
        ws.shutdown();
        assert!(!ws.session.exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[tauri::command]
pub async fn detect_faces(
    engine: State<'_, EngineManager>,
    image_id: String,
    revision: u64,
    roi: Option<[u32; 4]>,
) -> Result<Value, &'static str> {
    let engine = engine.inner().clone();
    blocking(move || {
        engine.model_action(
            "detect_faces",
            json!({"imageId":image_id,"revision":revision,"roi":roi}),
            |_| {},
        )
    })
    .await
}

#[tauri::command]
pub async fn save_result(
    app: AppHandle,
    engine: State<'_, EngineManager>,
    image_id: String,
    name: String,
    format: String,
) -> Result<Option<Value>, &'static str> {
    let engine = engine.inner().clone();
    blocking(move || {
        let clean = Path::new(&name)
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("Doppel");
        let extension = if IMAGE_EXTENSIONS.contains(&format.as_str()) {
            format.as_str()
        } else {
            "png"
        };
        let suggested = format!("{clean}-doppel.{extension}");
        let Some(path) = app
            .dialog()
            .file()
            .add_filter("Image", &IMAGE_EXTENSIONS)
            .set_file_name(suggested)
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let destination = path.into_path().map_err(|_| "EXPORT_FAILED")?;
        engine
            .model_action(
                "export_result",
                json!({"imageId":image_id,"destination":destination}),
                |_| {},
            )
            .map(Some)
    })
    .await
}
#[tauri::command]
pub async fn prune_session(
    engine: State<'_, EngineManager>,
    keep: Vec<String>,
) -> Result<Value, &'static str> {
    let engine = engine.inner().clone();
    blocking(move || engine.model_action("prune_session", json!({"keep":keep}), |_| {})).await
}
