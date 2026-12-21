//! Parse-and-dispatch for daemon client requests.

use std::path::Path;

use crate::daemon::device_ops::run_device_in_daemon;
use crate::daemon::output::CmdOutput;
use crate::daemon::state::DaemonState;

pub(crate) fn dispatch_daemon_args(state: &DaemonState, cwd: &Path, raw_args: &[String]) -> CmdOutput {
    if raw_args.is_empty() {
        return CmdOutput::err("empty daemon request".to_owned());
    }
    if raw_args.len() == 1 && raw_args[0] == "--box-version" {
        return CmdOutput::ok(format!("box-adb {}\n", env!("CARGO_PKG_VERSION")));
    }

    // Normalize leading `-s <target> device ...` / `--serial=<target> device ...` / `device ...`
    let mut pre_target: Option<String> = None;
    let mut idx = 0usize;
    while idx < raw_args.len() {
        let cur = raw_args[idx].as_str();
        if cur == "device" {
            idx += 1;
            break;
        }
        if matches!(cur, "-s" | "--serial") && idx + 1 < raw_args.len() {
            pre_target = Some(raw_args[idx + 1].clone());
            idx += 2;
        } else if let Some(val) = cur
            .strip_prefix("--serial=")
            .or_else(|| cur.strip_prefix("-s").filter(|v| !v.is_empty()))
        {
            pre_target = Some(val.to_owned());
            idx += 1;
        } else {
            return CmdOutput::err(format!("unsupported daemon command: {}", raw_args.join(" ")));
        }
    }

    let mut dev_args: Vec<String> = Vec::new();
    if let Some(t) = pre_target {
        dev_args.push("-s".to_owned());
        dev_args.push(t);
    }
    dev_args.extend_from_slice(&raw_args[idx..]);

    let result = crate::record::with_recording(&dev_args, || {
        run_device_in_daemon(state, cwd, &dev_args)
    });
    match result {
        Ok(out) => CmdOutput::ok(out),
        Err(err) => CmdOutput::err(format!("box-adb: {err}\n")),
    }
}
