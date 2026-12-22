//! Shared argument validation for native and delegated ADB mode switches.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::num::NonZeroU16;
use std::path::Path;
use std::process::Command;

use box_adb::AdbClient;

use crate::record::{is_active, note_adb_target};
use crate::server::{ensure_adb_server, platform_adb_command};
use crate::target::pick_serial_for_mode_switch;

pub(crate) struct RecordedTarget<'a> {
    pub server: &'a str,
    pub serial: &'a str,
}

pub(crate) fn run(
    prog: &str,
    args: &[String],
    target_flags: &[&str],
    aliases: &BTreeMap<String, String>,
    recorded: Option<RecordedTarget<'_>>,
) -> Result<(), String> {
    let recorded_server = recorded.as_ref().map(|target| target.server);
    let recorded_serial = recorded.as_ref().map(|target| target.serial);
    let selectors = if recorded.is_some() {
        &[]
    } else {
        target_flags
    };
    let mode = parse_mode_switch(prog, args, selectors, aliases)?;
    let env_target = if recorded_serial.is_none() && mode.target.is_none() {
        match env::var("ANDROID_SERIAL") {
            Ok(target) if !target.is_empty() => Some(target),
            Ok(_) | Err(env::VarError::NotPresent) => None,
            Err(env::VarError::NotUnicode(_)) => {
                return Err("ANDROID_SERIAL must be valid UTF-8".to_owned());
            }
        }
    } else {
        None
    };
    let target = recorded_serial.or(mode.target).or(env_target.as_deref());

    let inherited_server = if recorded_server.is_none() {
        env::var("ADB_SERVER_SOCKET").ok()
    } else {
        None
    };
    let server = recorded_server.or(inherited_server.as_deref());
    if let Some(server) = server
        && let Some(socket) = unix_server_socket(server, recorded_server.is_some())?
    {
        let selector = if recorded_serial.is_some() {
            target
        } else {
            target.map(|target| target_serial(target, aliases))
        };
        let serial = if is_active() || recorded_serial.is_some() {
            let serial = query_unix_serial(&socket, selector, aliases)?;
            if let Some(expected) = recorded_serial
                && serial != expected
            {
                return Err(format!(
                    "recorded device {expected:?} resolved to {serial:?}; refusing to switch ADB mode"
                ));
            }
            note_adb_target(socket.to_string(), &serial);
            Some(serial)
        } else {
            None
        };
        let mut command = unix_adb_command(&socket, serial.as_deref().or(selector), aliases)?;
        command.arg(&args[0]);
        if let Some(port) = mode.port {
            command.arg(port.to_string());
        }
        let status = command
            .status()
            .map_err(|error| format!("launch Platform Tools adb: {error}"))?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!(
                "Platform Tools adb {} exited with {status}",
                args[0]
            ))
        };
    }

    let client = match recorded_server {
        Some(socket) => AdbClient::connect_socket(socket),
        None => AdbClient::connect_default(),
    }
    .map_err(|e| e.to_string())?;
    ensure_adb_server(
        &client,
        recorded_server.is_some() || box_adb::server_socket_is_explicit(),
    )?;
    let literal_aliases = BTreeMap::new();
    let aliases = if recorded_serial.is_some() {
        &literal_aliases
    } else {
        aliases
    };
    let serial = pick_serial_for_mode_switch(&client, target, aliases)?;
    if is_active() {
        note_adb_target(format!("tcp:{}", client.addr()), &serial);
    }
    let message = match mode.port {
        Some(port) => client.tcpip(&serial, port),
        None => client.usb(&serial),
    }
    .map_err(|e| e.to_string())?;
    if !message.is_empty() {
        println!("{message}");
    }
    Ok(())
}

fn unix_adb_command(
    socket: &str,
    selector: Option<&str>,
    aliases: &BTreeMap<String, String>,
) -> Result<Command, String> {
    let args = selector
        .map(|selector| vec![OsString::from("-s"), OsString::from(selector)])
        .unwrap_or_default();
    let mut command = platform_adb_command(args, aliases)?;
    command
        .env("ADB_SERVER_SOCKET", socket)
        .env_remove("ANDROID_SERIAL");
    Ok(command)
}

fn query_unix_serial(
    socket: &str,
    selector: Option<&str>,
    aliases: &BTreeMap<String, String>,
) -> Result<String, String> {
    let output = unix_adb_command(socket, selector, aliases)?
        .arg("get-serialno")
        .output()
        .map_err(|error| format!("query device serial through Platform Tools adb: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Platform Tools adb get-serialno exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let serial = std::str::from_utf8(&output.stdout)
        .map_err(|_| "Platform Tools adb returned a non-UTF-8 serial".to_owned())?
        .trim_end_matches(['\r', '\n']);
    if serial.is_empty()
        || serial == "unknown"
        || serial.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("Platform Tools adb did not return a device serial".to_owned());
    }
    Ok(serial.to_owned())
}

fn unix_server_socket(socket: &str, replaying: bool) -> Result<Option<Cow<'_, str>>, String> {
    let Some((kind, name)) = socket.split_once(':') else {
        return Ok(None);
    };
    match kind {
        "local" | "localfilesystem" if !name.is_empty() && Path::new(name).is_relative() => {
            if replaying {
                return Err("a recorded Unix ADB socket must use an absolute path".to_owned());
            }
            let path = env::current_dir().map_err(|e| e.to_string())?.join(name);
            let path = path
                .to_str()
                .ok_or("Unix ADB socket path must be valid UTF-8")?;
            Ok(Some(Cow::Owned(format!("{kind}:{path}"))))
        }
        "local" | "localfilesystem" | "localabstract" | "localreserved" if !name.is_empty() => {
            Ok(Some(Cow::Borrowed(socket)))
        }
        _ => Ok(None),
    }
}

fn target_serial<'a>(target: &'a str, aliases: &'a BTreeMap<String, String>) -> &'a str {
    aliases.get(target).map(String::as_str).unwrap_or(target)
}

struct ModeSwitch<'a> {
    port: Option<u16>,
    target: Option<&'a str>,
}

fn parse_mode_switch<'a>(
    prog: &str,
    args: &'a [String],
    target_flags: &[&'a str],
    aliases: &BTreeMap<String, String>,
) -> Result<ModeSwitch<'a>, String> {
    let (port, positional_target) = match args {
        [cmd, operands @ ..] if cmd == "tcpip" => {
            let (port, target) = parse_tcpip_operands(prog, operands)?;
            (Some(port), target)
        }
        [cmd, operands @ ..] if cmd == "usb" => {
            let target = match operands {
                [] => None,
                [target] => Some(target.as_str()),
                _ => return Err(format!("usage: {prog} usb [serial_or_alias]")),
            };
            (None, target)
        }
        _ => return Err(format!("usage: {prog} <tcpip|usb>")),
    };
    let target = positional_target.or_else(|| target_flags.last().copied());
    if let Some(target) = target
        && let Some(conflict) = target_flags
            .iter()
            .find(|selector| target_serial(selector, aliases) != target_serial(target, aliases))
    {
        return Err(format!(
            "conflicting device selectors: {conflict:?} and {target:?}"
        ));
    }
    Ok(ModeSwitch { port, target })
}

fn parse_tcpip_operands<'a>(
    prog: &str,
    operands: &'a [String],
) -> Result<(u16, Option<&'a str>), String> {
    let Some(first) = operands.first() else {
        return Ok((5555, None));
    };
    let digits = first.strip_prefix(['+', '-']).unwrap_or(first);
    // Numeric operands are ports, including numbers outside the valid range.
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        let port = first
            .parse::<NonZeroU16>()
            .map_err(|_| format!("invalid TCP port: {first} (expected 1-65535)"))?;
        if operands.len() <= 2 {
            return Ok((port.get(), operands.get(1).map(String::as_str)));
        }
    } else if operands.len() == 1 && !first.is_empty() {
        return Ok((5555, Some(first)));
    }
    Err(format!("usage: {prog} tcpip [port] [serial_or_alias]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn tcpip_parses_port_then_serial() {
        for (operands, expected) in [
            (&["5555", "1234"][..], (5555, Some("1234"))),
            (&["1234"][..], (1234, None)),
            (&["pixel5"][..], (5555, Some("pixel5"))),
            (&[][..], (5555, None)),
        ] {
            assert_eq!(
                parse_tcpip_operands("box-adb", &args(operands)).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn tcpip_rejects_out_of_range_ports_before_target_resolution() {
        for bad in ["0", "65536", "999999", "-1"] {
            let err = parse_tcpip_operands("box-adb", &args(&[bad])).unwrap_err();
            assert!(err.contains("invalid TCP port"), "{bad}: {err}");
        }
    }
}
