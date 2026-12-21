//! `box-adb device` command handlers (apps).

use std::collections::BTreeMap;
use std::path::Path;

use box_adb::InstallOptions;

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
        "launch" => {
            let pkg = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} launch <package> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            state.adb.launch_app(&serial, pkg).map_err(|e| e.to_string())?;
            out.push_str(&format!("Launched {pkg} on {serial}\n"));
        }
        "force-stop" | "stop" => {
            let pkg = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} force-stop <package> [serial_or_alias]"))?;
            if pkg.is_empty()
                || !pkg.contains('.')
                || !pkg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
            {
                return Err(format!("invalid package name: {pkg}"));
            }
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            state
                .adb
                .shell(&serial, &format!("am force-stop '{pkg}'"))
                .map_err(|e| e.to_string())?;
            out.push_str(&format!("Stopped {pkg} on {serial}\n"));
        }
        "install" => {
            let mut pos: Vec<&str> = Vec::new();
            let mut opts = InstallOptions {
                replace: true,
                ..InstallOptions::default()
            };
            for a in args.iter().skip(1) {
                match a.as_str() {
                    "-r" => opts.replace = true,
                    "-t" => opts.allow_test = true,
                    "-d" => opts.allow_downgrade = true,
                    "-g" => opts.grant_permissions = true,
                    "-l" => opts.forward_lock = true,
                    _ => pos.push(a.as_str()),
                }
            }
            let apk_raw = pos
                .first()
                .copied()
                .ok_or_else(|| format!("usage: {prog} install [-r|-t|-d|-g|-l] <apk_path> [serial_or_alias]"))?;
            let apk_path = resolve_path(cwd, apk_raw);
            let serial = state.pick_serial(pos.get(1).copied().or(global_target), aliases)?;
            let res = state
                .adb
                .install_apk_with_options(&serial, &apk_path, opts)
                .map_err(|e| e.to_string())?;
            out.push_str(res.stdout_lossy().trim());
            out.push('\n');
        }
        "uninstall" => {
            let mut confirmed = false;
            let mut keep_data = false;
            let mut pos: Vec<&str> = Vec::new();
            for a in args.iter().skip(1) {
                match a.as_str() {
                    "--yes" => confirmed = true,
                    "-k" => keep_data = true,
                    _ => pos.push(a.as_str()),
                }
            }
            let pkg = pos
                .first()
                .copied()
                .ok_or_else(|| format!("usage: {prog} uninstall [-k] <package> --yes [serial_or_alias]"))?;
            let serial = state.pick_serial(pos.get(1).copied().or(global_target), aliases)?;
            let res = state
                .adb
                .uninstall_app(&serial, pkg, keep_data, confirmed)
                .map_err(|e| e.to_string())?;
            out.push_str(res.stdout_lossy().trim());
            out.push('\n');
        }
        "pair" => {
            let addr = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} pair <ip:port> <code>"))?;
            let code = args
                .get(2)
                .ok_or_else(|| format!("usage: {prog} pair <ip:port> <code>"))?;
            let resp = state.adb.pair(addr, code).map_err(|e| e.to_string())?;
            out.push_str(&resp);
            out.push('\n');
        }
        "connect" => {
            let addr = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} connect <ip:port>"))?;
            let resp = state.adb.connect_wireless(addr).map_err(|e| e.to_string())?;
            out.push_str(&resp);
            out.push('\n');
        }
        "disconnect" => {
            let addr = args.get(1).map(String::as_str).unwrap_or("");
            let resp = state
                .adb
                .disconnect_wireless(addr)
                .map_err(|e| e.to_string())?;
            out.push_str(&resp);
            out.push('\n');
        }
        "kill-forward" => {
            let local = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} kill-forward <local> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            state
                .adb
                .kill_forward(&serial, local)
                .map_err(|e| e.to_string())?;
            out.push_str(&format!("Removed forward {local} on {serial}\n"));
        }
        "kill-reverse" => {
            let remote = args
                .get(1)
                .ok_or_else(|| format!("usage: {prog} kill-reverse <remote> [serial_or_alias]"))?;
            let serial =
                state.pick_serial(args.get(2).map(String::as_str).or(global_target), aliases)?;
            state
                .adb
                .kill_reverse(&serial, remote)
                .map_err(|e| e.to_string())?;
            out.push_str(&format!("Removed reverse {remote} on {serial}\n"));
        }
        "upgrade-agent" => {
            let target = args
                .get(1)
                .map(String::as_str)
                .or(global_target);
            let serial = state.pick_serial(target, aliases)?;
            if let Ok(mut guard) = state.sessions.lock() {
                guard.remove(&serial);
            }
            let agent = box_client::agent::embedded()
                .ok_or("this build has no embedded Android agent")?;
            agent.upgrade_control(&state.adb, &serial)?;
            out.push_str(&format!("Agent {} ready on {serial}\n", agent.id));
        }
        _ => unreachable!("routed by dispatcher"),
    }
    Ok(())
}
