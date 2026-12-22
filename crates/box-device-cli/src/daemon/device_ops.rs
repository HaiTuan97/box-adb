//! `box-adb device` command implementations served by the daemon.

use std::env;
use std::path::Path;

use box_adb::{default_alias_path, load_aliases_checked};

use crate::daemon::state::DaemonState;
use crate::device_args::DeviceArgs;
mod apps;
mod capture;
mod host;
mod ports;
mod screen;

pub(crate) fn run_device_in_daemon(
    state: &DaemonState,
    cwd: &Path,
    args: &[String],
) -> Result<String, String> {
    let prog = "box-adb device";
    let transport = box_adb::Transport::from_env()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let parsed = DeviceArgs::parse(prog, args, transport)?;
    let args = &parsed.argv;
    let global_target = parsed.target_flags.last().copied();
    let cmd = parsed.command();
    match cmd {
        "-V" | "--version" | "version" => {
            return Ok(format!("box-adb {}\n", env!("CARGO_PKG_VERSION")));
        }
        "-h" | "--help" | "help" => {
            return Ok(format!(
                "{}\n",
                crate::usage().replace("box-device-cli", prog)
            ));
        }
        _ => {}
    }
    if args.len() == 2
        && (args[1] == "--help" || (args[1] == "-h" && !matches!(cmd, "shell" | "type")))
        && let Some(help) = crate::subcommand_help_pub(prog, cmd)
    {
        return Ok(format!("{help}\n"));
    }

    let alias_path = default_alias_path();
    let mut aliases = load_aliases_checked(&alias_path).map_err(|e| e.to_string())?;
    let mut out = String::new();

    if cmd == "alias" {
        let sub = args.get(1).map(String::as_str).unwrap_or("list");
        match sub {
            "set" => {
                let name = args
                    .get(2)
                    .ok_or_else(|| format!("usage: {prog} alias set <name> <serial>"))?;
                let serial = args
                    .get(3)
                    .ok_or_else(|| format!("usage: {prog} alias set <name> <serial>"))?;
                aliases.insert(name.clone(), serial.clone());
                crate::save_aliases(&alias_path, &aliases)?;
                out.push_str(&format!("Saved alias {name} -> {serial}\n"));
            }
            "remove" | "rm" => {
                let name = args
                    .get(2)
                    .ok_or_else(|| format!("usage: {prog} alias remove <name>"))?;
                if aliases.remove(name).is_some() {
                    crate::save_aliases(&alias_path, &aliases)?;
                    out.push_str(&format!("Removed alias {name}\n"));
                } else {
                    return Err(format!("alias '{name}' not found"));
                }
            }
            "list" => {
                for (k, v) in &aliases {
                    out.push_str(&format!("{k}\t{v}\n"));
                }
            }
            _ => return Err(format!("usage: {prog} alias <set|remove|list>")),
        }
        return Ok(out);
    }

    if parsed.direct_usb && cmd == "devices" {
        for d in box_adb::usb::list_usb_adb_devices().map_err(|e| e.to_string())? {
            let serial = d.serial.as_deref().unwrap_or("-");
            let alias = aliases
                .iter()
                .find(|(_, v)| v.as_str() == serial)
                .map(|(k, _)| k.as_str())
                .unwrap_or("-");
            out.push_str(&format!(
                "{}\t{}\tDirectUsb\tvid={:04x}\tpid={:04x}\tproduct={}\n",
                alias,
                serial,
                d.vendor_id,
                d.product_id,
                d.product.as_deref().unwrap_or("-")
            ));
        }
        return Ok(out);
    }

    match cmd {
        "devices" | "tap" | "key" | "swipe" | "long-press" | "dump-ui" | "find-text" | "tap-text" => {
            screen::run(state, cwd, args, global_target, &aliases, &mut out, parsed.transport)?
        }
        "screenshot" | "screencap" | "screen" | "clipboard" | "type" => {
            capture::run(state, cwd, args, global_target, &aliases, &mut out)?
        }
        "status" | "apps" | "shell" | "logcat" | "ls" | "pull" | "push" => {
            host::run(state, cwd, args, global_target, &aliases, &mut out)?
        }
        "forwards" | "forward" | "reverses" | "reverse" => {
            ports::run(state, cwd, args, global_target, &aliases, &mut out)?
        }
        "launch" | "force-stop" | "stop" | "install" | "uninstall" | "pair" | "connect"
        | "disconnect" | "kill-forward" | "kill-reverse" | "upgrade-agent" => {
            apps::run(state, cwd, args, global_target, &aliases, &mut out)?
        }
        _ => {
            return Err(format!(
                "unknown device command {cmd:?}\n{}",
                crate::usage().replace("box-device-cli", prog)
            ));
        }
    }
    Ok(out)
}
