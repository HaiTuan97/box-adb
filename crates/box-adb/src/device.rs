//! Device listing, selection and alias resolution.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceState {
    Device,
    Offline,
    Unauthorized,
    Other(String),
}

impl DeviceState {
    fn parse(s: &str) -> Self {
        match s {
            "device" => Self::Device,
            "offline" => Self::Offline,
            "unauthorized" => Self::Unauthorized,
            other => Self::Other(other.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub serial: String,
    pub state: DeviceState,
    pub product: Option<String>,
    pub model: Option<String>,
    pub device: Option<String>,
    pub transport: String,
    pub transport_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetError {
    NoDevice,
    Ambiguous(Vec<String>),
    NotFound(String),
    Offline(String),
    Unauthorized(String),
    DuplicateAlias(String),
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => write!(f, "no authorized ADB device found"),
            Self::Ambiguous(devs) => {
                write!(f, "multiple devices online ({}); specify serial or alias", devs.join(", "))
            }
            Self::NotFound(t) => write!(f, "device '{t}' not found"),
            Self::Offline(t) => write!(f, "device '{t}' is offline"),
            Self::Unauthorized(t) => write!(f, "device '{t}' is unauthorized (accept USB debugging RSA prompt)"),
            Self::DuplicateAlias(a) => write!(f, "duplicate device alias '{a}' in devices.conf"),
        }
    }
}

impl std::error::Error for TargetError {}

pub fn default_alias_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| if cfg!(windows) { std::env::var_os("USERPROFILE") } else { None })
        .unwrap_or_else(|| ".".into());
    PathBuf::from(home).join(".config/box-remote/devices.conf")
}

/// Parse `alias=serial` lines, detecting duplicate alias definitions.
pub fn parse_aliases_checked(raw: &str) -> Result<BTreeMap<String, String>, TargetError> {
    let mut map = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((alias, serial)) = line.split_once('=') {
            let a = alias.trim().to_owned();
            if !seen.insert(a.clone()) {
                return Err(TargetError::DuplicateAlias(a));
            }
            map.insert(a, serial.trim().to_owned());
        }
    }
    Ok(map)
}

pub fn load_aliases_checked(path: &Path) -> Result<BTreeMap<String, String>, TargetError> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Ok(BTreeMap::new());
    };
    parse_aliases_checked(&raw)
}

/// Resolve an explicit serial/alias or auto-select when exactly one device is online.
pub fn resolve_target(
    devices: &[DeviceInfo],
    aliases: &BTreeMap<String, String>,
    explicit: Option<&str>,
) -> Result<String, TargetError> {
    if let Some(target) = explicit {
        let resolved_serial = aliases.get(target).map(String::as_str).unwrap_or(target);
        let Some(dev) = devices.iter().find(|d| d.serial == resolved_serial) else {
            return Err(TargetError::NotFound(target.to_owned()));
        };
        return match dev.state {
            DeviceState::Device => Ok(dev.serial.clone()),
            DeviceState::Offline => Err(TargetError::Offline(target.to_owned())),
            DeviceState::Unauthorized => Err(TargetError::Unauthorized(target.to_owned())),
            DeviceState::Other(_) => Err(TargetError::Offline(target.to_owned())),
        };
    }

    let online: Vec<String> = devices
        .iter()
        .filter(|d| d.state == DeviceState::Device)
        .map(|d| d.serial.clone())
        .collect();
    match online.len() {
        0 => Err(TargetError::NoDevice),
        1 => Ok(online.into_iter().next().unwrap()),
        _ => Err(TargetError::Ambiguous(online)),
    }
}

/// Parse `host:devices-l` output lines into `DeviceInfo` entries.
pub fn parse_devices_l(output: &str) -> Vec<DeviceInfo> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() {
                return None;
            }
            let mut parts = line.split_whitespace();
            let serial = parts.next()?.to_owned();
            let state = DeviceState::parse(parts.next()?);
            let mut product = None;
            let mut model = None;
            let mut device = None;
            let mut transport_id = None;
            let mut has_usb = false;
            for kv in parts {
                if let Some((k, v)) = kv.split_once(':') {
                    match k {
                        "product" => product = Some(v.to_owned()),
                        "model" => model = Some(v.to_owned()),
                        "device" => device = Some(v.to_owned()),
                        "transport_id" => transport_id = Some(v.to_owned()),
                        "usb" => has_usb = true,
                        _ => {}
                    }
                }
            }
            let transport = if has_usb {
                "usb".to_owned()
            } else if serial.contains(':') || serial.contains("_adb-tls-connect._tcp") {
                "wifi".to_owned()
            } else {
                "unknown".to_owned()
            };
            Some(DeviceInfo {
                serial,
                state,
                product,
                model,
                device,
                transport,
                transport_id,
            })
        })
        .collect()
}
