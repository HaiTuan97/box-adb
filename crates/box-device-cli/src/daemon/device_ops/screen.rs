//! `box-adb device` command handlers (screen).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use box_adb::Transport;
use box_proto::{ControlMsg, TouchAction};
use box_ui::{By, find_all};

use crate::daemon::state::DaemonState;

pub(crate) fn run(
    state: &DaemonState,
    _cwd: &Path,
    args: &[String],
    global_target: Option<&str>,
    aliases: &BTreeMap<String, String>,
    out: &mut String,
    transport: Transport,
) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let prog = "box-adb device";
    match cmd {
        "devices" => {
            let devices = if transport == Transport::Native {
                state.current_devices()?
            } else {
                transport.devices().map_err(|e| e.to_string())?
            };
            for d in devices {
                let alias = aliases
                    .iter()
                    .find(|(_, v)| *v == &d.serial)
                    .map(|(k, _)| k.as_str())
                    .unwrap_or("-");
                out.push_str(&format!(
                    "{}\t{}\t{:?}\tmodel={}\tdevice={}\n",
                    alias,
                    d.serial,
                    d.state,
                    d.model.as_deref().unwrap_or("-"),
                    d.device.as_deref().unwrap_or("-")
                ));
            }
        }
        "tap" => {
            let x: i32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} tap <x> <y> [serial_or_alias]"))?;
            let y: i32 = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} tap <x> <y> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(3).map(String::as_str).or(global_target), aliases)?;
            if crate::record::is_active()
                && let Ok(nodes) = state.fast_ui_nodes(&serial)
                && let Some(target) = crate::record::target_at(&nodes, x, y)
            {
                crate::record::note_target(target);
            }
            state.with_warm_remote(&serial, |remote| {
                remote
                    .send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Down,
                        pointer_id: 1,
                        x,
                        y,
                    })
                    .map_err(|e| format!("{e:?}"))?;
                remote
                    .send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Up,
                        pointer_id: 1,
                        x,
                        y,
                    })
                    .map_err(|e| format!("{e:?}"))?;
                remote.flush().map_err(|e| format!("{e:?}"))
            })?;
            out.push_str(&format!("Tapped ({x}, {y}) on {serial}\n"));
        }
        "key" => {
            let keycode: i32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} key <keycode> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            state.with_warm_remote(&serial, |remote| {
                remote
                    .send_pipelined(&ControlMsg::InjectKeyFast { keycode })
                    .map_err(|e| format!("{e:?}"))?;
                remote.flush().map_err(|e| format!("{e:?}"))
            })?;
            out.push_str(&format!("Sent keycode {keycode} on {serial}\n"));
        }
        "swipe" => {
            let x1: i32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let y1: i32 = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let x2: i32 = args
                .get(3)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let y2: i32 = args
                .get(4)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let (dur_ms, explicit) = match args.get(5).and_then(|s| s.parse::<u64>().ok()) {
                Some(ms) => (ms, args.get(6).map(String::as_str)),
                None => (300, args.get(5).map(String::as_str)),
            };
            let serial = state.pick_serial(explicit.or(global_target), aliases)?;
            state.with_warm_remote(&serial, |remote| {
                remote
                    .timed_swipe((x1, y1), (x2, y2), Duration::from_millis(dur_ms))
                    .map_err(|e| format!("{e:?}"))
            })?;
            out.push_str(&format!("Swiped ({x1},{y1}) -> ({x2},{y2}) on {serial}\n"));
        }
        "long-press" => {
            let x: i32 = args
                .get(1)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} long-press <x> <y> [duration_ms] [serial_or_alias]"))?;
            let y: i32 = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("usage: {prog} long-press <x> <y> [duration_ms] [serial_or_alias]"))?;
            let (dur_ms, explicit) = match args.get(3).and_then(|s| s.parse::<u64>().ok()) {
                Some(ms) => (ms, args.get(4).map(String::as_str)),
                None => (600, args.get(3).map(String::as_str)),
            };
            let serial = state.pick_serial(explicit.or(global_target), aliases)?;
            if crate::record::is_active()
                && let Ok(nodes) = state.fast_ui_nodes(&serial)
                && let Some(target) = crate::record::target_at(&nodes, x, y)
            {
                crate::record::note_target(target);
            }
            state.with_warm_remote(&serial, |remote| {
                remote
                    .timed_swipe((x, y), (x, y), Duration::from_millis(dur_ms))
                    .map_err(|e| format!("{e:?}"))
            })?;
            out.push_str(&format!("Long-pressed ({x}, {y}) for {dur_ms}ms on {serial}\n"));
        }
        "dump-ui" => {
            let serial =
                state.pick_serial(args.get(1).map(String::as_str).or(global_target), aliases)?;
            let nodes = state.fast_ui_nodes(&serial)?;
            for n in nodes
                .iter()
                .filter(|n| n.clickable || !n.text.is_empty() || !n.content_desc.is_empty())
            {
                let pt = n.bounds.map(|b| b.center());
                out.push_str(&format!(
                    "clickable={} center={:?} id={} desc={:?} text={:?}\n",
                    n.clickable, pt, n.resource_id, n.content_desc, n.text
                ));
            }
        }
        "find-text" => {
            let query = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} find-text <query> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            match state.with_warm_remote(&serial, |remote| crate::ui::find_node_fast(remote, query)) {
                Ok(Some(node)) => {
                    let (x, y) = node.bounds.center();
                    out.push_str(&format!(
                        "tap=({x}, {y}) id={:?} desc={:?} text={:?} clickable={}\n",
                        node.id, node.desc, node.text, node.clickable
                    ));
                }
                Ok(None) => out.push_str(&format!("no match for {query:?}\n")),
                Err(_) => {
                    let nodes = state.fast_ui_nodes(&serial)?;
                    let mut matches = find_all(&nodes, &By::TextContains(query));
                    matches.extend(find_all(&nodes, &By::DescContains(query)));
                    for m in matches {
                        let pt = m.bounds.map(|b| b.jittered_point(1));
                        out.push_str(&format!(
                            "tap={pt:?} id={} desc={:?} text={:?}\n",
                            m.resource_id, m.content_desc, m.text
                        ));
                    }
                }
            }
        }
        "tap-text" => {
            let query = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} tap-text <query> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            let (node, x, y) = state.with_warm_remote(&serial, |remote| {
                let node = crate::ui::find_node_fast(remote, query)?
                    .ok_or_else(|| format!("no UI node matches {query:?}"))?;
                let (x, y) = node.bounds.center();
                crate::ui::note_pointer_target_on(remote, x, y);
                remote.tap_fast(x, y).map_err(|e| format!("{e:?}"))?;
                Ok((node, x, y))
            })?;
            out.push_str(&format!(
                "Tapped {} at ({x}, {y}) on {serial}\n",
                crate::ui::found_label(&node)
            ));
        }
        _ => unreachable!("routed by dispatcher"),
    }
    Ok(())
}
