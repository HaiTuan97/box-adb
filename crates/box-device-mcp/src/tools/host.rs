//! MCP tool handlers (host).

use serde_json::{Value, json};

use box_adb::{AdbClient, default_alias_path, load_aliases_checked};

use crate::operations;
use crate::session::{REMOTE_POOL, pick_serial, with_agent_action, with_cached_remote};
use crate::validate::validate_push_remote_path;

pub(crate) fn call(name: &str, args: &Value) -> Result<Value, String> {
    let serial_opt = args.get("serial").and_then(Value::as_str);
    match name {
        "box_screen" => {
            let state = args.get("state").and_then(Value::as_str);
            if state.is_some_and(|state| !matches!(state, "on" | "off" | "wake")) {
                return Err("state must be on, off or wake".into());
            }
            let stay_awake = args.get("stay_awake").and_then(Value::as_bool);
            let unlock = args.get("unlock").and_then(Value::as_bool).unwrap_or(false);
            let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&adb, serial_opt)?;
            let transport = if let Some(state) = state {
                if state == "wake" || std::env::var_os("BOX_REMOTE_ADB_ONLY").is_some() {
                    operations::change_screen(&adb, &serial, state)?;
                    "adb"
                } else if let Ok(display_id) = operations::physical_display_id(&adb, &serial) {
                    let enabled = state == "on";
                    let mode = if enabled { box_proto::DisplayPowerMode::On } else { box_proto::DisplayPowerMode::Off };
                    if with_agent_action(&serial, |remote| remote.set_display_power(mode))?.is_some() {
                        operations::verify_physical_power(&adb, &serial, display_id, enabled)?;
                        "fast_socket"
                    } else {
                        operations::change_screen(&adb, &serial, state)?;
                        "adb"
                    }
                } else {
                    operations::change_screen(&adb, &serial, state)?;
                    "adb"
                }
            } else { "adb" };
            if unlock {
                // The platform only dismisses a keyguard if policy permits.
                operations::checked_shell(&adb, &serial, "wm dismiss-keyguard")?;
            }
            if let Some(enabled) = stay_awake {
                operations::set_stay_awake(&adb, &serial, enabled)?;
            }
            Ok(json!({ "serial": serial, "state": state, "stay_awake": stay_awake, "transport": transport }))
        }
        "box_fs_push" => {
            let local = args.get("local_path").and_then(Value::as_str).ok_or("missing local_path")?;
            let remote = args.get("remote_path").and_then(Value::as_str).ok_or("missing remote_path")?;
            validate_push_remote_path(remote)?;
            let data = operations::read_upload(local)?;
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            client.sync_send(&serial, remote, 0o644, 1_700_000_000, &data).map_err(|e| e.to_string())?;
            let actual = client.sync_stat(&serial, remote).map_err(|e| e.to_string())?;
            if !actual.is_some_and(|(_, size, _)| size as usize == data.len()) {
                return Err("ADB did not confirm the uploaded file size".into());
            }
            Ok(json!({ "local_path": local, "remote_path": remote, "bytes": data.len(), "serial": serial }))
        }
        "box_clipboard" => {
            let want_get = args.get("get").and_then(Value::as_bool).unwrap_or(false);
            let set_text = args.get("set").and_then(Value::as_str);
            let paste = args.get("paste").and_then(Value::as_bool).unwrap_or(false);
            if let Some(txt) = set_text {
                let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
                let serial = pick_serial(&adb, serial_opt)?;
                with_agent_action(&serial, |r| r.set_clipboard(txt, paste))?
                    .ok_or("Android agent unavailable for clipboard write")?;
                if !want_get {
                    return Ok(json!({ "set": txt.chars().count(), "paste": paste, "transport": "fast_socket" }));
                }
            }
            if !want_get {
                return Err("provide 'set' or set 'get: true' to read clipboard".to_owned());
            }
            let text = with_cached_remote(serial_opt, |r| {
                r.get_clipboard().map_err(|e| format!("{e:?}"))
            })?;
            Ok(json!({ "text": text, "transport": "fast_socket" }))
        }
        "box_device_list" => {
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let aliases = load_aliases_checked(&default_alias_path()).map_err(|e| e.to_string())?;
            let devices: Vec<Value> = client
                .list_devices()
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|d| {
                    let alias = aliases
                        .iter()
                        .find(|(_, v)| *v == &d.serial)
                        .map(|(k, _)| k.as_str());
                    json!({
                        "serial": d.serial,
                        "alias": alias,
                        "model": d.model,
                        "device": d.device,
                        "state": format!("{:?}", d.state),
                        "transport": d.transport,
                        "transport_id": d.transport_id,
                    })
                })
                .collect();
            Ok(json!({ "devices": devices }))
        }
        "box_device_pair" => {
            let addr = args.get("addr").and_then(Value::as_str).ok_or("missing 'addr'")?;
            let code = args.get("pairing_code").and_then(Value::as_str).ok_or("missing 'pairing_code'")?;
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let out = client.pair(addr, code).map_err(|e| e.to_string())?;
            let trimmed = out.trim();
            if trimmed.starts_with("Failed") || trimmed.contains("error") {
                return Err(format!("pairing failed: {trimmed}"));
            }
            Ok(json!({ "addr": addr, "output": trimmed }))
        }
        "box_device_connect" => {
            let addr = args.get("addr").and_then(Value::as_str).ok_or("missing 'addr'")?;
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let out = client.connect_wireless(addr).map_err(|e| e.to_string())?;
            let trimmed = out.trim();
            if trimmed.starts_with("cannot connect") || trimmed.starts_with("failed") {
                return Err(format!("connect failed: {trimmed}"));
            }
            Ok(json!({ "addr": addr, "output": trimmed }))
        }
        "box_device_disconnect" => {
            let addr = args.get("addr").and_then(Value::as_str).ok_or("missing 'addr'")?;
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let out = client.disconnect_wireless(addr).map_err(|e| e.to_string())?;
            if let Ok(mut guard) = REMOTE_POOL.lock()
                && let Some(pool) = guard.as_mut()
                && let Some(old) = pool.sessions.remove(addr)
                && old.owned_forward
            {
                let _ = client.kill_forward(addr, &format!("tcp:{}", old.port));
            }
            Ok(json!({ "addr": addr, "output": out.trim() }))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}
