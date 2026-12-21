//! Recording state file and start/stop/status/clear.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const RECORD_ENV: &str = "BOX_ADB_RECORD";
/// State file written by `box-adb record start|stop`.
pub const STATE_FILE: &str = "record.conf";
/// Default recording file next to the device alias config.
pub const DEFAULT_FILE: &str = "actions.jsonl";
pub(crate) const MAX_ERR_CHARS: usize = 400;

pub fn state_dir() -> PathBuf {
    box_adb::default_alias_path()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn default_record_path() -> PathBuf {
    state_dir().join(DEFAULT_FILE)
}

pub fn state_path() -> PathBuf {
    state_dir().join(STATE_FILE)
}

pub(crate) fn resolve_setting(env_value: Option<&str>, state_file: Option<&str>) -> Option<PathBuf> {
    if let Some(raw) = env_value {
        return match raw.trim() {
            "" | "0" | "off" | "false" | "no" => None,
            "1" | "on" | "true" | "yes" => Some(default_record_path()),
            other => Some(PathBuf::from(other)),
        };
    }
    let raw = state_file?.trim();
    if raw.is_empty() {
        None
    } else {
        Some(PathBuf::from(raw))
    }
}

/// The active recording file, if recording is enabled by env var or state file.
pub fn record_path() -> Option<PathBuf> {
    let env_value = env::var(RECORD_ENV).ok();
    let state_file = fs::read_to_string(state_path()).ok();
    resolve_setting(env_value.as_deref(), state_file.as_deref())
}

pub fn start(file: Option<&Path>) -> Result<String, String> {
    let path = file.map(Path::to_path_buf).unwrap_or_else(default_record_path);
    if path.as_os_str().is_empty() {
        return Err("empty recording path".to_owned());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    fs::create_dir_all(state_dir()).map_err(|e| format!("create {}: {e}", state_dir().display()))?;
    fs::write(state_path(), format!("{}\n", path.display()))
        .map_err(|e| format!("write {}: {e}", state_path().display()))?;
    Ok(format!("Recording device actions -> {}", path.display()))
}

pub fn stop() -> Result<String, String> {
    match fs::remove_file(state_path()) {
        Ok(()) => Ok("Stopped recording".to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("Recording was not running".to_owned()),
        Err(e) => Err(format!("stop recording: {e}")),
    }
}

fn file_stats(path: &Path) -> (usize, u64) {
    let Ok(data) = fs::read(path) else {
        return (0, 0);
    };
    (data.iter().filter(|byte| **byte == b'\n').count(), data.len() as u64)
}

pub fn status() -> Result<String, String> {
    match record_path() {
        Some(path) => {
            let (steps, bytes) = file_stats(&path);
            let source = if env::var(RECORD_ENV).is_ok() {
                format!("env {RECORD_ENV}")
            } else {
                "state file".to_owned()
            };
            Ok(format!(
                "recording: on ({source})\nfile: {}\nsteps: {steps}\nbytes: {bytes}",
                path.display()
            ))
        }
        None => Ok("recording: off".to_owned()),
    }
}

pub fn clear(file: Option<&Path>) -> Result<String, String> {
    let path = file
        .map(Path::to_path_buf)
        .or_else(record_path)
        .unwrap_or_else(default_record_path);
    match fs::remove_file(&path) {
        Ok(()) => Ok(format!("Removed {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(format!("Nothing to remove at {}", path.display()))
        }
        Err(e) => Err(format!("remove {}: {e}", path.display())),
    }
}
