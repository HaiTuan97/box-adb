//! Shared argument validation for native and delegated ADB mode switches.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::num::NonZeroU16;
use std::path::Path;

use box_adb::AdbClient;

use crate::record::note_adb_server;
use crate::server::{ensure_adb_server, platform_adb_command};
use crate::target::pick_serial_for_mode_switch;

pub(crate) fn run(
    prog: &str,
    args: &[String],
    target_flags: &[&str],
    aliases: &BTreeMap<String, String>,
    recorded_server: Option<&str>,
) -> Result<(), String> {
    let mode = parse_mode_switch(prog, args, target_flags, aliases)?;
    let env_target = if mode.target.is_none() {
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
    let target = mode.target.or(env_target.as_deref());

    let inherited_server = if recorded_server.is_none() {
        env::var("ADB_SERVER_SOCKET").ok()
    } else {
        None
    };
    let server = recorded_server.or(inherited_server.as_deref());
    if let Some(server) = server
        && let Some(socket) = unix_server_socket(server, recorded_server.is_some())?
    {
        note_adb_server(socket.to_string());
        let mut forwarded = Vec::new();
        if let Some(target) = target {
            forwarded.extend([
                OsString::from("-s"),
                OsString::from(target_serial(target, aliases)),
            ]);
        }
        forwarded.push(OsString::from(&args[0]));
        if let Some(port) = mode.port {
            forwarded.push(OsString::from(port.to_string()));
        }
        let status = platform_adb_command(forwarded, aliases)?
            .env("ADB_SERVER_SOCKET", socket.as_ref())
            .env_remove("ANDROID_SERIAL")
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
    note_adb_server(format!("tcp:{}", client.addr()));
    ensure_adb_server(
        &client,
        recorded_server.is_some() || box_adb::server_socket_is_explicit(),
    )?;
    let serial = pick_serial_for_mode_switch(&client, target, aliases)?;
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
