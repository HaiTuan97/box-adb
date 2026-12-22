//! Shared argument validation for native and delegated ADB mode switches.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::num::NonZeroU16;

use box_adb::AdbClient;

use crate::server::platform_adb_command;
use crate::target::pick_serial_for_mode_switch;

pub(crate) fn run(
    prog: &str,
    args: &[String],
    target_flags: &[&str],
    aliases: &BTreeMap<String, String>,
) -> Result<(), String> {
    let mode = parse_mode_switch(prog, args, target_flags, aliases)?;
    if is_unix_server_socket() {
        let mut forwarded = Vec::new();
        if let Some(target) = mode.target {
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

    let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
    let serial = pick_serial_for_mode_switch(&client, mode.target, aliases)?;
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

fn is_unix_server_socket() -> bool {
    env::var("ADB_SERVER_SOCKET").is_ok_and(|socket| {
        socket.split_once(':').is_some_and(|(kind, name)| {
            !name.is_empty()
                && matches!(
                    kind,
                    "local" | "localfilesystem" | "localabstract" | "localreserved"
                )
        })
    })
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
