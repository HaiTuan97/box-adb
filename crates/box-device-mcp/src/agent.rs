//! On-device agent artifacts, forwarding and JSON UI parsing.

use std::fs;
use std::net::TcpListener;
use std::path::Path;

use box_adb::AdbClient;
use box_ui::{Rect, UiNode};
use serde_json::Value;

/// Parse JSON array produced by `Server.getUiTreeJson()` / `findUiNodeJson()`.
pub fn parse_agent_ui_json(raw: &str) -> Result<Vec<UiNode>, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let arr = val.as_array().ok_or("expected JSON array")?;
    let mut nodes = Vec::with_capacity(arr.len());
    for item in arr {
        let b = item.get("bounds").and_then(Value::as_array);
        let bounds = b.and_then(|coords| {
            if coords.len() == 4 {
                Some(Rect {
                    left: coords[0].as_i64()? as i32,
                    top: coords[1].as_i64()? as i32,
                    right: coords[2].as_i64()? as i32,
                    bottom: coords[3].as_i64()? as i32,
                })
            } else {
                None
            }
        });
        nodes.push(UiNode {
            resource_id: item.get("id").and_then(Value::as_str).unwrap_or("").to_owned(),
            text: item.get("text").and_then(Value::as_str).unwrap_or("").to_owned(),
            content_desc: item.get("desc").and_then(Value::as_str).unwrap_or("").to_owned(),
            class_name: String::new(),
            clickable: item.get("clickable").and_then(Value::as_bool).unwrap_or(false),
            enabled: true,
            bounds,
        });
    }
    Ok(nodes)
}

fn user_home_dir() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .or_else(|| if cfg!(windows) { std::env::var_os("USERPROFILE") } else { None })
        .unwrap_or_else(|| ".".into())
        .into()
}

pub(crate) fn find_agent_artifact(rel_target: &str, file_name: &str) -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("android").join(file_name));
        candidates.push(dir.join("../../android").join(file_name));
    }
    candidates.push(user_home_dir().join(".config/box-remote").join(file_name));
    candidates.push(Path::new(rel_target).to_path_buf());
    candidates.push(Path::new("../..").join(rel_target));
    candidates.into_iter().find(|p| p.exists())
}

pub(crate) fn push_if_needed(adb: &AdbClient, serial: &str, local: &Path, remote: &str, mode: u32) -> Result<(), String> {
    let data = fs::read(local).map_err(|e| format!("read {}: {e}", local.display()))?;
    if let Ok(Some((_m, size, _mt))) = adb.sync_stat(serial, remote)
        && size as usize == data.len()
    {
        return Ok(());
    }
    adb.sync_send(serial, remote, mode, 1_700_000_000, &data)
        .map_err(|e| format!("sync_send {remote}: {e}"))
}

pub(crate) fn allocate_forward_port(forwards: &[box_adb::ForwardEntry]) -> Result<u16, String> {
    let used_27183 = forwards.iter().any(|f| f.local == "tcp:27183");
    if !used_27183 {
        return Ok(27183);
    }
    let sock = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = sock.local_addr().map_err(|e| e.to_string())?.port();
    Ok(port)
}
