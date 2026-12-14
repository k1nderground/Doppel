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
const TIMEOUT: Duration = Duration::from_secs(12);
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
}
impl EngineProcess {
    fn launch(root: &std::path::Path) -> Result<Self, &'static str> {
        let python = root.join(".venv/bin/python");
        let script = root.join("engine/api/server.py");
        if !python.is_file() || !script.is_file() {
            return Err("RUNTIME_MISSING");
        }
        let mut child = Command::new(python)
            .args(["-I", "-u"])
            .arg(script)
            .current_dir(root)
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "ENGINE_START_FAILED")?;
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
        let id = self.next_id;
        self.next_id += 1;
        let mut bytes =
            serde_json::to_vec(&json!({"id":id,"method":method})).map_err(|_| "ENGINE_PROTOCOL")?;
        bytes.push(b'\n');
        self.input
            .write_all(&bytes)
            .and_then(|_| self.input.flush())
            .map_err(|_| "ENGINE_IO")?;
        let msg = self
            .messages
            .recv_timeout(TIMEOUT)
            .map_err(|_| "ENGINE_TIMEOUT")?
            .map_err(|_| "ENGINE_PROTOCOL")?;
        if msg.get("id") != Some(&json!(id)) {
            return Err("ENGINE_PROTOCOL");
        }
        msg.get("result").cloned().ok_or("ENGINE_PROTOCOL")
    }
}
impl Drop for EngineProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
#[derive(Clone)]
pub struct EngineManager {
    root: PathBuf,
    worker: Arc<Mutex<Option<EngineProcess>>>,
}
impl EngineManager {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            worker: Arc::new(Mutex::new(None)),
        }
    }
    pub fn status(&self) -> EngineStatus {
        let Ok(mut worker) = self.worker.lock() else {
            return EngineStatus::unavailable("ENGINE_LOCK");
        };
        if worker.is_none() {
            match EngineProcess::launch(&self.root) {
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
    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.worker.lock() {
            *guard = None;
        }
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
}
