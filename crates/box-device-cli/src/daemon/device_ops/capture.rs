//! `box-adb device` command handlers (capture).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use box_proto::{ControlMsg, DisplayPowerMode, FrameFormat};

use crate::daemon::output::resolve_path;
use crate::daemon::state::DaemonState;

pub(crate) fn run(
    state: &DaemonState,
    cwd: &Path,
    args: &[String],
    global_target: Option<&str>,
    aliases: &BTreeMap<String, String>,
    out: &mut String,
) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let prog = "box-adb device";
    match cmd {
        "screenshot" | "screencap" => {
            let save_raw = args.get(1).map(String::as_str).unwrap_or("screenshot.jpg");
            let save_path = resolve_path(cwd, save_raw);
            let max_size: u16 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            let serial =
                state.pick_serial(args.get(3).map(String::as_str).or(global_target), aliases)?;
            // Step 3A fast-path: if box-mirror has a fresh shared-memory frame (<500ms old),
            // encode straight from SHM on the host CPU (~2–5 ms vs ~112 ms on device).
            if max_size == 0
                && let Some((w, h, data)) = crate::shm::read_fresh_jpeg(&serial, 500)
            {
                fs::write(&save_path, &data).map_err(|e| e.to_string())?;
                out.push_str(&format!(
                    "Saved {w}x{h} screenshot -> {save_raw} ({} bytes, shm)\n",
                    data.len()
                ));
                return Ok(());
            }
            let (w, h, data) = state.with_warm_remote(&serial, |remote| {
                remote
                    .get_frame(max_size, FrameFormat::Jpeg, 85)
                    .map_err(|e| format!("{e:?}"))
            })?;
            fs::write(&save_path, &data).map_err(|e| e.to_string())?;
            out.push_str(&format!(
                "Saved {w}x{h} screenshot -> {save_raw} ({} bytes)\n",
                data.len()
            ));
        }
        "screen" => {
            let action = args
                .get(1)
                .map(String::as_str)
                .ok_or_else(|| format!("usage: {prog} screen <on|off|wake> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            match action {
                "off" => {
                    state.with_warm_remote(&serial, |r| {
                        r.set_display_power(DisplayPowerMode::Off).map_err(|e| format!("{e:?}"))
                    })?;
                    out.push_str(&format!("Screen OFF on {serial}\n"));
                }
                "on" => {
                    state.with_warm_remote(&serial, |r| {
                        r.set_display_power(DisplayPowerMode::On).map_err(|e| format!("{e:?}"))
                    })?;
                    out.push_str(&format!("Screen ON on {serial}\n"));
                }
                "wake" => {
                    state.with_warm_remote(&serial, |r| {
                        r.set_display_power(DisplayPowerMode::On).map_err(|e| format!("{e:?}"))?;
                        r.send_pipelined(&ControlMsg::InjectKeyFast { keycode: 224 })
                            .map_err(|e| format!("{e:?}"))?;
                        r.flush().map_err(|e| format!("{e:?}"))
                    })?;
                    out.push_str(&format!("Screen WAKE on {serial}\n"));
                }
                _ => return Err(format!("usage: {prog} screen <on|off|wake> [serial_or_alias]")),
            }
        }
        "clipboard" => {
            let sub = args.get(1).map(String::as_str).unwrap_or("get");
            match sub {
                "get" => {
                    let serial = state.pick_serial(
                        args.get(2).map(String::as_str).or(global_target),
                        aliases,
                    )?;
                    let text = state.with_warm_remote(&serial, |r| {
                        r.get_clipboard().map_err(|e| format!("{e:?}"))
                    })?;
                    out.push_str(&text);
                    out.push('\n');
                }
                "set" => {
                    let mut paste = false;
                    let mut pos: Vec<&str> = Vec::new();
                    for a in args.iter().skip(2) {
                        if a == "--paste" {
                            paste = true;
                        } else {
                            pos.push(a.as_str());
                        }
                    }
                    let text = pos
                        .first()
                        .copied()
                        .ok_or_else(|| format!("usage: {prog} clipboard set <text> [--paste] [serial_or_alias]"))?;
                    let serial = state.pick_serial(pos.get(1).copied().or(global_target), aliases)?;
                    state.with_warm_remote(&serial, |r| {
                        r.set_clipboard(text, paste).map_err(|e| format!("{e:?}"))
                    })?;
                    out.push_str(&format!(
                        "Set clipboard ({} chars, paste={paste}) on {serial}\n",
                        text.chars().count()
                    ));
                }
                _ => {
                    return Err(format!(
                        "usage: {prog} clipboard <get|set <text> [--paste]> [serial_or_alias]"
                    ));
                }
            }
        }
        "type" => {
            let mut clear_first = false;
            let mut paste = true;
            let mut pos: Vec<&str> = Vec::new();
            for a in args.iter().skip(1) {
                match a.as_str() {
                    "--clear" => clear_first = true,
                    "--no-paste" => paste = false,
                    _ => pos.push(a.as_str()),
                }
            }
            let text = pos
                .first()
                .copied()
                .ok_or_else(|| format!("usage: {prog} type <text> [--clear] [--no-paste] [serial_or_alias]"))?;
            let serial = state.pick_serial(pos.get(1).copied().or(global_target), aliases)?;
            state.with_warm_remote(&serial, |remote| {
                if clear_first {
                    remote
                        .send_pipelined(&ControlMsg::InjectKeyMeta {
                            keycode: 29,
                            metastate: 0x1000,
                        })
                        .map_err(|e| format!("{e:?}"))?;
                    remote
                        .send_pipelined(&ControlMsg::InjectKeyFast { keycode: 67 })
                        .map_err(|e| format!("{e:?}"))?;
                    remote.flush().map_err(|e| format!("{e:?}"))?;
                    thread::sleep(Duration::from_millis(60));
                }
                remote
                    .set_clipboard(text, paste)
                    .map_err(|e| format!("{e:?}"))
            })?;
            out.push_str(&format!(
                "Typed {} chars on {serial} (paste={paste}, clear={clear_first})\n",
                text.chars().count()
            ));
        }
        _ => unreachable!("routed by dispatcher"),
    }
    Ok(())
}
