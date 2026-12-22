//! `adb` drop-in adapter: locate Platform Tools, resolve aliases and exec.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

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
    let mut command =
        box_cli::server::platform_adb_command(resolve_adb_alias_args(args, &aliases), &aliases)?;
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
        std::process::exit(status.code().unwrap_or(1));
    }
}
