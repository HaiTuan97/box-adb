//! Top-level CLI entry points, command dispatch and record replay.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::env;
use std::path::Path;
use std::process;
use std::thread;
use std::time::Duration;

use box_adb::{AdbClient, Transport, default_alias_path, load_aliases_checked};
use box_ui::{UiNode, dump_ui_via_adb};

use crate::alias::save_aliases;
use crate::commands;
use crate::device_args::DeviceArgs;
use crate::help::{subcommand_help, usage};
use crate::record;
use crate::target::pick_serial;
use crate::ui::fast_or_adb_ui_nodes;

pub fn run(args: &[String]) -> Result<(), String> {
    run_with_prog("box-device-cli", args)
}

pub fn run_with_prog(prog: &str, args: &[String]) -> Result<(), String> {
    record::with_recording(args, || {
        run_with_prog_inner(prog, args, ServerContext::Live)
    })
}

enum ServerContext<'a> {
    Live,
    Replay(&'a record::ActionStep),
}

fn recorded_mode_target(
    step: &record::ActionStep,
) -> Result<crate::mode_switch::RecordedTarget<'_>, String> {
    let server = step.adb_server.as_deref().ok_or(
        "mode-switch recording has no ADB server endpoint; record the command again before replaying",
    )?;
    let serial = step.adb_serial.as_deref().ok_or(
        "mode-switch recording has no ADB device serial; record the command again before replaying",
    )?;
    Ok(crate::mode_switch::RecordedTarget { server, serial })
}

fn run_with_prog_inner(
    prog: &str,
    args: &[String],
    server: ServerContext<'_>,
) -> Result<(), String> {
    let transport = box_adb::Transport::from_env()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let parsed = DeviceArgs::parse(prog, args, transport)?;
    let args = &parsed.argv;
    let global_target = parsed.target_flags.last().copied();
    let cmd = parsed.command();
    match cmd {
        "-V" | "--version" | "version" => {
            let bin = prog.split_whitespace().next().unwrap_or(prog);
            println!("{bin} {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "-h" | "--help" | "help" => {
            println!("{}", usage().replace("box-device-cli", prog));
            return Ok(());
        }
        _ => {}
    }
    if args.len() == 2
        && (args[1] == "--help" || (args[1] == "-h" && !matches!(cmd, "shell" | "type")))
        && let Some(help) = subcommand_help(prog, cmd)
    {
        println!("{help}");
        return Ok(());
    }
    let recorded_step = match server {
        ServerContext::Replay(step) => Some(step),
        ServerContext::Live => None,
    };
    let recorded_server = recorded_step.and_then(|step| step.adb_server.as_deref());
    let alias_path = default_alias_path();
    if parsed.is_mode_switch() {
        let (aliases, recorded_target) = if let Some(step) = recorded_step {
            (BTreeMap::new(), Some(recorded_mode_target(step)?))
        } else {
            (
                load_aliases_checked(&alias_path).map_err(|e| e.to_string())?,
                None,
            )
        };
        return crate::mode_switch::run(prog, args, &parsed.target_flags, &aliases, recorded_target);
    }
    let mut aliases = load_aliases_checked(&alias_path).map_err(|e| e.to_string())?;

    if cmd == "alias" {
        let sub = args.get(1).map(String::as_str).unwrap_or("list");
        match sub {
            "set" => {
                let name = args.get(2).ok_or_else(|| format!("usage: {prog} alias set <name> <serial>"))?;
                let serial = args.get(3).ok_or_else(|| format!("usage: {prog} alias set <name> <serial>"))?;
                aliases.insert(name.clone(), serial.clone());
                save_aliases(&alias_path, &aliases)?;
                println!("Saved alias {name} -> {serial}");
            }
            "remove" | "rm" => {
                let name = args.get(2).ok_or_else(|| format!("usage: {prog} alias remove <name>"))?;
                if aliases.remove(name).is_some() {
                    save_aliases(&alias_path, &aliases)?;
                    println!("Removed alias {name}");
                } else {
                    return Err(format!("alias '{name}' not found"));
                }
            }
            "list" => {
                for (k, v) in &aliases {
                    println!("{k}\t{v}");
                }
            }
            _ => return Err(format!("usage: {prog} alias <set|remove|list>")),
        }
        return Ok(());
    }

    if parsed.direct_usb && cmd == "devices" {
        for d in box_adb::usb::list_usb_adb_devices().map_err(|e| e.to_string())? {
            let serial = d.serial.as_deref().unwrap_or("-");
            let alias = aliases
                .iter()
                .find(|(_, v)| v.as_str() == serial)
                .map(|(k, _)| k.as_str())
                .unwrap_or("-");
            println!(
                "{}\t{}\tDirectUsb\tvid={:04x}\tpid={:04x}\tproduct={}",
                alias,
                serial,
                d.vendor_id,
                d.product_id,
                d.product.as_deref().unwrap_or("-")
            );
        }
        return Ok(());
    }

    if cmd == "devices" {
        let devices = match (parsed.transport, recorded_server) {
            (Transport::Native, Some(socket)) => {
                AdbClient::connect_socket(socket).and_then(|client| client.list_devices())
            }
            (transport, None) => transport.devices(),
            (_, Some(_)) => {
                return Err("device listing with a recorded ADB endpoint requires the native transport".to_owned());
            }
        }
        .map_err(|error| error.to_string())?;
        commands::print_devices(devices, &aliases);
        return Ok(());
    }

    let client = match recorded_server {
        Some(socket) => AdbClient::connect_socket(socket),
        None => AdbClient::connect_default(),
    }
    .map_err(|e| e.to_string())?;
    match cmd {
        "pair" | "connect" | "status" | "apps" | "launch" | "ls" | "pull" => {
            commands::run_device(&client, args, global_target, &aliases, prog)?
        }
        "dump-ui" | "find-text" | "force-stop" | "stop" | "push" | "screenshot" | "screencap"
        | "tap" | "swipe" | "key" | "logcat" => {
            commands::run_ui_input(&client, args, global_target, &aliases, prog)?
        }
        "forwards" | "forward" | "kill-forward" | "type" | "long-press" | "screen"
        | "clipboard" => commands::run_ports_text(&client, args, global_target, &aliases, prog)?,
        "shell" | "upgrade-agent" | "disconnect" | "install" | "uninstall" | "reverses"
        | "reverse" | "kill-reverse" => {
            commands::run_system_apps(&client, args, global_target, &aliases, prog)?
        }
        _ => {
            return Err(format!(
                "unknown device command {cmd:?}\n{}",
                usage().replace("box-device-cli", prog)
            ));
        }
    }
    Ok(())
}

/// Re-run action steps recorded by [`record`], optionally re-resolving pointer
/// targets by UI identity instead of raw coordinates.
pub fn replay_actions(
    path: &Path,
    options: &record::ReplayOptions,
) -> Result<record::ReplaySummary, String> {
    let steps = record::load_steps(path)?;
    let mut summary = record::ReplaySummary {
        total: steps.len(),
        ..Default::default()
    };
    let started = std::time::Instant::now();
    let default_client = OnceCell::new();
    let aliases = OnceCell::new();
    let literal_aliases = BTreeMap::new();
    let last = options.to.unwrap_or(steps.len());
    for (offset, step) in steps.iter().enumerate() {
        let number = offset + 1;
        if number < options.from || number > last {
            summary.skipped += 1;
            continue;
        }
        if options.dry_run {
            println!("[{number}] {}{}", step.argv.join(" "), step.guards_label());
            summary.executed += 1;
            continue;
        }
        let validation = DeviceArgs::parse("box-adb device", &step.argv, Transport::default())
            .and_then(|args| {
                if args.is_mode_switch() {
                    recorded_mode_target(step)?;
                }
                Ok(())
            });
        if let Err(error) = validation {
            summary.executed += 1;
            summary.failed += 1;
            eprintln!("[{number}] failed: {error}");
            if !options.keep_going {
                summary.skipped += steps.len() - number;
                break;
            }
            if options.delay_ms > 0 {
                thread::sleep(Duration::from_millis(options.delay_ms));
            }
            continue;
        }
        let has_guard = step.wait.is_some() || step.expect.is_some();
        let semantic = options.semantic && step.adb_serial.is_none() && step.target.is_some();
        let needs_ui = has_guard || semantic;
        let recorded_server = step.adb_server.as_deref();
        let recorded_client = recorded_server
            .filter(|_| needs_ui)
            .map(AdbClient::connect_socket);
        let client = if recorded_server.is_some() {
            recorded_client
                .as_ref()
                .and_then(|client| client.as_ref().ok())
        } else if needs_ui {
            default_client
                .get_or_init(AdbClient::connect_default)
                .as_ref()
                .ok()
        } else {
            None
        };
        let mut argv = step.argv.clone();
        let pick_ui_serial = |client: &AdbClient, argv: &[String]| match step.adb_serial.as_deref()
        {
            Some(serial) => pick_serial(client, Some(serial), &literal_aliases),
            None => pick_serial(
                client,
                record::explicit_target(argv).as_deref(),
                aliases.get_or_init(|| {
                    load_aliases_checked(&default_alias_path()).unwrap_or_default()
                }),
            ),
        };
        let ui_nodes = |client: &AdbClient, serial: &str| {
            if recorded_server.is_some() {
                // A host-side agent port may belong to another server or device.
                dump_ui_via_adb(client, serial).map_err(|e| e.to_string())
            } else {
                fast_or_adb_ui_nodes(client, serial, true)
            }
        };
        if semantic
            && let Some(target) = &step.target
        {
            let resolved = client.and_then(|client| {
                let serial = pick_ui_serial(client, &argv).ok()?;
                let nodes = ui_nodes(client, &serial).ok()?;
                record::find_target(&nodes, target)
            });
            match resolved {
                Some((x, y)) if record::rewrite_pointer(&mut argv, x, y) => {
                    summary.semantic_hits += 1;
                }
                _ => summary.semantic_fallbacks += 1,
            }
        }
        let mut guarded = step.clone();
        guarded.argv = argv;
        if let Some(Ok(client)) = &recorded_client {
            guarded.adb_server = Some(format!("tcp:{}", client.addr()));
        }
        let serial_argv = guarded.argv.clone();
        let mut ui = || -> Result<Vec<UiNode>, String> {
            let client = client
                .ok_or_else(|| "no device connection available for wait/expect".to_owned())?;
            let serial = pick_ui_serial(client, &serial_argv)?;
            ui_nodes(client, &serial)
        };
        let mut exec = |argv: &[String]| {
            record::without_recording(|| {
                run_with_prog_inner("box-adb device", argv, ServerContext::Replay(&guarded))
            })
        };
        let mut sleep = |ms: u64| thread::sleep(Duration::from_millis(ms));
        let result = if has_guard && client.is_none() {
            let reason = match recorded_client {
                Some(Err(error)) => error.to_string(),
                _ => "no ADB UI connection available".to_owned(),
            };
            Err(record::StepFailure {
                message: format!("cannot evaluate wait/expect before execution: {reason}"),
                outcome: record::StepOutcome::default(),
            })
        } else {
            record::run_step_guarded(&guarded, &mut ui, &mut exec, &mut sleep)
        };
        summary.executed += 1;
        match result {
            Ok(outcome) => {
                summary.ok += 1;
                summary.polls += outcome.polls;
                summary.wait_ms += outcome.wait_ms;
                if outcome.waited {
                    summary.waits_ok += 1;
                }
                if outcome.expected {
                    summary.expects_ok += 1;
                }
            }
            Err(failure) => {
                summary.failed += 1;
                summary.polls += failure.outcome.polls;
                summary.wait_ms += failure.outcome.wait_ms;
                if failure.message.starts_with("wait timed out") {
                    summary.wait_timeouts += 1;
                }
                if failure.message.starts_with("expect failed") {
                    summary.expect_failures += 1;
                }
                eprintln!("[{number}] failed: {}", failure.message);
                if !options.keep_going {
                    summary.skipped += steps.len() - number;
                    break;
                }
            }
        }
        if options.delay_ms > 0 {
            thread::sleep(Duration::from_millis(options.delay_ms));
        }
    }
    summary.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(summary)
}

pub fn run_legacy() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("Error: {e}");
        process::exit(1);
    }
}
