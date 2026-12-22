//! Input helpers: text injection, key events and gestures.

use std::time::Duration;

use box_adb::AdbClient;
use box_proto::ControlMsg;
use box_client::RemoteClient;
use serde_json::Value;

use crate::operations;
use crate::session::with_agent_action;

const KEYCODE_A: i32 = 29;
const KEYCODE_DEL: i32 = 67;
pub(crate) const META_CTRL_ON: i32 = 0x1000;

/// Send UTF-8 text via `SetClipboard` (bypassing IME/Gboard Telex), optionally clearing the focused field first.
pub fn send_text_via_remote(
    r: &mut RemoteClient,
    text: &str,
    paste: bool,
    clear_first: bool,
) -> Result<(), String> {
    send_text_action(r, text, paste, clear_first).map_err(|e| format!("{e:?}"))
}

pub(crate) fn send_text_action(
    r: &mut RemoteClient, text: &str, paste: bool, clear_first: bool,
) -> Result<(), box_client::RemoteError> {
    if clear_first {
        r.send_pipelined(&ControlMsg::InjectKeyMeta {
            keycode: KEYCODE_A,
            metastate: META_CTRL_ON,
        })?;
        r.send_pipelined(&ControlMsg::InjectKeyFast { keycode: KEYCODE_DEL })?;
        r.flush()?;
    }
    r.set_clipboard(text, paste)
}

pub(crate) fn parse_key_metastate(args: &Value) -> Result<i32, String> {
    let mut meta = match args.get("metastate") {
        None => 0,
        Some(value) => value.as_i64().and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n >= 0).ok_or("invalid metastate")?,
    };
    if let Some(arr) = args.get("modifiers").and_then(Value::as_array) {
        for m in arr {
            let s = m.as_str().ok_or("modifier must be string")?;
            meta |= match s.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => META_CTRL_ON,
                "shift" => 0x0001,
                "alt" => 0x0002,
                "meta" | "super" => 0x10000,
                other => return Err(format!("unsupported modifier: {other}")),
            };
        }
    }
    Ok(meta)
}

pub(crate) fn adb_key_command(key: i32, meta: i32) -> Result<String, String> {
    if meta == 0 {
        return Ok(format!("input keyevent {key}"));
    }
    let groups = [(0x7000, 0x2000, 0x4000, 113, 114), (0x00c1, 0x0040, 0x0080, 59, 60),
        (0x0032, 0x0010, 0x0020, 57, 58), (0x70000, 0x20000, 0x40000, 117, 118)];
    let mut command = "input keycombination".to_owned();
    let mut remaining = meta;
    for (mask, left, right, left_key, right_key) in groups {
        if meta & mask == 0 {
            continue;
        }
        if meta & left != 0 || meta & right == 0 {
            command.push_str(&format!(" {left_key}"));
        }
        if meta & right != 0 {
            command.push_str(&format!(" {right_key}"));
        }
        remaining &= !mask;
    }
    if remaining != 0 {
        return Err("ADB fallback does not support the requested metastate".into());
    }
    command.push_str(&format!(" {key}"));
    Ok(command)
}

pub(crate) fn integer_arg(args: &Value, key: &str) -> Result<i32, String> {
    args.get(key).and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| format!("missing or invalid {key}"))
}

pub(crate) fn gesture_duration(args: &Value, default: u64) -> Result<u64, String> {
    match args.get("duration_ms") {
        None => Ok(default),
        Some(value) => value.as_u64().filter(|n| (1..=10_000).contains(n))
            .ok_or_else(|| "duration_ms must be between 1 and 10000".to_owned()),
    }
}

pub(crate) fn screen_size(adb: &AdbClient, serial: &str) -> Result<(i32, i32), String> {
    let size = operations::checked_shell(adb, serial, "wm size")?;
    let (mut w, mut h) = size.lines().rev().find_map(|line| {
        let (w, h) = line.split_once("size: ")?.1.split_once('x')?;
        Some((w.trim().parse::<i32>().ok()?, h.trim().parse::<i32>().ok()?))
    }).filter(|&(w, h)| (1..=u16::MAX as i32).contains(&w) && (1..=u16::MAX as i32).contains(&h))
        .ok_or("Android screen dimensions unavailable")?;
    let input = operations::checked_shell(adb, serial, "dumpsys input")?;
    let rotation = input.lines().find_map(|line| {
        line.trim().strip_prefix("SurfaceOrientation:")?.trim().parse::<u8>().ok()
    }).or_else(|| {
        input.lines().filter(|line| line.contains("displayId=0,")).find_map(|line| {
            line.split_once("orientation=")?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
        })
    });
    if matches!(rotation, Some(1 | 3)) {
        std::mem::swap(&mut w, &mut h);
    }
    Ok((w, h))
}

pub(crate) fn run_gesture(adb: &AdbClient, serial: &str, from: (i32, i32), to: (i32, i32), ms: u64)
    -> Result<&'static str, String>
{
    if [from.0, from.1, to.0, to.1].into_iter().any(|x| x < 0) {
        return Err("gesture coordinates must be nonnegative".into());
    }
    if with_agent_action(adb, serial, |remote| remote.timed_swipe(from, to, Duration::from_millis(ms)))?.is_some() {
        Ok("fast_socket")
    } else {
        operations::checked_shell(adb, serial, &format!("input swipe {} {} {} {} {ms}", from.0, from.1, to.0, to.1))?;
        Ok("adb")
    }
}
