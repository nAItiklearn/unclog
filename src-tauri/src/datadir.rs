use crate::safety::paths;
use serde::{Deserialize, Serialize};
#[cfg(not(test))]
use std::sync::Mutex;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(test)]
thread_local! {
    static TEST_DATA: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(not(test))]
static CACHED: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Serialize, Deserialize, Default)]
struct SettingsFile {
    data_dir: Option<String>,
}

fn settings_path() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    Ok(PathBuf::from(local).join("Unclog").join("settings.json"))
}

#[cfg(not(test))]
fn usable_existing_dir(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.is_dir()
        || crate::safety::paths::blocked(std::os::windows::fs::MetadataExt::file_attributes(&meta))
    {
        return false;
    }
    crate::safety::acl::owned_by_current_user(path).unwrap_or(false)
}

#[cfg(not(test))]
fn default_data_dir() -> Result<PathBuf, String> {
    let existing = PathBuf::from(r"D:\UnclogData");
    if usable_existing_dir(&existing) {
        return Ok(existing);
    }
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    Ok(PathBuf::from(local).join("Unclog"))
}

#[cfg(not(test))]
fn adopt_data_dir(path: PathBuf) -> Result<PathBuf, String> {
    crate::safety::acl::ensure_private_dir(&path)
        .map_err(|e| format!("Unclog data folder is not private: {e}"))?;
    Ok(path)
}

#[cfg(not(test))]
fn read_settings() -> SettingsFile {
    let Ok(path) = settings_path() else {
        return SettingsFile::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn data_dir() -> Result<PathBuf, String> {
    #[cfg(test)]
    {
        if let Some(path) = TEST_DATA.with(|slot| slot.borrow().clone()) {
            fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            return Ok(path);
        }
        Ok(test_tmp("default-data"))
    }
    #[cfg(not(test))]
    {
        if let Ok(guard) = CACHED.lock() {
            if let Some(path) = guard.clone() {
                return Ok(path);
            }
        }
        if let Some(raw) = std::env::var_os("UNCLOG_DATA_DIR") {
            return adopt_data_dir(PathBuf::from(raw));
        }
        let path = read_settings()
            .data_dir
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .map(Ok)
            .unwrap_or_else(default_data_dir)?;
        let path = adopt_data_dir(path)?;
        if let Ok(mut guard) = CACHED.lock() {
            *guard = Some(path.clone());
        }
        Ok(path)
    }
}

pub fn set_data_dir(path: &Path) -> Result<PathBuf, String> {
    if path.exists() && !path.is_dir() {
        return Err("Unclog data path must be a folder.".to_string());
    }
    fs::create_dir_all(path).map_err(|e| e.to_string())?;
    let checked = paths::checked(path).map_err(|e| format!("Invalid data folder: {e}"))?;
    crate::safety::acl::ensure_private_dir(&checked)
        .map_err(|e| format!("Unclog data folder is not private: {e}"))?;
    let settings = settings_path()?;
    if let Some(parent) = settings.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = SettingsFile {
        data_dir: Some(path.to_string_lossy().into_owned()),
    };
    let tmp = settings.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(&tmp, &settings).map_err(|e| e.to_string())?;
    #[cfg(not(test))]
    if let Ok(mut guard) = CACHED.lock() {
        *guard = Some(path.to_path_buf());
    }
    Ok(checked)
}

pub fn join(name: &str) -> Result<PathBuf, String> {
    Ok(data_dir()?.join(name))
}

pub fn snapshots_dir() -> Result<PathBuf, String> {
    join("snapshots")
}

pub fn quarantine_dir() -> Result<PathBuf, String> {
    join("quarantine")
}

pub fn backups_dir() -> Result<PathBuf, String> {
    join("backups")
}

pub fn worktrees_dir() -> Result<PathBuf, String> {
    join("worktrees")
}

pub fn profiles_path() -> Result<PathBuf, String> {
    join("mcp-profiles.json")
}

pub fn sessions_db() -> Result<PathBuf, String> {
    join("sessions.sqlite")
}

#[cfg(test)]
pub fn set_test_data_dir(path: Option<PathBuf>) {
    TEST_DATA.with(|slot| *slot.borrow_mut() = path);
}

pub fn test_tmp(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(".test-tmp")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    dir
}
