//! `box-adb device` CLI command handlers (ports_text).

use std::collections::BTreeMap;
use std::time::Duration;

use box_adb::AdbClient;
use box_proto::{ControlMsg, DisplayPowerMode};

use crate::agent::connect_remote;
use crate::target::pick_serial;
use crate::ui::note_pointer_target;

pub(crate) fn run(
    client: &AdbClient,
    args: &[String],
    global_target: Option<&str>,
    aliases: &BTreeMap<String, String>,
    prog: &str,
) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "forwards" => {
            for f in client.list_forwards().map_err(|e| e.to_string())? {
                println!("{}\t{}\t{}", f.serial, f.local, f.remote);
            }
        }
        "forward" => {
            let norebind = args.iter().skip(1).any(|a| a == "--no-rebind");
            let filtered: Vec<&str> = args
                .iter()
                .skip(1)
                .map(String::as_str)
                .filter(|a| *a != "--no-rebind")
                .collect();
            match filtered.first().copied() {
                Some("--list") => {
                    for f in client.list_forwards().map_err(|e| e.to_string())? {
                        println!("{}\t{}\t{}", f.serial, f.local, f.remote);
                    }
                }
                Some("--remove-all") => {
                    let target = filtered.get(1).copied().or(global_target);
                    let serial = pick_serial(client, target, aliases)?;
                    let forwards = client.list_forwards().map_err(|e| e.to_string())?;
                    let mut count = 0usize;
                    for f in forwards.into_iter().filter(|f| f.serial == serial) {
                        client.kill_forward(&serial, &f.local).map_err(|e| e.to_string())?;
                        count += 1;
                    }
                    println!("Removed {count} forward(s) on {serial}");
                }
                Some("--remove") => {
                    let local = filtered.get(1).copied().ok_or_else(|| format!("usage: {prog} forward --remove <local> [serial_or_alias]"))?;
                    let serial = pick_serial(client, filtered.get(2).copied().or(global_target), aliases)?;
                    client.kill_forward(&serial, local).map_err(|e| e.to_string())?;
                    println!("Removed forward {local} on {serial}");
                }
                _ => {
                    let local = filtered.first().copied().ok_or_else(|| format!("usage: {prog} forward <local> <remote> [serial_or_alias]"))?;
                    let remote = filtered.get(1).copied().ok_or_else(|| format!("usage: {prog} forward <local> <remote> [serial_or_alias]"))?;
                    let serial = pick_serial(client, filtered.get(2).copied().or(global_target), aliases)?;
                    if norebind {
                        client.forward_norebind(&serial, local, remote).map_err(|e| e.to_string())?;
                    } else {
                        client.forward(&serial, local, remote).map_err(|e| e.to_string())?;
                    }
                    println!("Forwarded {local} -> {remote} on {serial}");
                }
            }
        }
        "kill-forward" => {
            let local = args.get(1).ok_or_else(|| format!("usage: {prog} kill-forward <local> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            client.kill_forward(&serial, local).map_err(|e| e.to_string())?;
            println!("Removed forward {local} on {serial}");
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
            let explicit = pos.get(1).copied();
            let serial = pick_serial(client, explicit.or(global_target), aliases)?;
            let (mut remote, _lease) = connect_remote(client, &serial)?;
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
            }
            remote.set_clipboard(text, paste).map_err(|e| format!("{e:?}"))?;
            println!("Typed {} chars on {serial} (paste={paste}, clear_first={clear_first})", text.chars().count());
        }
        "long-press" => {
            let x: i32 = args.get(1).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} long-press <x> <y> [duration_ms] [serial_or_alias]"))?;
            let y: i32 = args.get(2).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} long-press <x> <y> [duration_ms] [serial_or_alias]"))?;
            let dur_ms: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(600);
            let serial_arg = if args.get(3).and_then(|s| s.parse::<u64>().ok()).is_some() {
                args.get(4).map(String::as_str)
            } else {
                args.get(3).map(String::as_str)
            };
            let serial = pick_serial(client, serial_arg.or(global_target), aliases)?;
            note_pointer_target(client, &serial, x, y);
            let (mut remote, _lease) = connect_remote(client, &serial)?;
            remote.timed_swipe((x, y), (x, y), Duration::from_millis(dur_ms)).map_err(|e| format!("{e:?}"))?;
            println!("Long-pressed ({x}, {y}) for {dur_ms} ms on {serial}");
        }
        "screen" => {
            let state = args.get(1).map(String::as_str).ok_or_else(|| format!("usage: {prog} screen <on|off|wake> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            match state {
                "on" => {
                    if let Ok((mut remote, _lease)) = connect_remote(client, &serial) {
                        remote.set_display_power(DisplayPowerMode::On).map_err(|e| format!("{e:?}"))?;
                    } else {
                        client.shell(&serial, "input keyevent 224").map_err(|e| e.to_string())?;
                    }
                }
                "off" => {
                    if let Ok((mut remote, _lease)) = connect_remote(client, &serial) {
                        remote.set_display_power(DisplayPowerMode::Off).map_err(|e| format!("{e:?}"))?;
                    } else {
                        client.shell(&serial, "input keyevent 223").map_err(|e| e.to_string())?;
                    }
                }
                "wake" => {
                    client.shell(&serial, "input keyevent 224").map_err(|e| e.to_string())?;
                }
                _ => return Err(format!("usage: {prog} screen <on|off|wake> [serial_or_alias]")),
            }
            println!("Screen {state} on {serial}");
        }
        "clipboard" => {
            let sub = args.get(1).map(String::as_str).ok_or_else(|| format!("usage: {prog} clipboard <get|set <text> [--paste]> [serial_or_alias]"))?;
            match sub {
                "get" => {
                    let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
                    let (mut remote, _lease) = connect_remote(client, &serial)?;
                    println!("{}", remote.get_clipboard().map_err(|e| format!("{e:?}"))?);
                }
                "set" => {
                    let paste = args.iter().skip(2).any(|a| a == "--paste");
                    let pos: Vec<&str> = args.iter().skip(2).filter(|a| a.as_str() != "--paste").map(String::as_str).collect();
                    let text = pos.first().copied().ok_or_else(|| format!("usage: {prog} clipboard set <text> [--paste] [serial_or_alias]"))?;
                    let serial = pick_serial(client, pos.get(1).copied().or(global_target), aliases)?;
                    let (mut remote, _lease) = connect_remote(client, &serial)?;
                    remote.set_clipboard(text, paste).map_err(|e| format!("{e:?}"))?;
                    println!("Set clipboard ({} chars, paste={paste}) on {serial}", text.chars().count());
                }
                _ => return Err(format!("usage: {prog} clipboard <get|set <text> [--paste]> [serial_or_alias]")),
            }
        }
        _ => unreachable!("routed by dispatcher: {cmd}"),
    }
    Ok(())
}
