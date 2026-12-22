//! Recorded action steps and JSONL loading.

use std::fs;
use std::path::Path;

use box_adb::Transport;
use serde_json::Value;

use crate::device_args::DeviceArgs;
use crate::record::guard::{DEFAULT_POLL_MS, DEFAULT_SETTLE_MS, DEFAULT_TIMEOUT_MS, UiCondition};
use crate::record::ui_target::UiTarget;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionStep {
    pub argv: Vec<String>,
    /// ADB socket selected during recording, when available.
    pub adb_server: Option<String>,
    /// Physical ADB serial resolved during recording, when available.
    pub adb_serial: Option<String>,
    pub target: Option<UiTarget>,
    pub ok: Option<bool>,
    pub ms: f64,
    /// Pre-condition polled before the action runs.
    pub wait: Option<UiCondition>,
    /// Post-condition polled after the action runs.
    pub expect: Option<UiCondition>,
    pub timeout_ms: u64,
    pub poll_ms: u64,
    pub settle_ms: u64,
}

impl ActionStep {
    pub fn parse(line: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(line).map_err(|e| format!("invalid action line: {e}"))?;
        let argv: Vec<String> = value
            .get("argv")
            .and_then(Value::as_array)
            .ok_or_else(|| "action line has no argv".to_owned())?
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        if argv.is_empty() {
            return Err("action line has empty argv".to_owned());
        }
        let guard = |field: &str| -> Result<Option<UiCondition>, String> {
            match value.get(field) {
                None | Some(Value::Null) => Ok(None),
                Some(raw) => UiCondition::from_json(raw)
                    .map(Some)
                    .ok_or_else(|| format!("{field} must contain 'ui' and/or 'ui_absent' selectors")),
            }
        };
        let number = |field: &str, default: u64, max: u64| -> Result<u64, String> {
            match value.get(field) {
                None | Some(Value::Null) => Ok(default),
                Some(raw) => {
                    let parsed = raw
                        .as_u64()
                        .ok_or_else(|| format!("{field} must be a non-negative integer"))?;
                    if parsed > max {
                        return Err(format!("{field} must be <= {max}"));
                    }
                    Ok(parsed)
                }
            }
        };
        let timeout_ms = number("timeout_ms", DEFAULT_TIMEOUT_MS, 120_000)?;
        if timeout_ms == 0 {
            return Err("timeout_ms must be > 0".to_owned());
        }
        let adb_server = match value.get("adb_server") {
            None => None,
            Some(Value::String(socket)) if !socket.trim().is_empty() => Some(socket.clone()),
            Some(_) => return Err("adb_server must be a non-empty socket string".to_owned()),
        };
        let adb_serial = match value.get("adb_serial") {
            None => None,
            Some(Value::String(serial))
                if !serial.is_empty()
                    && !serial.chars().any(|c| c.is_whitespace() || c.is_control()) =>
            {
                Some(serial.clone())
            }
            Some(_) => return Err("adb_serial must be a valid non-empty ADB serial".to_owned()),
        };
        if adb_serial.is_some()
            && !DeviceArgs::parse("box-adb device", &argv, Transport::default())?.is_mode_switch()
        {
            return Err("adb_serial is only supported for recorded tcpip and usb commands".to_owned());
        }
        Ok(Self {
            argv,
            adb_server,
            adb_serial,
            target: value.get("target").and_then(UiTarget::from_json),
            ok: value.get("ok").and_then(Value::as_bool),
            ms: value.get("ms").and_then(Value::as_f64).unwrap_or(0.0),
            wait: guard("wait")?,
            expect: guard("expect")?,
            timeout_ms,
            poll_ms: number("poll_ms", DEFAULT_POLL_MS, 60_000)?,
            settle_ms: number("settle_ms", DEFAULT_SETTLE_MS, 10_000)?,
        })
    }

    pub fn guards_label(&self) -> String {
        let mut parts = Vec::new();
        if let Some(wait) = &self.wait {
            parts.push(format!("wait={}", wait.label()));
        }
        if let Some(expect) = &self.expect {
            parts.push(format!("expect={}", expect.label()));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!(" {}", parts.join(" "))
        }
    }
}

pub fn load_steps(path: &Path) -> Result<Vec<ActionStep>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut steps = Vec::new();
    for (index, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        steps.push(
            ActionStep::parse(line)
                .map_err(|e| format!("{}:{}: {e}", path.display(), index + 1))?,
        );
    }
    Ok(steps)
}
