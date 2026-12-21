//! MCP tool handlers (apps).

use std::path::Path;

use serde_json::{Value, json};

use box_adb::AdbClient;

use crate::session::pick_serial;
use crate::validate::{general_shell_disabled, validate_package_name};

pub(crate) fn call(name: &str, args: &Value) -> Result<Value, String> {
    let serial_opt = args.get("serial").and_then(Value::as_str);
    match name {
        "box_app_install" => {
            let local = args.get("local_path").and_then(Value::as_str).ok_or("missing 'local_path'")?;
            let keep_data = args.get("keep_data").and_then(Value::as_bool).unwrap_or(true);
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let res = client
                .install_apk(&serial, Path::new(local), keep_data)
                .map_err(|e| e.to_string())?;
            Ok(json!({
                "serial": serial,
                "local_path": local,
                "keep_data": keep_data,
                "output": res.stdout_lossy().trim(),
                "exit_code": res.exit_code,
            }))
        }
        "box_app_uninstall" => {
            let pkg = args.get("package").and_then(Value::as_str).ok_or("missing 'package'")?;
            validate_package_name(pkg)?;
            let keep_data = args.get("keep_data").and_then(Value::as_bool).unwrap_or(false);
            let confirm = args.get("confirm").and_then(Value::as_bool).unwrap_or(false);
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let res = client
                .uninstall_app(&serial, pkg, keep_data, confirm)
                .map_err(|e| e.to_string())?;
            Ok(json!({
                "serial": serial,
                "package": pkg,
                "output": res.stdout_lossy().trim(),
                "exit_code": res.exit_code,
            }))
        }
        "box_logcat" => {
            let filter = args.get("filter").and_then(Value::as_str);
            let max_lines = args.get("lines").and_then(Value::as_u64).unwrap_or(50).clamp(1, 500) as usize;
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let lines = client
                .recent_logcat(&serial, filter, max_lines)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "serial": serial, "lines": lines, "dropped": 0 }))
        }
        "box_reverse_list" => {
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let revs: Vec<Value> = client
                .list_reverses(&serial)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|r| json!({ "remote": r.remote, "local": r.local }))
                .collect();
            Ok(json!({ "serial": serial, "reverses": revs }))
        }
        "box_reverse_add" => {
            if general_shell_disabled() {
                return Err("box_reverse_add is disabled when BOX_REMOTE_READ_ONLY_SHELL=1".to_owned());
            }
            let remote = args.get("remote").and_then(Value::as_str).ok_or("missing 'remote'")?;
            let local = args.get("local").and_then(Value::as_str).ok_or("missing 'local'")?;
            let valid_ep = |ep: &str| {
                !ep.is_empty()
                    && !ep
                        .bytes()
                        .any(|b| b == b';' || b == 0 || b.is_ascii_whitespace() || b.is_ascii_control())
            };
            if !valid_ep(remote) || !valid_ep(local) {
                return Err("invalid reverse endpoint specification".to_owned());
            }
            if local.starts_with("localfilesystem:") || local == "tcp:5037" {
                return Err(format!("disallowed reverse host target: {local}"));
            }
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            client.reverse(&serial, remote, local).map_err(|e| e.to_string())?;
            Ok(json!({ "serial": serial, "remote": remote, "local": local }))
        }
        "box_reverse_remove" => {
            let remote = args.get("remote").and_then(Value::as_str).ok_or("missing 'remote'")?;
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            client.kill_reverse(&serial, remote).map_err(|e| e.to_string())?;
            Ok(json!({ "serial": serial, "removed": remote }))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}
