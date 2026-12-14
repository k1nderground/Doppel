//! Managed Python installation confined to the app data directory.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Clone)]
pub struct RuntimeConfig {
    pub root: PathBuf,
    pub source: PathBuf,
    pub session: PathBuf,
    pub packaged: bool,
    pub cancelled: Arc<AtomicBool>,
    pub engine_pid: Arc<AtomicU32>,
}
impl RuntimeConfig {
    pub fn dev(root: PathBuf) -> Self {
        Self {
            source: root.clone(),
            session: root.join(".local/session"),
            root,
            packaged: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            engine_pid: Arc::new(AtomicU32::new(0)),
        }
    }
    pub fn packaged(root: PathBuf, source: PathBuf) -> Self {
        Self {
            session: root.join("session"),
            root,
            source,
            packaged: true,
            cancelled: Arc::new(AtomicBool::new(false)),
            engine_pid: Arc::new(AtomicU32::new(0)),
        }
    }
    pub fn model_dir(&self) -> PathBuf {
        if self.packaged {
            self.root.join("models")
        } else {
            let local = self.root.join(".local/models");
            if !local.join("ghost_1_256.onnx").is_file() {
                if let Some(home) = std::env::var_os("HOME") {
                    let shared = PathBuf::from(home)
                        .join("Library/Application Support/com.k1nderground.doppel/models");
                    if shared.join("ghost_1_256.onnx").is_file() {
                        return shared;
                    }
                }
            }
            local
        }
    }
    pub fn catalog_state(&self) -> PathBuf {
        if self.packaged {
            self.root.join("catalog.json")
        } else {
            self.root.join(".local/catalog.json")
        }
    }
    fn command(&self, program: &Path, args: &[&str]) -> Result<(), &'static str> {
        let base = self.root.join("runtime");
        let mut child = Command::new(program)
            .args(args)
            .current_dir(&self.root)
            .env("UV_PYTHON_INSTALL_DIR", base.join("python"))
            .env("UV_CACHE_DIR", base.join("cache"))
            .env("UV_PYTHON_INSTALL_BIN", "0")
            .env("UV_NO_CONFIG", "1")
            .env("UV_NO_PROGRESS", "1")
            .env("UV_DEFAULT_INDEX", "https://pypi.org/simple")
            .env_remove("UV_INDEX_URL")
            .env_remove("UV_EXTRA_INDEX_URL")
            .env_remove("PYTHONHOME")
            .env_remove("PYTHONPATH")
            .env_remove("UV_PYTHON")
            .env_remove("VIRTUAL_ENV")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "RUNTIME_INSTALL_FAILED")?;
        let start = Instant::now();
        loop {
            if self.cancelled.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(600)
            {
                let _ = child.kill();
                let _ = child.wait();
                return Err("RUNTIME_CANCELLED");
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    return if status.success() {
                        Ok(())
                    } else {
                        Err("RUNTIME_INSTALL_FAILED")
                    }
                }
                Ok(None) => thread::sleep(Duration::from_millis(100)),
                Err(_) => return Err("RUNTIME_INSTALL_FAILED"),
            }
        }
    }
    fn check(&self, python: &Path) -> bool {
        python.is_file()&&self.command(python,&["-I","-c","import sys, cv2, onnxruntime, numpy, PIL, psutil; assert sys.version_info[:3]==(3,12,16) and onnxruntime.__version__=='1.22.1' and cv2.__version__=='4.12.0' and numpy.__version__=='2.2.6'"]).is_ok()
    }
    pub fn prepare(&self, repair: bool) -> Result<PathBuf, &'static str> {
        if !self.packaged {
            let p = self.root.join(".venv/bin/python");
            return if p.is_file() {
                Ok(p)
            } else {
                Err("RUNTIME_MISSING")
            };
        }
        let base = self.root.join("runtime");
        fs::create_dir_all(&base).map_err(|_| "RUNTIME_STORAGE")?;
        let marker = base.join("active");
        let lock = self.source.join("requirements-runtime.lock");
        let previous_name = fs::read_to_string(&marker)
            .ok()
            .map(|name| name.trim().to_owned())
            .filter(|name| valid_name(name));
        if !repair {
            if let Ok(name) = fs::read_to_string(&marker) {
                let name = name.trim();
                if valid_name(name) {
                    let p = base.join(name).join("bin/python");
                    if self.check(&p)
                        && fs::read(base.join(name).join("installed.lock")).ok()
                            == fs::read(&lock).ok()
                        && lock.is_file()
                    {
                        return Ok(p);
                    }
                }
            }
        }
        if !repair {
            if let Ok(previous) = fs::read_to_string(base.join("previous")) {
                let previous = previous.trim();
                if valid_name(previous) {
                    let dir = base.join(previous);
                    let python = dir.join("bin/python");
                    if self.check(&python)
                        && fs::read(dir.join("installed.lock")).ok() == fs::read(&lock).ok()
                        && lock.is_file()
                    {
                        let pending = base.join("active.new");
                        fs::write(&pending, previous).map_err(|_| "RUNTIME_STORAGE")?;
                        fs::rename(pending, &marker).map_err(|_| "RUNTIME_STORAGE")?;
                        return Ok(python);
                    }
                }
            }
        }
        let uv = self.source.join("uv");
        if !uv.is_file() || !lock.is_file() {
            return Err("RUNTIME_RESOURCE_MISSING");
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "RUNTIME_CLOCK")?
            .as_nanos();
        let name = format!("env-{stamp}");
        let env = base.join(&name);
        let python = env.join("bin/python");
        let env_str = env.to_str().ok_or("RUNTIME_PATH")?;
        let py_str = python.to_str().ok_or("RUNTIME_PATH")?;
        let lock_str = lock.to_str().ok_or("RUNTIME_PATH")?;
        let install = (|| {
            self.command(&uv, &["python", "install", "3.12.16", "--no-bin"])?;
            self.command(
                &uv,
                &["venv", "--managed-python", "--python", "3.12.16", env_str],
            )?;
            self.command(
                &uv,
                &[
                    "pip",
                    "sync",
                    "--require-hashes",
                    "--only-binary",
                    ":all:",
                    "--python",
                    py_str,
                    lock_str,
                ],
            )?;
            if !self.check(&python) {
                return Err("RUNTIME_VERIFICATION_FAILED");
            }
            fs::copy(&lock, env.join("installed.lock")).map_err(|_| "RUNTIME_STORAGE")?;
            let pending = base.join("active.new");
            fs::write(&pending, &name).map_err(|_| "RUNTIME_STORAGE")?;
            fs::rename(&pending, &marker).map_err(|_| "RUNTIME_STORAGE")?;
            Ok(())
        })();
        if let Err(e) = install {
            let _ = fs::remove_dir_all(&env);
            return Err(e);
        }
        // Preserve the last known environment for rollback, never accumulate old repairs.
        if let Some(old) = previous_name {
            let _ = fs::write(base.join("previous"), old);
        }
        let previous = fs::read_to_string(base.join("previous")).unwrap_or_default();
        if let Ok(entries) = fs::read_dir(&base) {
            for entry in entries.flatten() {
                let entry_name = entry.file_name().to_string_lossy().to_string();
                if valid_name(&entry_name)
                    && entry_name != name
                    && entry_name != previous.trim()
                    && entry.file_type().is_ok_and(|f| f.is_dir())
                {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
        Ok(python)
    }
}
fn valid_name(s: &str) -> bool {
    s.strip_prefix("env-")
        .is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_marker_rejects_escape() {
        assert!(valid_name("env-12345"));
        for name in ["../../bin", "env-../foo", "env-", "env-1/2"] {
            assert!(!valid_name(name));
        }
    }
    #[cfg(unix)]
    #[test]
    fn failed_runtime_repair_keeps_previous_marker() {
        use std::os::unix::fs::PermissionsExt;
        let temp =
            std::env::temp_dir().join(format!("doppel-runtime-test-{}", uuid::Uuid::new_v4()));
        let root = temp.join("data");
        let source = temp.join("source");
        std::fs::create_dir_all(root.join("runtime/env-1")).unwrap();
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(root.join("runtime/active"), "env-1").unwrap();
        std::fs::write(source.join("requirements-runtime.lock"), "fixture").unwrap();
        std::fs::write(source.join("uv"), "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(source.join("uv"), std::fs::Permissions::from_mode(0o700))
            .unwrap();
        let config = RuntimeConfig::packaged(root.clone(), source);
        assert!(config.prepare(true).is_err());
        assert_eq!(
            std::fs::read_to_string(root.join("runtime/active")).unwrap(),
            "env-1"
        );
        assert!(root.join("runtime/env-1").is_dir());
        std::fs::remove_dir_all(temp).unwrap();
    }
}
