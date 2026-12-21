//! Device-side helpers: file push and screen geometry.

use std::fs;
use std::path::Path;

use box_adb::AdbClient;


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

pub(crate) fn query_wm_size(adb: &AdbClient, serial: &str) -> (f32, f32) {
    if let Ok(out) = adb.shell(serial, "wm size") {
        for line in out.lines().rev() {
            if let Some(dim) = line.split(':').nth(1)
                && let Some((w, h)) = dim.trim().split_once('x')
                && let (Ok(pw), Ok(ph)) = (w.parse::<f32>(), h.parse::<f32>())
            {
                return (pw, ph);
            }
        }
    }
    (1080.0, 2340.0)
}
