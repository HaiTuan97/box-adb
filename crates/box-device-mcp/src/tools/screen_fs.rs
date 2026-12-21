//! MCP tool handlers (screen_fs).

use std::fs;

use serde_json::{Value, json};

use box_adb::AdbClient;
use box_proto::FrameFormat;

use crate::operations;
use crate::session::{pick_serial, with_cached_remote};
use crate::validate::{build_intent_cmd, general_shell_disabled, validate_readonly_shell};

pub(crate) fn call(name: &str, args: &Value) -> Result<Value, String> {
    let serial_opt = args.get("serial").and_then(Value::as_str);
    match name {
        "box_screenshot" => {
            let default_path = std::env::temp_dir().join("box-screenshot.jpg");
            let path_buf = args
                .get("save_path")
                .and_then(Value::as_str)
                .map(std::path::PathBuf::from)
                .unwrap_or(default_path);
            let path = path_buf.as_path();
            let max_size = match args.get("max_size") {
                None => 0,
                Some(value) => value.as_u64().and_then(|n| u16::try_from(n).ok()).ok_or("invalid max_size")?,
            };
            let format = if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("png")) {
                FrameFormat::Png
            } else {
                FrameFormat::Jpeg
            };
            if let Ok((_, _, bytes)) = with_cached_remote(serial_opt, |r| {
                r.get_frame(max_size, format, 85).map_err(|e| format!("{e:?}"))
            }) {
                return operations::screenshot_output(bytes, path, max_size, "fast_socket");
            }
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let png = operations::capture_screencap(&client, &serial)?;
            operations::screenshot_output(png, path, max_size, "screencap")
        }
        "box_fs_list" => {
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let path = args.get("path").and_then(Value::as_str).ok_or("missing 'path'")?;
            let serial = pick_serial(&client, serial_opt)?;
            let entries: Vec<Value> = client
                .sync_list(&serial, path)
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|e| e.name != "." && e.name != "..")
                .map(|e| json!({ "name": e.name, "size": e.size, "mode": e.mode }))
                .collect();
            Ok(json!({ "path": path, "entries": entries }))
        }
        "box_fs_pull" => {
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let remote = args.get("remote_path").and_then(Value::as_str).ok_or("missing 'remote_path'")?;
            let local = args.get("save_path").and_then(Value::as_str).ok_or("missing 'save_path'")?;
            let serial = pick_serial(&client, serial_opt)?;
            let bytes = client.sync_recv(&serial, remote).map_err(|e| e.to_string())?;
            fs::write(local, &bytes).map_err(|e| e.to_string())?;
            Ok(json!({ "remote_path": remote, "save_path": local, "bytes": bytes.len() }))
        }
        "box_shell" => {
            if general_shell_disabled() {
                return Err("box_shell is disabled for this MCP session; use box_shell_ro".into());
            }
            let cmd = args.get("cmd").and_then(Value::as_str).ok_or("missing 'cmd'")?;
            if let Ok(out) = with_cached_remote(serial_opt, |r| {
                r.exec_shell(cmd).map_err(|e| format!("{e:?}"))
            }) {
                return Ok(json!({ "output": out, "transport": "fast_socket" }));
            }
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let res = client.shell_v2(&serial, cmd).map_err(|e| format!("unknown_status: {e}"))?;
            Ok(json!({
                "output": res.stdout_lossy(),
                "stderr": res.stderr_lossy(),
                "exit_code": res.exit_code,
                "transport": "adb_v2"
            }))
        }
        "box_shell_ro" => {
            let raw = args.get("cmd").and_then(Value::as_str).ok_or("missing 'cmd'")?;
            let cmd = validate_readonly_shell(raw)?;
            if let Ok(out) = with_cached_remote(serial_opt, |r| {
                r.exec_shell(&cmd).map_err(|e| format!("{e:?}"))
            }) {
                return Ok(json!({ "output": out, "transport": "fast_socket" }));
            }
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let res = client.shell_v2(&serial, &cmd).map_err(|e| format!("unknown_status: {e}"))?;
            Ok(json!({
                "output": res.stdout_lossy(),
                "stderr": res.stderr_lossy(),
                "exit_code": res.exit_code,
                "transport": "adb_v2"
            }))
        }
        "box_intent" => {
            let cmd = build_intent_cmd(args)?;
            let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&adb, serial_opt)?;
            let output = operations::checked_shell(&adb, &serial, &cmd)?;
            if output.lines().any(|line| line.trim_start().starts_with("Error"))
                || !output.lines().any(|line| line.trim() == "Status: ok")
            {
                return Err(format!("Android did not confirm activity launch: {}", output.trim()));
            }
            Ok(json!({ "cmd": cmd, "output": output, "serial": serial, "transport": "adb" }))
        }
        "box_device_force_stop" => {
            let package = args.get("package").and_then(Value::as_str).ok_or("missing package")?;
            let clear = args.get("clear_data").and_then(Value::as_bool).unwrap_or(false);
            let confirm = args.get("confirm").and_then(Value::as_bool).unwrap_or(false);
            let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&adb, serial_opt)?;
            operations::stop_app(&adb, &serial, package, clear, confirm)
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}
