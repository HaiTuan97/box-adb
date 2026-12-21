//! `box-adb mirror` launcher for the box-mirror executable.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{self, Command};

use crate::adb_compat::same_executable;

const MIRROR_ENV: &str = "BOX_ADB_MIRROR_PATH";

fn mirror_executable() -> Result<PathBuf, String> {
    let current = env::current_exe().ok();
    if let Some(override_path) = env::var_os(MIRROR_ENV).filter(|v| !v.is_empty()) {
        let p = PathBuf::from(override_path);
        if p.is_file() {
            return Ok(p);
        }
        return Err(format!("BOX_ADB_MIRROR_PATH does not exist: {}", p.display()));
    }
    let bin_name = format!("box-mirror{}", env::consts::EXE_SUFFIX);
    if let Some(ref exe) = current
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(&bin_name);
        if sibling.is_file() && !same_executable(&sibling, exe) {
            return Ok(sibling);
        }
    }
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let candidate = dir.join(&bin_name);
            if candidate.is_file()
                && !current
                    .as_deref()
                    .is_some_and(|cur| same_executable(&candidate, cur))
            {
                return Ok(candidate);
            }
        }
    }
    Err("box-mirror executable was not found next to box-adb or on PATH. Set BOX_ADB_MIRROR_PATH or build `box-mirror`.".to_owned())
}

pub(crate) fn mirror(prog: &str, args: Vec<OsString>) -> Result<(), String> {
    let str_args: Vec<&str> = args.iter().filter_map(|a| a.to_str()).collect();
    if str_args.iter().any(|a| *a == "--help" || *a == "-h")
        || str_args.first().copied() == Some("help")
    {
        println!(
            "Usage: {prog} [-s|--serial SERIAL_OR_ALIAS] [-d|--select-usb] [-e|--select-tcpip] [-S|--turn-screen-off|--screen-off] [-w|--stay-awake] [-t|--show-touches] [--always-on-top] [--window-title TITLE] [--no-audio|--no-audio-playback] [-m|--max-size SIZE] [--max-fps FPS] [-r|--record PATH] [--keymap PATH] [SERIAL_OR_ALIAS]"
        );
        return Ok(());
    }
    if str_args.iter().any(|a| matches!(*a, "--version" | "-v" | "-V"))
        || str_args.first().copied() == Some("version")
    {
        println!("{prog} {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let executable = mirror_executable()?;
    let mut command = Command::new(executable);
    command.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(format!("launch box-mirror: {}", command.exec()))
    }
    #[cfg(not(unix))]
    {
        let status = command
            .status()
            .map_err(|error| format!("launch box-mirror: {error}"))?;
        process::exit(status.code().unwrap_or(1));
    }
}
