//! `box-adb device` command handlers (ports).

use std::collections::BTreeMap;
use std::path::Path;


use crate::daemon::state::DaemonState;

pub(crate) fn run(
    state: &DaemonState,
    _cwd: &Path,
    args: &[String],
    global_target: Option<&str>,
    aliases: &BTreeMap<String, String>,
    out: &mut String,
) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let prog = "box-adb device";
    match cmd {
        "forwards" => {
            for f in state.adb.list_forwards().map_err(|e| e.to_string())? {
                out.push_str(&format!("{}\t{}\t{}\n", f.serial, f.local, f.remote));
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
                    for f in state.adb.list_forwards().map_err(|e| e.to_string())? {
                        out.push_str(&format!("{}\t{}\t{}\n", f.serial, f.local, f.remote));
                    }
                }
                Some("--remove-all") => {
                    let serial = state.pick_serial(filtered.get(1).copied().or(global_target), aliases)?;
                    let forwards = state.adb.list_forwards().map_err(|e| e.to_string())?;
                    let mut count = 0usize;
                    for f in forwards.into_iter().filter(|f| f.serial == serial) {
                        state.adb.kill_forward(&serial, &f.local).map_err(|e| e.to_string())?;
                        count += 1;
                    }
                    out.push_str(&format!("Removed {count} forward(s) on {serial}\n"));
                }
                Some("--remove") => {
                    let local = filtered
                        .get(1)
                        .copied()
                        .ok_or_else(|| format!("usage: {prog} forward --remove <local> [serial_or_alias]"))?;
                    let serial = state.pick_serial(filtered.get(2).copied().or(global_target), aliases)?;
                    state.adb.kill_forward(&serial, local).map_err(|e| e.to_string())?;
                    out.push_str(&format!("Removed forward {local} on {serial}\n"));
                }
                _ => {
                    let local = filtered
                        .first()
                        .copied()
                        .ok_or_else(|| format!("usage: {prog} forward <local> <remote> [serial_or_alias]"))?;
                    let remote = filtered
                        .get(1)
                        .copied()
                        .ok_or_else(|| format!("usage: {prog} forward <local> <remote> [serial_or_alias]"))?;
                    let serial = state.pick_serial(filtered.get(2).copied().or(global_target), aliases)?;
                    if norebind {
                        state.adb.forward_norebind(&serial, local, remote).map_err(|e| e.to_string())?;
                    } else {
                        state.adb.forward(&serial, local, remote).map_err(|e| e.to_string())?;
                    }
                    out.push_str(&format!("Forwarded {local} -> {remote} on {serial}\n"));
                }
            }
        }
        "reverses" => {
            let serial =
                state.pick_serial(args.get(1).map(String::as_str).or(global_target), aliases)?;
            for r in state.adb.list_reverses(&serial).map_err(|e| e.to_string())? {
                out.push_str(&format!("{}\t{}\t{}\n", r.serial, r.remote, r.local));
            }
        }
        "reverse" => {
            let norebind = args.iter().skip(1).any(|a| a == "--no-rebind");
            let filtered: Vec<&str> = args
                .iter()
                .skip(1)
                .map(String::as_str)
                .filter(|a| *a != "--no-rebind")
                .collect();
            match filtered.first().copied() {
                Some("--list") => {
                    let serial = state.pick_serial(filtered.get(1).copied().or(global_target), aliases)?;
                    for r in state.adb.list_reverses(&serial).map_err(|e| e.to_string())? {
                        out.push_str(&format!("{}\t{}\t{}\n", r.serial, r.remote, r.local));
                    }
                }
                Some("--remove-all") => {
                    let serial = state.pick_serial(filtered.get(1).copied().or(global_target), aliases)?;
                    let reverses = state.adb.list_reverses(&serial).map_err(|e| e.to_string())?;
                    let mut count = 0usize;
                    for r in reverses {
                        state.adb.kill_reverse(&serial, &r.remote).map_err(|e| e.to_string())?;
                        count += 1;
                    }
                    out.push_str(&format!("Removed {count} reverse(s) on {serial}\n"));
                }
                Some("--remove") => {
                    let remote = filtered
                        .get(1)
                        .copied()
                        .ok_or_else(|| format!("usage: {prog} reverse --remove <remote> [serial_or_alias]"))?;
                    let serial = state.pick_serial(filtered.get(2).copied().or(global_target), aliases)?;
                    state.adb.kill_reverse(&serial, remote).map_err(|e| e.to_string())?;
                    out.push_str(&format!("Removed reverse {remote} on {serial}\n"));
                }
                _ => {
                    let remote = filtered
                        .first()
                        .copied()
                        .ok_or_else(|| format!("usage: {prog} reverse <remote> <local> [serial_or_alias]"))?;
                    let local = filtered
                        .get(1)
                        .copied()
                        .ok_or_else(|| format!("usage: {prog} reverse <remote> <local> [serial_or_alias]"))?;
                    let serial = state.pick_serial(filtered.get(2).copied().or(global_target), aliases)?;
                    if norebind {
                        state.adb.reverse_norebind(&serial, remote, local).map_err(|e| e.to_string())?;
                    } else {
                        state.adb.reverse(&serial, remote, local).map_err(|e| e.to_string())?;
                    }
                    out.push_str(&format!("Reversed {remote} -> {local} on {serial}\n"));
                }
            }
        }
        _ => unreachable!("routed by dispatcher"),
    }
    Ok(())
}
