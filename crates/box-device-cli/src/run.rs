//! Top-level CLI entry points, command dispatch and record replay.

use std::collections::BTreeMap;
use std::env;
use std::path::Path;
use std::process;
use std::thread;
use std::time::Duration;

use box_adb::{AdbClient, default_alias_path, load_aliases_checked};
use box_ui::UiNode;

use crate::alias::save_aliases;
use crate::commands;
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

fn run_with_prog_inner(
    prog: &str,
    args: &[String],
    server: ServerContext<'_>,
) -> Result<(), String> {
    let mut target_flags = Vec::new();
    let mut direct_usb = false;
    let mut transport = box_adb::Transport::from_env()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let mut rest_owned: Vec<String> = Vec::with_capacity(args.len());
    let mut idx = 0;
    while idx < args.len() {
        let a = &args[idx];
        let is_pass_subcmd = rest_owned
            .first()
            .is_some_and(|c| matches!(c.as_str(), "shell" | "type"));
        if !is_pass_subcmd && a == "--direct-usb" {
            direct_usb = true;
            idx += 1;
            continue;
        }
        if !is_pass_subcmd && a == "--transport" {
            let val = args
                .get(idx + 1)
                .ok_or_else(|| format!("usage: {prog} --transport <native|legacy-cli|legacy-shim>"))?;
            transport = box_adb::Transport::parse(val).map_err(|e| e.to_string())?;
            idx += 2;
            continue;
        }
        if !is_pass_subcmd && let Some(val) = a.strip_prefix("--transport=") {
            transport = box_adb::Transport::parse(val).map_err(|e| e.to_string())?;
            idx += 1;
            continue;
        }
        if !is_pass_subcmd && (a == "-s" || a == "--serial") {
            let val = args
                .get(idx + 1)
                .ok_or_else(|| format!("usage: {prog} -s <serial_or_alias> <command> ..."))?;
            target_flags.push(val.as_str());
            idx += 2;
            continue;
        }
        if !is_pass_subcmd
            && let Some(val) = a.strip_prefix("--serial=").or_else(|| {
                if rest_owned.is_empty()
                    || rest_owned
                        .first()
                        .is_some_and(|cmd| matches!(cmd.as_str(), "tcpip" | "usb"))
                {
                    a.strip_prefix("-s").filter(|v| !v.is_empty())
                } else {
                    None
                }
            })
        {
            target_flags.push(val);
            idx += 1;
            continue;
        }
        rest_owned.push(a.clone());
        idx += 1;
    }
    let args = &rest_owned;
    let global_target = target_flags.last().copied();

    let cmd = args.first().map(String::as_str).unwrap_or("help");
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
    let alias_path = default_alias_path();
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

    if direct_usb && cmd == "devices" {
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

    let recorded_step = match server {
        ServerContext::Replay(step) => Some(step),
        ServerContext::Live => None,
    };
    let recorded_server = recorded_step.and_then(|step| step.adb_server.as_deref());
    if matches!(cmd, "tcpip" | "usb") {
        let recorded_target = match recorded_step {
            None => None,
            Some(step) => {
                let server = recorded_server.ok_or(
                    "mode-switch recording has no ADB server endpoint; record the command again before replaying",
                )?;
                let serial = step.adb_serial.as_deref().ok_or(
                    "mode-switch recording has no ADB device serial; record the command again before replaying",
                )?;
                Some(crate::mode_switch::RecordedTarget { server, serial })
            }
        };
        return crate::mode_switch::run(prog, args, &target_flags, &aliases, recorded_target);
    }

    let client = match recorded_server {
        Some(socket) => AdbClient::connect_socket(socket),
        None => AdbClient::connect_default(),
    }
    .map_err(|e| e.to_string())?;
    match cmd {
        "devices" | "pair" | "connect" | "status" | "apps" | "launch" | "ls" | "pull" => {
            commands::run_device(&client, args, global_target, &aliases, prog, transport)?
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
    let needs_ui = |step: &record::ActionStep| {
        !options.dry_run
            && (step.wait.is_some()
                || step.expect.is_some()
                || (options.semantic && step.target.is_some()))
    };
    let default_client = if steps
        .iter()
        .any(|step| step.adb_server.is_none() && needs_ui(step))
    {
        AdbClient::connect_default().ok()
    } else {
        None
    };
    let aliases = load_aliases_checked(&default_alias_path()).unwrap_or_default();
    let literal_aliases = BTreeMap::new();
    let last = options.to.unwrap_or(steps.len());
    for (offset, step) in steps.iter().enumerate() {
        let number = offset + 1;
        if number < options.from || number > last {
            summary.skipped += 1;
            continue;
        }
        let recorded_server = step.adb_server.as_deref();
        let recorded_client = recorded_server
            .filter(|_| needs_ui(step))
            .map(AdbClient::connect_socket);
        let client = if recorded_server.is_some() {
            recorded_client
                .as_ref()
                .and_then(|client| client.as_ref().ok())
        } else {
            default_client.as_ref()
        };
        let mut argv = step.argv.clone();
        let pick_ui_serial = |client: &AdbClient, argv: &[String]| match step.adb_serial.as_deref()
        {
            Some(serial) => pick_serial(client, Some(serial), &literal_aliases),
            None => pick_serial(client, record::explicit_target(argv).as_deref(), &aliases),
        };
        if options.semantic
            && !options.dry_run
            && let Some(target) = &step.target
        {
            let resolved = client.and_then(|client| {
                let serial = pick_ui_serial(client, &argv).ok()?;
                let nodes = fast_or_adb_ui_nodes(client, &serial, true).ok()?;
                record::find_target(&nodes, target)
            });
            match resolved {
                Some((x, y)) if record::rewrite_pointer(&mut argv, x, y) => {
                    summary.semantic_hits += 1;
                }
                _ => summary.semantic_fallbacks += 1,
            }
        }
        if options.dry_run {
            println!("[{number}] {}{}", argv.join(" "), step.guards_label());
            summary.executed += 1;
            continue;
        }
        let mut guarded = step.clone();
        guarded.argv = argv;
        let serial_argv = guarded.argv.clone();
        let mut ui = || -> Result<Vec<UiNode>, String> {
            let client = client
                .ok_or_else(|| "no device connection available for wait/expect".to_owned())?;
            let serial = pick_ui_serial(client, &serial_argv)?;
            fast_or_adb_ui_nodes(client, &serial, true)
        };
        let mut exec = |argv: &[String]| {
            record::without_recording(|| {
                run_with_prog_inner("box-adb device", argv, ServerContext::Replay(step))
            })
        };
        let mut sleep = |ms: u64| thread::sleep(Duration::from_millis(ms));
        let result = if (step.wait.is_some() || step.expect.is_some()) && client.is_none() {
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
