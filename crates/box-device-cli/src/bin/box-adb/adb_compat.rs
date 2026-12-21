//! `adb` drop-in adapter: locate Platform Tools, resolve aliases and exec.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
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

pub(crate) fn same_executable(left: &Path, right: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(left), Ok(right)) = (fs::metadata(left), fs::metadata(right)) {
            return (left.dev(), left.ino()) == (right.dev(), right.ino());
        }
    }
    left == right
}

pub(crate) fn platform_tools() -> Result<PathBuf, String> {
    let this = env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|error| error.to_string())?;
    let configured = env::var_os("BOX_ADB_ADB_PATH");
    let adb_name = if cfg!(windows) { "adb.exe" } else { "adb" };
    let path = env::var_os("PATH").unwrap_or_default();
    let mut candidates = env::split_paths(&path).map(|dir| dir.join(adb_name));
    let mut canonical = |path: PathBuf| {
        let path = fs::canonicalize(path).ok()?;
        let metadata = fs::metadata(&path).ok()?;
        if !metadata.is_file() || same_executable(&path, &this) {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o111 == 0 {
                return None;
            }
        }
        Some(path)
    };
    match configured {
        Some(path) => canonical(path.into()).ok_or_else(|| {
            "BOX_ADB_ADB_PATH must point to an executable Platform Tools adb, distinct from box-adb".to_owned()
        }),
        None => candidates.find_map(&mut canonical).ok_or_else(|| {
            "Platform Tools adb was not found on PATH. Set BOX_ADB_ADB_PATH to its executable.".to_owned()
        }),
    }
}

fn resolve_adb_alias_args(
    args: Vec<OsString>,
    aliases: &std::collections::BTreeMap<String, String>,
) -> Vec<OsString> {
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
    if env::var_os(ADAPTER_ACTIVE).is_some() {
        return Err("recursive Platform Tools adapter invocation".to_owned());
    }
    let aliases = match box_adb::load_aliases_checked(&box_adb::default_alias_path()) {
        Ok(map) => map,
        Err(e) => {
            eprintln!("box-adb: warning: {e}");
            std::collections::BTreeMap::new()
        }
    };
    let args = resolve_adb_alias_args(args, &aliases);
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
