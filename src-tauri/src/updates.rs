//! Signed HTTPS updater for the public Doppel repository, with a verified local rollback copy.
use crate::jobs::Jobs;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use uuid::Uuid;
#[derive(Default)]
pub struct Updates {
    pending: Mutex<Option<Update>>,
    busy: AtomicBool,
    cancelled: AtomicBool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    status: &'static str,
    version: Option<String>,
    notes: Option<String>,
    backup_available: bool,
}
fn backup_root(app: &AppHandle) -> Result<PathBuf, &'static str> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| "UPDATE_STORAGE")?
        .join("update-backup"))
}
fn current_bundle() -> Result<PathBuf, &'static str> {
    let executable = std::env::current_exe().map_err(|_| "UPDATE_BUNDLE")?;
    let bundle = executable
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or("UPDATE_BUNDLE")?;
    if bundle.file_name().and_then(|n| n.to_str()) != Some("Doppel.app")
        || !bundle.join("Contents/Info.plist").is_file()
    {
        return Err("UPDATE_BUNDLE");
    }
    Ok(bundle.to_path_buf())
}
fn digest_tree(root: &Path) -> Result<String, &'static str> {
    fn visit(root: &Path, path: &Path, hash: &mut Sha256) -> Result<(), &'static str> {
        let meta = fs::symlink_metadata(path).map_err(|_| "BACKUP_INVALID")?;
        if meta.file_type().is_symlink() {
            return Err("BACKUP_INVALID");
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|_| "BACKUP_INVALID")?
            .to_string_lossy();
        hash.update((rel.len() as u64).to_le_bytes());
        hash.update(rel.as_bytes());
        if meta.is_dir() {
            hash.update(b"d");
            let mut children = fs::read_dir(path)
                .map_err(|_| "BACKUP_INVALID")?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "BACKUP_INVALID")?;
            children.sort_by_key(|e| e.file_name());
            for child in children {
                visit(root, &child.path(), hash)?;
            }
        } else if meta.is_file() {
            hash.update(b"f");
            hash.update(meta.len().to_le_bytes());
            let mut file = fs::File::open(path).map_err(|_| "BACKUP_INVALID")?;
            let mut buf = [0; 64 * 1024];
            loop {
                let n = file.read(&mut buf).map_err(|_| "BACKUP_INVALID")?;
                if n == 0 {
                    break;
                }
                hash.update(&buf[..n]);
            }
        } else {
            return Err("BACKUP_INVALID");
        }
        Ok(())
    }
    let mut hash = Sha256::new();
    visit(root, root, &mut hash)?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
fn copy_bundle(from: &Path, to: &Path) -> Result<(), &'static str> {
    if to.exists() {
        return Err("BACKUP_EXISTS");
    }
    let status = Command::new("/usr/bin/ditto")
        .arg(from)
        .arg(to)
        .status()
        .map_err(|_| "BACKUP_FAILED")?;
    if !status.success() {
        return Err("BACKUP_FAILED");
    }
    Ok(())
}
fn verified_backup(root: &Path) -> bool {
    let copy = root.join("Doppel.app");
    let receipt = fs::read_to_string(root.join("sha256")).ok();
    receipt.is_some_and(|hash| digest_tree(&copy).is_ok_and(|actual| actual == hash.trim()))
}
fn backup_current(bundle: &Path, root: &Path) -> Result<(), &'static str> {
    fs::create_dir_all(root).map_err(|_| "BACKUP_FAILED")?;
    let source_hash = digest_tree(bundle)?;
    let staging = root.join(format!("staging-{}.app", Uuid::new_v4().simple()));
    let result = (|| {
        copy_bundle(bundle, &staging)?;
        if digest_tree(&staging)? != source_hash {
            return Err("BACKUP_INVALID");
        }
        let target = root.join("Doppel.app");
        let old = root.join("previous.app");
        if old.exists() {
            fs::remove_dir_all(&old).map_err(|_| "BACKUP_FAILED")?;
        }
        if target.exists() {
            fs::rename(&target, &old).map_err(|_| "BACKUP_FAILED")?;
        }
        if fs::rename(&staging, &target).is_err() {
            if old.exists() {
                let _ = fs::rename(&old, &target);
            }
            return Err("BACKUP_FAILED");
        }
        let tmp = root.join("sha256.new");
        fs::write(&tmp, &source_hash).map_err(|_| "BACKUP_FAILED")?;
        fs::rename(tmp, root.join("sha256")).map_err(|_| "BACKUP_FAILED")?;
        if old.exists() {
            let _ = fs::remove_dir_all(old);
        }
        Ok(())
    })();
    if staging.exists() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}
fn atomic_replace(current: &Path, staged: &Path, old: &Path) -> Result<(), &'static str> {
    if old.exists() || !current.is_dir() || !staged.is_dir() {
        return Err("ROLLBACK_FAILED");
    }
    fs::rename(current, old).map_err(|_| "ROLLBACK_FAILED")?;
    if fs::rename(staged, current).is_err() {
        fs::rename(old, current).map_err(|_| "ROLLBACK_RESTORE_FAILED")?;
        return Err("ROLLBACK_FAILED");
    }
    Ok(())
}
fn rollback_bundle(current: &Path, root: &Path) -> Result<(), &'static str> {
    if !verified_backup(root) {
        return Err("BACKUP_INVALID");
    }
    let parent = current.parent().ok_or("ROLLBACK_FAILED")?;
    let stage = parent.join(format!(".Doppel-rollback-{}.app", Uuid::new_v4().simple()));
    let old = parent.join(format!(".Doppel-replaced-{}.app", Uuid::new_v4().simple()));
    let result = (|| {
        copy_bundle(&root.join("Doppel.app"), &stage)?;
        if digest_tree(&stage)? != digest_tree(&root.join("Doppel.app"))? {
            return Err("BACKUP_INVALID");
        }
        atomic_replace(current, &stage, &old)?;
        let _ = fs::remove_dir_all(&old);
        Ok(())
    })();
    if stage.exists() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}
fn info(app: &AppHandle, status: &'static str, update: Option<&Update>) -> UpdateInfo {
    UpdateInfo {
        status,
        version: update.map(|u| u.version.clone()),
        notes: update.and_then(|u| u.body.clone()),
        backup_available: backup_root(app)
            .is_ok_and(|root| root.join("sha256").is_file() && root.join("Doppel.app").is_dir()),
    }
}
fn trusted_url(update: &Update) -> bool {
    update.download_url.scheme() == "https"
        && update.download_url.host_str() == Some("github.com")
        && update
            .download_url
            .path()
            .starts_with("/k1nderground/Doppel/releases/download/")
}
struct BusyGuard<'a>(&'a AtomicBool);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, Updates>,
) -> Result<UpdateInfo, &'static str> {
    if state.busy.load(Ordering::Acquire) {
        return Err("UPDATE_BUSY");
    }
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| "UPDATE_UNAVAILABLE")?;
    let checked = updater.check().await;
    let mut pending = state.pending.lock().map_err(|_| "UPDATE_BUSY")?;
    match checked {
        Ok(Some(update)) if trusted_url(&update) => {
            let response = info(&app, "available", Some(&update));
            *pending = Some(update);
            Ok(response)
        }
        Ok(None) => {
            *pending = None;
            Ok(info(&app, "current", None))
        }
        _ => {
            *pending = None;
            Ok(info(&app, "unavailable", None))
        }
    }
}
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, Updates>,
    jobs: State<'_, Jobs>,
    version: String,
    confirmed: bool,
) -> Result<UpdateInfo, &'static str> {
    if !confirmed || jobs.is_active() {
        return Err("UPDATE_CONFIRM_REQUIRED");
    }
    if state.busy.swap(true, Ordering::AcqRel) {
        return Err("UPDATE_BUSY");
    }
    let _guard = BusyGuard(&state.busy);
    state.cancelled.store(false, Ordering::Release);
    let update = state
        .pending
        .lock()
        .map_err(|_| "UPDATE_BUSY")?
        .clone()
        .ok_or("UPDATE_NOT_FOUND")?;
    if update.version != version || !trusted_url(&update) {
        return Err("UPDATE_NOT_FOUND");
    }
    let mut downloaded = 0usize;
    let bytes = update
        .download(
            |chunk, total| {
                downloaded += chunk;
                let _ = app.emit("update-progress", json!({"bytes":downloaded,"total":total}));
            },
            || {},
        )
        .await
        .map_err(|_| "UPDATE_VERIFICATION_FAILED")?;
    if state.cancelled.load(Ordering::Acquire) {
        return Err("UPDATE_CANCELLED");
    }
    if jobs.is_active() {
        return Err("UPDATE_BUSY");
    }
    update
        .verify(&bytes)
        .map_err(|_| "UPDATE_VERIFICATION_FAILED")?;
    let root = backup_root(&app)?;
    let bundle = current_bundle()?;
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        backup_current(&bundle, &root)?;
        update
            .install(&bytes)
            .map_err(|_| "UPDATE_INSTALL_FAILED")?;
        Ok::<_, &'static str>(info(&app_handle, "installed", Some(&update)))
    })
    .await
    .map_err(|_| "UPDATE_INSTALL_FAILED")?
}
#[tauri::command]
pub fn cancel_update(state: State<'_, Updates>) {
    state.cancelled.store(true, Ordering::Release);
}
#[tauri::command]
pub async fn rollback_update(
    app: AppHandle,
    state: State<'_, Updates>,
    jobs: State<'_, Jobs>,
    confirmed: bool,
) -> Result<UpdateInfo, &'static str> {
    if !confirmed || jobs.is_active() || state.busy.swap(true, Ordering::AcqRel) {
        return Err("UPDATE_CONFIRM_REQUIRED");
    }
    let _guard = BusyGuard(&state.busy);
    let root = backup_root(&app)?;
    let bundle = current_bundle()?;
    tauri::async_runtime::spawn_blocking(move || {
        rollback_bundle(&bundle, &root)?;
        Ok::<_, &'static str>(info(&app, "rolledBack", None))
    })
    .await
    .map_err(|_| "ROLLBACK_FAILED")?
}
#[tauri::command]
pub fn restart_app(
    app: AppHandle,
    jobs: State<'_, Jobs>,
    confirmed: bool,
) -> Result<(), &'static str> {
    if !confirmed || jobs.is_active() {
        return Err("UPDATE_CONFIRM_REQUIRED");
    }
    app.restart();
}
#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use minisign_verify::{PublicKey, Signature};
    #[test]
    fn real_signature_binds_artifact_and_version() {
        let raw = include_bytes!("../../tests/fixtures/updates/artifact.bin");
        let pubkey = include_str!("../../tests/fixtures/updates/public.key").trim();
        let signature = include_str!("../../tests/fixtures/updates/artifact.bin.sig").trim();
        let key = PublicKey::decode(&String::from_utf8(STANDARD.decode(pubkey).unwrap()).unwrap())
            .unwrap();
        let sig =
            Signature::decode(&String::from_utf8(STANDARD.decode(signature).unwrap()).unwrap())
                .unwrap();
        assert!(key.verify(raw, &sig, true).is_ok());
        assert!(key.verify(b"tampered", &sig, true).is_err());
        assert!(sig
            .trusted_comment()
            .split('\t')
            .any(|p| p == "version:1.0.1"));
        assert!(!sig
            .trusted_comment()
            .split('\t')
            .any(|p| p == "version:9.9.9"));
        let config: ValueForTest =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert!(config.0["plugins"]["updater"]["requireSignedVersion"]
            .as_bool()
            .unwrap());
        assert_eq!(config.0["plugins"]["updater"]["allowDowngrades"], false);
    }
    #[test]
    #[ignore = "requires a locally built signed updater archive"]
    fn verify_packaged_update_signature() {
        let archive = std::env::var("DOPPEL_BUILT_UPDATE_ARCHIVE").unwrap();
        let raw = fs::read(&archive).unwrap();
        let signature = fs::read_to_string(format!("{archive}.sig")).unwrap();
        let config: ValueForTest =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let pubkey = config.0["plugins"]["updater"]["pubkey"].as_str().unwrap();
        let version = config.0["version"].as_str().unwrap();
        let key = PublicKey::decode(&String::from_utf8(STANDARD.decode(pubkey).unwrap()).unwrap())
            .unwrap();
        let sig = Signature::decode(
            &String::from_utf8(STANDARD.decode(signature.trim()).unwrap()).unwrap(),
        )
        .unwrap();
        assert!(key.verify(&raw, &sig, true).is_ok());
        assert!(sig
            .trusted_comment()
            .split('\t')
            .any(|p| p == format!("version:{version}")));
        assert!(key.verify(b"tampered", &sig, true).is_err());
    }
    #[derive(serde::Deserialize)]
    #[serde(transparent)]
    struct ValueForTest(serde_json::Value);
    #[test]
    fn backup_integrity_and_atomic_rollback() {
        let base = std::env::temp_dir().join(format!("doppel-updater-test-{}", Uuid::new_v4()));
        let current = base.join("Doppel.app");
        fs::create_dir_all(&current).unwrap();
        fs::write(current.join("payload"), b"old").unwrap();
        let root = base.join("backup");
        backup_current(&current, &root).unwrap();
        assert!(verified_backup(&root));
        fs::write(current.join("payload"), b"new").unwrap();
        rollback_bundle(&current, &root).unwrap();
        assert_eq!(fs::read(current.join("payload")).unwrap(), b"old");
        fs::write(root.join("Doppel.app/payload"), b"bad").unwrap();
        assert!(!verified_backup(&root));
        assert!(rollback_bundle(&current, &root).is_err());
        assert_eq!(fs::read(current.join("payload")).unwrap(), b"old");
        fs::remove_dir_all(base).unwrap();
    }
}
