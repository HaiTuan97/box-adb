//! On-device agent artifacts, pushing and remote control connection.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use box_adb::{AdbClient, ForwardLease};
use box_client::RemoteClient;

fn push_if_needed(adb: &AdbClient, serial: &str, local: &Path, remote: &str, mode: u32) -> Result<(), String> {
    let data = fs::read(local).map_err(|e| format!("read {}: {e}", local.display()))?;
    if let Ok(Some((_m, size, _mt))) = adb.sync_stat(serial, remote)
        && size as usize == data.len()
    {
        return Ok(());
    }
    adb.sync_send(serial, remote, mode, 1_700_000_000, &data)
        .map_err(|e| format!("sync_send {remote}: {e}"))
}

fn user_home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| if cfg!(windows) { env::var_os("USERPROFILE") } else { None })
        .unwrap_or_else(|| ".".into())
        .into()
}

fn find_agent_artifact(rel_target: &str, file_name: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = env::current_exe()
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

pub(crate) fn connect_remote(adb: &AdbClient, serial: &str) -> Result<(RemoteClient, ForwardLease), String> {
    if let Some(agent) = box_client::agent::embedded() {
        return agent.connect_control(adb, serial);
    }
    let lease = adb
        .acquire_forward(serial, Some(27183), "localabstract:pixel5_remote_ctrl")
        .map_err(|e| e.to_string())?;
    if let Ok(mut c) = RemoteClient::connect(("127.0.0.1", lease.port))
        && c.ping(1).is_ok()
    {
        return Ok((c, lease));
    }

    let dex_path = find_agent_artifact("target/android-shim/classes.dex", "classes.dex")
        .ok_or("classes.dex not found")?;
    let so_path = find_agent_artifact(
        "target/aarch64-linux-android/release/libbox_agent.so",
        "libbox_agent.so",
    )
    .ok_or("libbox_agent.so not found")?;

    push_if_needed(adb, serial, &dex_path, "/data/local/tmp/classes.dex", 0o644)?;
    push_if_needed(adb, serial, &so_path, "/data/local/tmp/libbox_agent.so", 0o755)?;

    let adb_bg = adb.clone();
    let serial_bg = serial.to_owned();
    thread::spawn(move || {
        let _ = adb_bg.shell_long_lived(
            &serial_bg,
            "CLASSPATH=/data/local/tmp/classes.dex app_process / com.bizbox.boxagent.Server /data/local/tmp/libbox_agent.so pixel5_remote_ctrl '' '' 1280",
        );
    });

    for _ in 0..35 {
        if let Ok(mut c) = RemoteClient::connect(("127.0.0.1", lease.port))
            && c.ping(1).is_ok()
        {
            return Ok((c, lease));
        }
        thread::sleep(Duration::from_millis(120));
    }
    Err("timed out starting box-agent".to_owned())
}
