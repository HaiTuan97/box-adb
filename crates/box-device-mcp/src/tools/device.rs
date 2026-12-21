//! MCP tool handlers (device).

use serde_json::{Value, json};

use box_adb::AdbClient;

use crate::session::{pick_serial, with_cached_remote_with_serial};
use crate::validate::validate_package_name;

pub(crate) fn call(name: &str, args: &Value) -> Result<Value, String> {
    let serial_opt = args.get("serial").and_then(Value::as_str);
    match name {
        "box_device_status" => {
            let parse_wifi_ip = |wlan: &str| -> Option<String> {
                wlan.lines().find_map(|line| {
                    let after = line.trim().strip_prefix("inet ")?;
                    let cidr = after.split_whitespace().next()?;
                    Some(cidr.split('/').next()?.to_owned())
                })
            };
            match with_cached_remote_with_serial(serial_opt, |r| {
                let m = r.exec_shell("getprop ro.product.model").map_err(|e| format!("{e:?}"))?;
                let d = r.exec_shell("getprop ro.product.device").map_err(|e| format!("{e:?}"))?;
                let v = r.exec_shell("getprop ro.build.version.release").map_err(|e| format!("{e:?}"))?;
                let wlan = r.exec_shell("ip -f inet addr show wlan0").unwrap_or_default();
                Ok((m, d, v, wlan))
            }) {
                Ok((serial, (model, device, release, wlan))) => {
                    return Ok(json!({
                        "serial": serial,
                        "model": model.trim(),
                        "device": device.trim(),
                        "android_version": release.trim(),
                        "wifi_ip": parse_wifi_ip(&wlan),
                        "transport": "fast_socket",
                    }));
                }
                Err(e)
                    if e.contains("offline")
                        || e.contains("not found")
                        || e.contains("unauthorized")
                        || e.contains("multiple devices")
                        || e.contains("duplicate device alias") =>
                {
                    return Err(e);
                }
                Err(_) => {}
            }
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let model = client.shell(&serial, "getprop ro.product.model").map_err(|e| e.to_string())?;
            let device = client.shell(&serial, "getprop ro.product.device").map_err(|e| e.to_string())?;
            let release = client.shell(&serial, "getprop ro.build.version.release").map_err(|e| e.to_string())?;
            let wlan = client.shell(&serial, "ip -f inet addr show wlan0").unwrap_or_default();
            Ok(json!({
                "serial": serial,
                "model": model.trim(),
                "device": device.trim(),
                "android_version": release.trim(),
                "wifi_ip": parse_wifi_ip(&wlan),
                "transport": "adb",
            }))
        }
        "box_device_apps" => {
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&client, serial_opt)?;
            let filter = args.get("filter").and_then(Value::as_str);
            let apps: Vec<String> = client
                .list_apps(&serial)
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|p| filter.is_none_or(|f| p.contains(f)))
                .collect();
            Ok(json!({ "serial": serial, "packages": apps }))
        }
        "box_device_launch" => {
            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let pkg = args.get("package").and_then(Value::as_str).ok_or("missing 'package'")?;
            validate_package_name(pkg)?;
            let serial = pick_serial(&client, serial_opt)?;
            let out = client.launch_app(&serial, pkg).map_err(|e| e.to_string())?;
            let trimmed = out.trim();
            if trimmed.contains("No activities found") || trimmed.contains("monkey aborted") {
                return Err(format!("failed to launch {pkg}: {trimmed}"));
            }
            Ok(json!({ "launched": pkg, "output": trimmed }))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}
