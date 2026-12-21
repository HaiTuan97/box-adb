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
