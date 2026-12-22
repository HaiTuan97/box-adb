//! Serial/alias target resolution and Wi-Fi IP parsing.

use std::collections::BTreeMap;
use std::env;

use box_adb::{AdbClient, resolve_target};

pub(crate) fn pick_serial(client: &AdbClient, explicit: Option<&str>, aliases: &BTreeMap<String, String>) -> Result<String, String> {
    let devices = client.list_devices().map_err(|e| e.to_string())?;
    let env_serial = env::var("ANDROID_SERIAL").ok().filter(|s| !s.is_empty());
    let target = explicit.or(env_serial.as_deref());
    resolve_target(&devices, aliases, target).map_err(|e| e.to_string())
}

/// Like [`pick_serial`], but any second transport (even offline/unauthorized)
/// makes the target ambiguous. Used by mode switches such as `tcpip` / `usb`,
/// where Platform Tools required an explicit selector.
pub(crate) fn pick_serial_for_mode_switch(
    client: &AdbClient,
    global_target: Option<&str>,
    positional_target: Option<&str>,
    aliases: &BTreeMap<String, String>,
) -> Result<String, String> {
    if let (Some(global), Some(positional)) = (global_target, positional_target) {
        let global_serial = aliases.get(global).map(String::as_str).unwrap_or(global);
        let positional_serial = aliases
            .get(positional)
            .map(String::as_str)
            .unwrap_or(positional);
        if global_serial != positional_serial {
            return Err(format!(
                "conflicting device selectors: -s {global:?} and positional target {positional:?}"
            ));
        }
    }
    let devices = client.list_devices().map_err(|e| e.to_string())?;
    let env_serial = env::var("ANDROID_SERIAL").ok().filter(|s| !s.is_empty());
    let target = positional_target
        .or(global_target)
        .or(env_serial.as_deref());
    if target.is_none() && devices.len() > 1 {
        let serials: Vec<&str> = devices.iter().map(|d| d.serial.as_str()).collect();
        return Err(format!(
            "more than one device/emulator ({}); use -s <serial|alias>",
            serials.join(", ")
        ));
    }
    resolve_target(&devices, aliases, target).map_err(|e| e.to_string())
}

pub(crate) fn parse_wlan_ip(ip_out: &str) -> Option<String> {
    ip_out.lines().find_map(|line| {
        let trimmed = line.trim();
        let after = trimmed.strip_prefix("inet ")?;
        let cidr = after.split_whitespace().next()?;
        Some(cidr.split('/').next()?.to_owned())
    })
}

pub(crate) fn parse_wlan_ip_pub(ip_out: &str) -> Option<String> {
    parse_wlan_ip(ip_out)
}
