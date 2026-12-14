//! One job at a time; cancellation bypasses the neural worker's request mutex.
use crate::{engine::EngineManager, workspace::Workspace};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;
#[derive(Clone, Default)]
pub struct Jobs {
    active: Arc<Mutex<Option<String>>>,
}
struct Guard {
    jobs: Jobs,
    id: String,
    marker: PathBuf,
}
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.marker);
        if let Ok(mut active) = self.jobs.active.lock() {
            if active.as_ref() == Some(&self.id) {
                *active = None;
            }
        }
    }
}
fn valid_id(id: &str) -> Result<String, &'static str> {
    let id = Uuid::parse_str(id).map_err(|_| "INVALID_JOB")?.to_string();
    Ok(id)
}
impl Jobs {
    pub fn is_active(&self) -> bool {
        self.active.lock().map(|a| a.is_some()).unwrap_or(true)
    }
    fn begin(&self, workspace: &Workspace, id: String) -> Result<Guard, &'static str> {
        let mut state = self.active.lock().map_err(|_| "JOB_BUSY")?;
        if state.is_some() {
            return Err("JOB_BUSY");
        }
        let marker = workspace.session.join(format!("cancel-{id}"));
        if marker.exists() {
            let _ = fs::remove_file(marker);
            return Err("JOB_CANCELLED");
        }
        *state = Some(id.clone());
        Ok(Guard {
            jobs: self.clone(),
            id,
            marker,
        })
    }
    pub fn shutdown(&self, workspace: &Workspace) {
        if let Ok(active) = self.active.lock() {
            if let Some(id) = active.as_ref() {
                let _ = fs::write(workspace.session.join(format!("cancel-{id}")), b"");
            }
        }
    }
}
#[tauri::command]
pub async fn start_job(
    app: AppHandle,
    jobs: State<'_, Jobs>,
    workspace: State<'_, Workspace>,
    engine: State<'_, EngineManager>,
    job: Value,
) -> Result<Value, &'static str> {
    let id = valid_id(
        job.get("jobId")
            .and_then(Value::as_str)
            .ok_or("INVALID_JOB")?,
    )?;
    if job.get("jobId").and_then(Value::as_str) != Some(id.as_str())
        || serde_json::to_vec(&job).map_err(|_| "INVALID_JOB")?.len() > 40 * 1024
    {
        return Err("INVALID_JOB");
    }
    let guard = jobs.begin(&workspace, id.clone())?;
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = engine.model_action("process_job", job, |progress| {
            let _ = app.emit("job-progress", json!({"jobId":id,"progress":progress}));
        });
        if guard.marker.exists() {
            return Err("JOB_CANCELLED");
        }
        result
    })
    .await
    .map_err(|_| "ENGINE_UNAVAILABLE")?
}
#[tauri::command]
pub fn cancel_job(
    jobs: State<'_, Jobs>,
    workspace: State<'_, Workspace>,
    job_id: String,
) -> Result<bool, &'static str> {
    let id = valid_id(&job_id)?;
    let active = jobs.active.lock().map_err(|_| "JOB_BUSY")?;
    if active.as_ref() == Some(&id) || active.is_none() {
        fs::write(workspace.session.join(format!("cancel-{id}")), b"")
            .map_err(|_| "JOB_CANCEL_FAILED")?;
        Ok(true)
    } else {
        Ok(false)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn job_guard_and_early_cancel() {
        let root = std::env::temp_dir().join(format!("doppel-job-test-{}", Uuid::new_v4()));
        let workspace = Workspace::new(root.join("cache"), root.join("data")).unwrap();
        let jobs = Jobs::default();
        let id = Uuid::new_v4().to_string();
        let guard = jobs.begin(&workspace, id.clone()).unwrap();
        assert!(jobs.begin(&workspace, Uuid::new_v4().to_string()).is_err());
        jobs.shutdown(&workspace);
        assert!(guard.marker.exists());
        drop(guard);
        assert!(!workspace.session.join(format!("cancel-{id}")).exists());
        let canceled = Uuid::new_v4().to_string();
        fs::write(workspace.session.join(format!("cancel-{canceled}")), b"").unwrap();
        assert!(matches!(
            jobs.begin(&workspace, canceled),
            Err("JOB_CANCELLED")
        ));
        workspace.shutdown();
        fs::remove_dir_all(root).unwrap();
    }
}
