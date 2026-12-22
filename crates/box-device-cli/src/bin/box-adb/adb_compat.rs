//! `adb` drop-in adapter: locate Platform Tools, resolve aliases and exec.

use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::{self, Command};

const ADAPTER_ACTIVE: &str = "BOX_ADB_ADAPTER_ACTIVE";

pub(crate) fn arguments(args: Vec<OsString>) -> Result<Vec<String>, String> {
    args.into_iter()
        .map(|arg| {
            arg.into_string()
                .map_err(|_| "Box arguments must be UTF-8".to_owned())
        })
        .collect()
}

pub(crate) fn platform_tools() -> Result<PathBuf, String> {
    box_cli::server::platform_adb()
}

fn resolve_adb_alias_args(args: Vec<OsString>, aliases: &BTreeMap<String, String>) -> Vec<OsString> {
    if aliases.is_empty() {
        return args;
    }
    let mut out = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let Some(cur) = args[i].to_str() else {
            out.extend_from_slice(&args[i..]);
            break;
        };
        if matches!(cur, "-s" | "--one-device") && i + 1 < args.len() {
            out.push(args[i].clone());
            if let Some(target) = args[i + 1].to_str()
                && let Some(serial) = aliases.get(target)
            {
                out.push(OsString::from(serial));
            } else {
                out.push(args[i + 1].clone());
            }
            i += 2;
        } else if let Some(target) = cur.strip_prefix("-s").filter(|v| !v.is_empty()) {
            if let Some(serial) = aliases.get(target) {
                out.push(OsString::from(format!("-s{serial}")));
            } else {
                out.push(args[i].clone());
            }
            i += 1;
        } else if matches!(cur, "-a" | "-d" | "-e") {
            out.push(args[i].clone());
            i += 1;
        } else if matches!(cur, "-t" | "-H" | "-P" | "-L") && i + 1 < args.len() {
            out.push(args[i].clone());
            out.push(args[i + 1].clone());
            i += 2;
        } else {
            // Reached the adb subcommand (or an unknown token): pass everything remaining untouched.
            out.extend_from_slice(&args[i..]);
            break;
        }
    }
    out
}

pub(crate) fn adb_compat(args: Vec<OsString>) -> Result<(), String> {
    let aliases = match box_adb::load_aliases_checked(&box_adb::default_alias_path()) {
        Ok(map) => map,
        Err(e) => {
            eprintln!("box-adb: warning: {e}");
            BTreeMap::new()
        }
    };
    run_platform_adb(args, &aliases)
}

pub(crate) fn is_unix_server_socket(socket: &OsStr) -> bool {
    socket
        .to_str()
        .and_then(|socket| socket.split_once(':'))
        .is_some_and(|(kind, name)| {
            !name.is_empty()
                && matches!(
                    kind,
                    "local" | "localfilesystem" | "localabstract" | "localreserved"
                )
        })
}

pub(crate) fn unix_socket_mode_switch(
    socket_flag: Option<OsString>,
    global_target: Option<OsString>,
    args: Vec<OsString>,
) -> Result<(), String> {
    let args = arguments(args)?;
    if args.len() == 2 && matches!(args[1].as_str(), "--help" | "-h") {
        return box_cli::run_with_prog("box-adb", &args);
    }
    let global_target = global_target
        .map(OsString::into_string)
        .transpose()
        .map_err(|_| "Box arguments must be UTF-8".to_owned())?;
    let aliases = box_adb::load_aliases_checked(&box_adb::default_alias_path())
        .map_err(|error| error.to_string())?;
    let mode = box_cli::parse_mode_switch("box-adb", &args, global_target.as_deref(), &aliases)?;

    let mut forwarded = Vec::new();
    if let Some(socket) = socket_flag {
        forwarded.extend([OsString::from("-L"), socket]);
    }
    if let Some(target) = mode.target {
        forwarded.extend([OsString::from("-s"), OsString::from(target)]);
    }
    forwarded.push(OsString::from(&args[0]));
    if let Some(port) = mode.port {
        forwarded.push(OsString::from(port.to_string()));
    }
    run_platform_adb(forwarded, &aliases)
}

fn run_platform_adb(args: Vec<OsString>, aliases: &BTreeMap<String, String>) -> Result<(), String> {
    if env::var_os(ADAPTER_ACTIVE).is_some() {
        return Err("recursive Platform Tools adapter invocation".to_owned());
    }
    let args = resolve_adb_alias_args(args, aliases);
    let executable = platform_tools()?;
    let mut command = Command::new(executable);
    command.args(args).env(ADAPTER_ACTIVE, "1");
    if let Ok(env_serial) = env::var("ANDROID_SERIAL")
        && let Some(resolved) = aliases.get(&env_serial)
    {
        command.env("ANDROID_SERIAL", resolved);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(format!("launch Platform Tools adb: {}", command.exec()))
    }
    #[cfg(not(unix))]
    {
        let status = command
            .status()
            .map_err(|error| format!("launch Platform Tools adb: {error}"))?;
        process::exit(status.code().unwrap_or(1));
    }
}
