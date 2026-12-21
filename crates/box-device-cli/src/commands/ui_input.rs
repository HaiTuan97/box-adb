//! `box-adb device` CLI command handlers (ui_input).

use std::collections::BTreeMap;
use std::fs;
use std::time::Duration;

use box_adb::AdbClient;
use box_proto::FrameFormat;
use box_ui::{By, find_all};

use crate::agent::connect_remote;
use crate::shm;
use crate::target::pick_serial;
use crate::ui::{
    fast_or_adb_ui_nodes, find_node_fast, found_label, note_pointer_target, note_pointer_target_on,
};

pub(crate) fn run(
    client: &AdbClient,
    args: &[String],
    global_target: Option<&str>,
    aliases: &BTreeMap<String, String>,
    prog: &str,
) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "dump-ui" => {
            let refresh = args.iter().any(|arg| arg == "--refresh");
            let explicit = args
                .iter()
                .skip(1)
                .find(|arg| !arg.starts_with('-'))
                .map(String::as_str);
            let serial = pick_serial(client, explicit.or(global_target), aliases)?;
            let nodes = fast_or_adb_ui_nodes(client, &serial, refresh)?;
            for n in nodes.iter().filter(|n| n.clickable || !n.text.is_empty() || !n.content_desc.is_empty()) {
                let pt = n.bounds.map(|b| b.center());
                println!(
                    "clickable={} center={:?} id={} desc={:?} text={:?}",
                    n.clickable, pt, n.resource_id, n.content_desc, n.text
                );
            }
        }
        "find-text" => {
            let query = args.get(1).ok_or_else(|| format!("usage: {prog} find-text <query> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            // Prefer the live on-device search over the cached host snapshot.
            match connect_remote(client, &serial) {
                Ok((mut remote, _lease)) => match find_node_fast(&mut remote, query) {
                    Ok(Some(node)) => {
                        let (x, y) = node.bounds.center();
                        println!(
                            "tap=({x}, {y}) id={:?} desc={:?} text={:?} clickable={}",
                            node.id, node.desc, node.text, node.clickable
                        );
                    }
                    Ok(None) => println!("no match for {query:?}"),
                    Err(_) => print_snapshot_matches(client, &serial, query)?,
                },
                Err(_) => print_snapshot_matches(client, &serial, query)?,
            }
        }
        "tap-text" => {
            let query = args.get(1).ok_or_else(|| format!("usage: {prog} tap-text <query> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            let (mut remote, _lease) = connect_remote(client, &serial)?;
            let node = find_node_fast(&mut remote, query)?
                .ok_or_else(|| format!("no UI node matches {query:?}"))?;
            let (x, y) = node.bounds.center();
            note_pointer_target_on(&mut remote, x, y);
            remote.tap_fast(x, y).map_err(|e| format!("{e:?}"))?;
            println!("Tapped {} at ({x}, {y}) on {serial}", found_label(&node));
        }
        "force-stop" | "stop" => {
            let pkg = args.get(1).ok_or_else(|| format!("usage: {prog} force-stop <package> [serial_or_alias]"))?;
            if pkg.is_empty()
                || !pkg.contains('.')
                || !pkg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
            {
                return Err(format!("invalid package name: {pkg}"));
            }
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            client.shell(&serial, &format!("am force-stop '{pkg}'")).map_err(|e| e.to_string())?;
            println!("Stopped {pkg} on {serial}");
        }
        "push" => {
            let local = args.get(1).ok_or_else(|| format!("usage: {prog} push <local_path> <remote_path> [serial_or_alias]"))?;
            let remote = args.get(2).ok_or_else(|| format!("usage: {prog} push <local_path> <remote_path> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(3).map(String::as_str).or(global_target), aliases)?;
            let data = fs::read(local).map_err(|e| e.to_string())?;
            client.sync_send(&serial, remote, 0o644, 1_700_000_000, &data).map_err(|e| e.to_string())?;
            println!("Pushed {local} -> {remote} ({} bytes)", data.len());
        }
        "screenshot" | "screencap" => {
            let save_path = args.get(1).map(String::as_str).unwrap_or("screenshot.jpg");
            let max_size: u16 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            let serial = pick_serial(client, args.get(3).map(String::as_str).or(global_target), aliases)?;
            if max_size == 0
                && let Some((w, h, data)) = shm::read_fresh_jpeg(&serial, 500)
            {
                fs::write(save_path, &data).map_err(|e| e.to_string())?;
                println!("Saved {w}x{h} screenshot -> {save_path} ({} bytes, shm)", data.len());
                return Ok(());
            }
            let (mut remote, _lease) = connect_remote(client, &serial)?;
            let (w, h, data) = remote
                .get_frame(max_size, FrameFormat::Jpeg, 85)
                .map_err(|e| format!("{e:?}"))?;
            fs::write(save_path, &data).map_err(|e| e.to_string())?;
            println!("Saved {w}x{h} screenshot -> {save_path} ({} bytes)", data.len());
        }
        "tap" => {
            let x: i32 = args.get(1).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} tap <x> <y> [serial_or_alias]"))?;
            let y: i32 = args.get(2).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} tap <x> <y> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(3).map(String::as_str).or(global_target), aliases)?;
            note_pointer_target(client, &serial, x, y);
            let (mut remote, _lease) = connect_remote(client, &serial)?;
            remote.tap_fast(x, y).map_err(|e| format!("{e:?}"))?;
            println!("Tapped ({x}, {y}) on {serial}");
        }
        "swipe" => {
            let x1: i32 = args.get(1).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let y1: i32 = args.get(2).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let x2: i32 = args.get(3).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let y2: i32 = args.get(4).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} swipe <x1> <y1> <x2> <y2> [duration_ms] [serial_or_alias]"))?;
            let dur_ms: u64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(300);
            let serial_arg = if args.get(5).and_then(|s| s.parse::<u64>().ok()).is_some() {
                args.get(6).map(String::as_str)
            } else {
                args.get(5).map(String::as_str)
            };
            let serial = pick_serial(client, serial_arg.or(global_target), aliases)?;
            let (mut remote, _lease) = connect_remote(client, &serial)?;
            remote.timed_swipe((x1, y1), (x2, y2), Duration::from_millis(dur_ms)).map_err(|e| format!("{e:?}"))?;
            println!("Swiped ({x1},{y1}) -> ({x2},{y2}) on {serial}");
        }
        "key" => {
            let keycode: i32 = args.get(1).and_then(|s| s.parse().ok()).ok_or_else(|| format!("usage: {prog} key <keycode> [serial_or_alias]"))?;
            let serial = pick_serial(client, args.get(2).map(String::as_str).or(global_target), aliases)?;
            let (mut remote, _lease) = connect_remote(client, &serial)?;
            remote.inject_key(keycode).map_err(|e| format!("{e:?}"))?;
            println!("Sent keycode {keycode} on {serial}");
        }
        "logcat" => {
            let mut lines_count: usize = 50;
            let mut pos: Vec<&str> = Vec::new();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--lines" | "-t" => {
                        lines_count = args
                            .get(i + 1)
                            .and_then(|s| s.parse().ok())
                            .ok_or_else(|| format!("usage: {prog} logcat [filter] [-d] [-t N|--lines N] [serial_or_alias]"))?;
                        i += 2;
                    }
                    "-d" => {
                        i += 1;
                    }
                    s if s.starts_with("--lines=") => {
                        lines_count = s["--lines=".len()..]
                            .parse()
                            .map_err(|_| format!("usage: {prog} logcat [filter] [-d] [-t N|--lines N] [serial_or_alias]"))?;
                        i += 1;
                    }
                    _ => {
                        pos.push(args[i].as_str());
                        i += 1;
                    }
                }
            }
            let connected_serials: Vec<String> = client
                .list_devices()
                .map(|ds| ds.into_iter().map(|d| d.serial).collect())
                .unwrap_or_default();
            let (filter, explicit) = match pos.as_slice() {
                [] => (None, None),
                [a] if aliases.contains_key(*a) || connected_serials.iter().any(|s| s == a) => (None, Some(*a)),
                [a] => (Some(*a), None),
                [f, s, ..] => (Some(*f), Some(*s)),
            };
            let serial = pick_serial(client, explicit.or(global_target), aliases)?;
            for line in client.recent_logcat(&serial, filter, lines_count).map_err(|e| e.to_string())? {
                println!("{line}");
            }
        }
        _ => unreachable!("routed by dispatcher: {cmd}"),
    }
    Ok(())
}

fn print_snapshot_matches(client: &AdbClient, serial: &str, query: &str) -> Result<(), String> {
    let nodes = fast_or_adb_ui_nodes(client, serial, false)?;
    let mut matches = find_all(&nodes, &By::TextContains(query));
    matches.extend(find_all(&nodes, &By::DescContains(query)));
    for m in matches {
        let pt = m.bounds.map(|b| b.jittered_point(1));
        println!("tap={pt:?} id={} desc={:?} text={:?}", m.resource_id, m.content_desc, m.text);
    }
    Ok(())
}
