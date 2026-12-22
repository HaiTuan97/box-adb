//! MCP tool handlers (input).

use serde_json::{Value, json};

use box_adb::AdbClient;
use box_proto::ControlMsg;

use crate::input::{
    adb_key_command, gesture_duration, integer_arg, parse_key_metastate, run_gesture, screen_size,
    send_text_action,
};
use crate::operations;
use crate::session::{pick_serial, with_agent_action};

pub(crate) fn call(name: &str, args: &Value) -> Result<Value, String> {
    let serial_opt = args.get("serial").and_then(Value::as_str);
    match name {
        "box_key" => {
            let key = integer_arg(args, "keycode")?;
            if key < 0 { return Err("keycode must be nonnegative".into()); }
            let meta = parse_key_metastate(args)?;
            let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&adb, serial_opt)?;
            let transport = if with_agent_action(&adb, &serial, |remote| {
                if meta == 0 {
                    remote.inject_key(key)?;
                } else {
                    remote.send_pipelined(&ControlMsg::InjectKeyMeta { keycode: key, metastate: meta })?;
                    remote.flush()?;
                    remote.ping(0)?;
                }
                Ok(())
            })?.is_some() {
                "fast_socket"
            } else {
                operations::checked_shell(&adb, &serial, &adb_key_command(key, meta)?)?;
                "adb"
            };
            Ok(json!({ "keycode": key, "metastate": meta, "serial": serial, "transport": transport }))
        }
        "box_text" => {
            let text = args.get("text").and_then(Value::as_str).ok_or("missing 'text'")?;
            let paste = args.get("paste").and_then(Value::as_bool).unwrap_or(true);
            let clear_first = args.get("clear_first").and_then(Value::as_bool).unwrap_or(false);
            let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&adb, serial_opt)?;
            with_agent_action(&adb, &serial, |r| send_text_action(r, text, paste, clear_first))?
                .ok_or("Android agent unavailable for text input")?;
            Ok(json!({
                "chars": text.chars().count(),
                "paste": paste,
                "clear_first": clear_first,
                "transport": "fast_socket"
            }))
        }
        "box_swipe" => {
            let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&adb, serial_opt)?;
            let ms = gesture_duration(args, 300)?;
            let (from, to, label) = match (args.get("from"), args.get("to")) {
                (Some(from), Some(to)) => (
                    (integer_arg(from, "x")?, integer_arg(from, "y")?),
                    (integer_arg(to, "x")?, integer_arg(to, "y")?),
                    "coords",
                ),
                (None, None) => {
                    let dir = args.get("direction").and_then(Value::as_str).ok_or("missing direction or coordinates")?;
                    let (w, h) = screen_size(&adb, &serial)?;
                    let (from, to) = match dir {
                        "up" => ((w / 2, h * 3 / 4), (w / 2, h / 4)),
                        "down" => ((w / 2, h / 4), (w / 2, h * 3 / 4)),
                        "left" => ((w * 3 / 4, h / 2), (w / 4, h / 2)),
                        "right" => ((w / 4, h / 2), (w * 3 / 4, h / 2)),
                        _ => return Err("direction must be up|down|left|right".into()),
                    };
                    (from, to, dir)
                }
                _ => return Err("both from and to are required".into()),
            };
            let transport = run_gesture(&adb, &serial, from, to, ms)?;
            Ok(json!({ "swiped": label, "from": from, "to": to, "duration_ms": ms, "transport": transport }))
        }
        "box_long_press" => {
            let point = (integer_arg(args, "x")?, integer_arg(args, "y")?);
            let ms = gesture_duration(args, 600)?;
            let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
            let serial = pick_serial(&adb, serial_opt)?;
            let transport = run_gesture(&adb, &serial, point, point, ms)?;
            Ok(json!({ "long_pressed": point, "duration_ms": ms, "transport": transport }))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}
