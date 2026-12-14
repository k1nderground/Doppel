use crate::runtime::RuntimeConfig;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};
const MAX_LINE: u64 = 64 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub ready: bool,
    pub python: String,
    pub providers: Vec<String>,
    pub protocol: u32,
    pub error: Option<String>,
}
impl EngineStatus {
    fn unavailable(message: &str) -> Self {
        Self {
            ready: false,
            python: String::new(),
            providers: vec![],
            protocol: 1,
            error: Some(message.into()),
        }
    }
}
struct EngineProcess {
    child: Child,
    input: ChildStdin,
    messages: mpsc::Receiver<Result<Value, ()>>,
    next_id: u64,
    pid_slot: Arc<std::sync::atomic::AtomicU32>,
}
impl EngineProcess {
    fn launch(config: &RuntimeConfig) -> Result<Self, &'static str> {
        let python = config.prepare(false)?;
        let script = config.source.join("engine/api/server.py");
        if !python.is_file() || !script.is_file() {
            return Err("RUNTIME_MISSING");
        }
        let mut child = Command::new(python)
            .args(["-I", "-B", "-u"])
            .arg(script)
            .arg("--manifest")
            .arg(config.source.join("manifests/models.json"))
            .arg("--models")
            .arg(config.model_dir())
            .arg("--state")
            .arg(config.catalog_state())
            .arg("--session")
            .arg(&config.session)
            .current_dir(&config.root)
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "ENGINE_START_FAILED")?;
        config
            .engine_pid
            .store(child.id(), std::sync::atomic::Ordering::Release);
        let input = child.stdin.take().ok_or("ENGINE_START_FAILED")?;
        let output = child.stdout.take().ok_or("ENGINE_START_FAILED")?;
        let (sender, messages) = mpsc::sync_channel(4);
        thread::spawn(move || {
            let mut buf = BufReader::new(output);
            loop {
                let mut line = Vec::new();
                let result = (&mut buf).take(MAX_LINE + 1).read_until(b'\n', &mut line);
                let message = match result {
                    Ok(n) if n > 0 && n as u64 <= MAX_LINE && line.last() == Some(&b'\n') => {
                        serde_json::from_slice::<Value>(&line).map_err(|_| ())
                    }
                    _ => Err(()),
                };
                let failed = message.is_err();
                if sender.send(message).is_err() || failed {
                    break;
                }
            }
        });
        let mut process = Self {
            child,
            input,
            messages,
            next_id: 1,
            pid_slot: config.engine_pid.clone(),
        };
        let ready = process
            .messages
            .recv_timeout(TIMEOUT)
            .map_err(|_| "ENGINE_TIMEOUT")?
            .map_err(|_| "ENGINE_PROTOCOL")?;
        if ready.get("event") != Some(&json!("ready")) || ready.get("protocol") != Some(&json!(1)) {
            return Err("ENGINE_PROTOCOL");
        }
        // Validate the actual process response, not only its handshake.
        process.request("ping")?;
        Ok(process)
    }
    fn request(&mut self, method: &str) -> Result<Value, &'static str> {
        self.request_with(method, json!({}), TIMEOUT, |_| {})
    }
    fn request_with(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
        mut progress: impl FnMut(Value),
    ) -> Result<Value, &'static str> {
        let id = self.next_id;
        self.next_id += 1;
        let mut bytes = serde_json::to_vec(&json!({"id":id,"method":method,"params":params}))
            .map_err(|_| "ENGINE_PROTOCOL")?;
        bytes.push(b'\n');
        self.input
            .write_all(&bytes)
            .and_then(|_| self.input.flush())
            .map_err(|_| "ENGINE_IO")?;
        loop {
            let msg = self
                .messages
                .recv_timeout(timeout)
                .map_err(|_| "ENGINE_TIMEOUT")?
                .map_err(|_| "ENGINE_PROTOCOL")?;
            if msg.get("id") != Some(&json!(id)) {
                return Err("ENGINE_PROTOCOL");
            }
            if let Some(update) = msg.get("progress") {
                progress(update.clone());
                continue;
            }
            if let Some(error) = msg.get("error").and_then(Value::as_str) {
                return Err(match error {
                    "MODEL_NOT_READY" => "MODEL_NOT_READY",
                    "JOB_CANCELLED" => "JOB_CANCELLED",
                    "EXPORT_EXISTS" => "EXPORT_EXISTS",
                    "EXPORT_INVALID_RESULT" => "EXPORT_INVALID_RESULT",
                    "EXPORT_FAILED" => "EXPORT_FAILED",
                    "RESOURCE_LOW_MEMORY" => "RESOURCE_LOW_MEMORY",
                    "MODEL_INTEGRITY" => "MODEL_INTEGRITY",
                    "MODEL_INITIALIZATION_FAILED" => "MODEL_INITIALIZATION_FAILED",
                    "INVALID_REQUEST" => "INVALID_REQUEST",
                    _ => "MODEL_OPERATION_FAILED",
                });
            }
            return msg.get("result").cloned().ok_or("ENGINE_PROTOCOL");
        }
    }
}
impl Drop for EngineProcess {
    fn drop(&mut self) {
        let id = self.child.id();
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = self.pid_slot.compare_exchange(
            id,
            0,
            std::sync::atomic::Ordering::AcqRel,
            std::sync::atomic::Ordering::Acquire,
        );
    }
}
#[derive(Clone)]
pub struct EngineManager {
    config: RuntimeConfig,
    worker: Arc<Mutex<Option<EngineProcess>>>,
}
impl EngineManager {
    pub fn new(root: PathBuf) -> Self {
        Self {
            config: RuntimeConfig::dev(root),
            worker: Arc::new(Mutex::new(None)),
        }
    }
    pub fn packaged(root: PathBuf, source: PathBuf) -> Self {
        Self {
            config: RuntimeConfig::packaged(root, source),
            worker: Arc::new(Mutex::new(None)),
        }
    }
    pub fn with_session(mut self, session: PathBuf) -> Self {
        self.config.session = session;
        self
    }
    pub fn model_action(
        &self,
        method: &str,
        params: Value,
        progress: impl FnMut(Value),
    ) -> Result<Value, &'static str> {
        let mut worker = self.worker.lock().map_err(|_| "ENGINE_LOCK")?;
        if worker.is_none() {
            *worker = Some(EngineProcess::launch(&self.config)?);
        }
        let result = worker.as_mut().expect("worker initialized").request_with(
            method,
            params,
            Duration::from_secs(180),
            progress,
        );
        if matches!(
            result,
            Err("ENGINE_TIMEOUT" | "ENGINE_IO" | "ENGINE_PROTOCOL")
        ) {
            *worker = None;
        }
        result
    }
    pub fn repair(&self) -> EngineStatus {
        let mut repair_failed = false;
        if let Ok(mut worker) = self.worker.lock() {
            *worker = None;
            if self.config.prepare(true).is_err() {
                repair_failed = true;
            }
        }
        let mut status = self.status();
        if repair_failed && status.ready {
            status.error = Some("RUNTIME_REPAIR_ROLLBACK".into());
        }
        status
    }
    pub fn status(&self) -> EngineStatus {
        let Ok(mut worker) = self.worker.lock() else {
            return EngineStatus::unavailable("ENGINE_LOCK");
        };
        if worker.is_none() {
            match EngineProcess::launch(&self.config) {
                Ok(p) => *worker = Some(p),
                Err(err) => return EngineStatus::unavailable(err),
            }
        }
        let response = worker
            .as_mut()
            .expect("worker initialized")
            .request("status")
            .and_then(|v| serde_json::from_value::<EngineStatus>(v).map_err(|_| "ENGINE_PROTOCOL"));
        match response {
            Ok(status) => status,
            Err(err) => {
                *worker = None;
                EngineStatus::unavailable(err)
            }
        }
    }
    pub fn shutdown(&self) -> bool {
        use std::sync::atomic::Ordering;
        self.config.cancelled.store(true, Ordering::Relaxed);
        if let Ok(mut guard) = self.worker.try_lock() {
            *guard = None;
            return true;
        }
        let pid = self.config.engine_pid.load(Ordering::Acquire);
        // The PID is recorded only while our unreaped Child handle is alive; never signal any other process.
        #[cfg(unix)]
        if pid > 0 {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGTERM);
            }
        }
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            if let Ok(mut guard) = self.worker.try_lock() {
                *guard = None;
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_runtime_fails_closed() {
        let manager = EngineManager::new(PathBuf::from("/nonexistent-doppel-runtime"));
        let status = manager.status();
        assert!(!status.ready);
        assert_eq!(status.error.as_deref(), Some("RUNTIME_MISSING"));
    }
    #[test]
    fn engine_process_reused_and_shutdown() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        if !root.join(".venv/bin/python").exists() {
            return;
        }
        let manager = EngineManager::new(root);
        let a = manager.status();
        assert!(a.ready, "{a:?}");
        let pid = manager.worker.lock().unwrap().as_ref().unwrap().child.id();
        assert!(manager.status().ready);
        assert_eq!(
            pid,
            manager.worker.lock().unwrap().as_ref().unwrap().child.id()
        );
        manager.shutdown();
        assert!(manager.worker.lock().unwrap().is_none());
    }
    #[test]
    fn crash_detected_and_engine_restarted() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        if !root.join(".venv/bin/python").exists() {
            return;
        }
        let manager = EngineManager::new(root);
        assert!(manager.status().ready);
        {
            let mut guard = manager.worker.lock().unwrap();
            let child = &mut guard.as_mut().unwrap().child;
            child.kill().unwrap();
            child.wait().unwrap();
        }
        assert!(!manager.status().ready);
        assert!(manager.status().ready);
        assert!(manager.shutdown());
    }
}
