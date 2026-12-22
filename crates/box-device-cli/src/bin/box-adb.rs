//! `box-adb` executable: adb-compatible entry point, box subcommands and MCP/mirror launchers.

#[path = "box-adb/adb_compat.rs"]
mod adb_compat;
#[path = "box-adb/help.rs"]
mod help;
#[path = "box-adb/mirror.rs"]
mod mirror;
#[path = "box-adb/record_replay.rs"]
mod record_replay;

use std::env;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;
use std::process;

use adb_compat::{adb_compat as exec_adb, arguments, platform_tools};
use help::box_help;
use mirror::mirror;
use record_replay::{record_command, replay_command};

fn run() -> Result<(), String> {
    let mut argv = env::args_os();
    let name = argv.next().unwrap_or_default();
    let name = Path::new(&name)
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("box-adb");
    let mut args: Vec<_> = argv.collect();
    match name {
        "box-device-cli" => return box_cli::run(&arguments(args)?),
        "box-device-mcp" => {
            if args
                .first()
                .and_then(|a| a.to_str())
                .is_some_and(|a| matches!(a, "--help" | "-h" | "help"))
            {
                println!("Usage: box-device-mcp\nRun the box-device MCP server over stdio (30 tools).");
                return Ok(());
            }
            box_mcp::run_stdio();
            return Ok(());
        }
        "box-mirror" | "scrcpy" => return mirror(name, args),
        _ => {}
    }

    // Allow leading adb global flags (`-s`, `--serial`, `--serial=`, `-s<val>`, `-H`, `-P`, `-L`)
    // before `device`, `mirror`, or a natively handled adb command (`tcpip`, `usb`).
    {
        let mut idx = 0usize;
        let mut pre_target: Option<OsString> = None;
        let mut server_host: Option<OsString> = None;
        let mut server_port_raw: Option<String> = None;
        let mut server_socket: Option<OsString> = None;
        let mut route: Option<String> = None;
        while idx < args.len() {
            let Some(cur) = args[idx].to_str() else {
                break;
            };
            if matches!(cur, "tcpip" | "usb") {
                // Keep the command token: the device CLI dispatches it.
                route = Some(cur.to_owned());
                break;
            }
            if matches!(cur, "device" | "mirror") && idx > 0 {
                route = Some(cur.to_owned());
                idx += 1;
                break;
            }
            if matches!(cur, "-s" | "--serial") && idx + 1 < args.len() {
                pre_target = Some(args[idx + 1].clone());
                idx += 2;
            } else if let Some(val) = cur
                .strip_prefix("--serial=")
                .or_else(|| cur.strip_prefix("-s").filter(|v| !v.is_empty()))
            {
                pre_target = Some(OsString::from(val));
                idx += 1;
            } else if cur == "-H" && idx + 1 < args.len() {
                server_host = Some(args[idx + 1].clone());
                idx += 2;
            } else if cur == "-P" && idx + 1 < args.len() {
                server_port_raw = Some(args[idx + 1].to_string_lossy().into_owned());
                idx += 2;
            } else if cur == "-L" && idx + 1 < args.len() {
                server_socket = Some(args[idx + 1].clone());
                idx += 2;
            } else {
                break;
            }
        }
        if let Some(sub) = route {
            if matches!(sub.as_str(), "tcpip" | "usb") {
                let inherited_socket =
                    if server_socket.is_none() && server_host.is_none() && server_port_raw.is_none() {
                        env::var_os("ADB_SERVER_SOCKET")
                    } else {
                        None
                    };
                if server_socket
                    .as_deref()
                    .or(inherited_socket.as_deref())
                    .is_some_and(adb_compat::is_unix_server_socket)
                {
                    return adb_compat::unix_socket_mode_switch(
                        server_socket,
                        pre_target,
                        args.split_off(idx),
                    );
                }
            }
            if let Some(sock) = server_socket {
                // SAFETY: single-threaded CLI entrypoint before spawning threads.
                unsafe { env::set_var("ADB_SERVER_SOCKET", sock) };
            } else if server_host.is_some() || server_port_raw.is_some() {
                let host = match server_host.as_deref() {
                    Some(host) => host
                        .to_str()
                        .ok_or_else(|| "invalid ADB server host: expected UTF-8".to_owned())?,
                    None => "127.0.0.1",
                };
                let port: u16 = match server_port_raw.as_deref() {
                    Some(raw) => raw
                        .trim()
                        .parse()
                        .map_err(|_| format!("invalid ADB server port: {raw}"))?,
                    None => 5037,
                };
                // -H/-P describe a server endpoint, not a pinned socket: keep it possible
                // to start a stopped local server at exactly that endpoint. Set both
                // components so inherited variables cannot change the omitted one.
                // SAFETY: single-threaded CLI entrypoint before spawning threads.
                unsafe {
                    env::remove_var("ADB_SERVER_SOCKET");
                    env::set_var("ANDROID_ADB_SERVER_ADDRESS", host);
                    env::set_var("ANDROID_ADB_SERVER_PORT", port.to_string());
                }
            }
            let rest = args.split_off(idx);
            let mut reordered = Vec::with_capacity(rest.len() + 2);
            if let Some(target) = pre_target {
                reordered.push(OsString::from("-s"));
                reordered.push(target);
            }
            reordered.extend(rest);
            match sub.as_str() {
                "device" => {
                    let dev_args = arguments(reordered)?;
                    return box_cli::run_with_prog("box-adb device", &dev_args);
                }
                "mirror" => return mirror("box-adb mirror", reordered),
                _ => return box_cli::run_with_prog("box-adb", &arguments(reordered)?),
            }
        }
    }

    match args.first().and_then(|arg| arg.to_str()) {
        Some("--box-help") if args.len() == 1 => {
            box_help();
            Ok(())
        }
        Some("--box-version") if args.len() == 1 => {
            println!("box-adb {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help" | "-h" | "help") if args.len() == 1 => {
            box_help();
            let _ = std::io::stdout().flush();
            if platform_tools().is_ok() {
                return exec_adb(args);
            }
            Ok(())
        }
        Some("device") => {
            let args = arguments(args.split_off(1))?;
            match args.first().map(String::as_str) {
                Some("--version" | "-V" | "version") => {
                    println!("box-adb {}", env!("CARGO_PKG_VERSION"));
                    Ok(())
                }
                None | Some("--help" | "-h" | "help") => {
                    println!(
                        "{}",
                        box_cli::usage().replace("box-device-cli", "box-adb device")
                    );
                    Ok(())
                }
                _ => box_cli::run_with_prog("box-adb device", &args),
            }
        }
        Some("daemon") => {
            let sub = args.get(1).and_then(|a| a.to_str());
            match sub {
                None => box_cli::daemon::run_daemon(),
                Some("start") => {
                    let exe = env::current_exe().map_err(|e| e.to_string())?;
                    println!("{}", box_cli::daemon::daemon_start_detached(&exe)?);
                    Ok(())
                }
                Some("stop") => {
                    println!("{}", box_cli::daemon::daemon_stop()?);
                    Ok(())
                }
                Some("status") => {
                    println!("{}", box_cli::daemon::daemon_status()?);
                    Ok(())
                }
                Some("--help" | "-h" | "help") => {
                    println!(
                        "Usage: box-adb daemon [start|stop|status]\nRun or manage the resident zero-fork box-adb host daemon."
                    );
                    Ok(())
                }
                Some(other) => Err(format!("usage: box-adb daemon [start|stop|status] (unknown: {other})")),
            }
        }
        Some("record") => {
            let rest = arguments(args.split_off(1))?;
            record_command(&rest)
        }
        Some("replay") => {
            let rest = arguments(args.split_off(1))?;
            replay_command(&rest)
        }
        Some("init") => {
            let shell = args.get(1).and_then(|a| a.to_str());
            match shell {
                None | Some("--help" | "-h" | "help") => {
                    println!(
                        "Usage: box-adb init <zsh|bash|powershell>\nPrint zero-fork shell integration script."
                    );
                    Ok(())
                }
                Some(sh) => {
                    print!("{}", box_cli::daemon::init_script(sh)?);
                    Ok(())
                }
            }
        }
        Some("mcp") => {
            if args
                .get(1)
                .and_then(|a| a.to_str())
                .is_some_and(|a| matches!(a, "--help" | "-h" | "help"))
            {
                println!("Usage: box-adb mcp\nRun the box-device MCP server over stdio (30 tools).");
                return Ok(());
            }
            if args.len() != 1 {
                return Err("usage: box-adb mcp".to_owned());
            }
            box_mcp::run_stdio();
            Ok(())
        }
        Some("mirror") => mirror("box-adb mirror", args.split_off(1)),
        Some("agent-info") => {
            if args
                .get(1)
                .and_then(|a| a.to_str())
                .is_some_and(|a| matches!(a, "--help" | "-h" | "help"))
            {
                println!("Usage: box-adb agent-info\nPrint the embedded Android agent build ID.");
                return Ok(());
            }
            if args.len() != 1 {
                return Err("usage: box-adb agent-info".to_owned());
            }
            let agent = box_client::agent::embedded()
                .ok_or("this build has no embedded Android agent")?;
            println!("agent-id={}", agent.id);
            Ok(())
        }
        _ => exec_adb(args),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("box-adb: {error}");
        process::exit(1);
    }
}
