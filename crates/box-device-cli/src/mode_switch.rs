//! Shared argument validation for native and delegated ADB mode switches.

use std::collections::BTreeMap;
use std::num::NonZeroU16;

pub struct ModeSwitch<'a> {
    /// The requested TCP port, or `None` for USB mode.
    pub port: Option<u16>,
    pub target: Option<&'a str>,
}

pub fn parse_mode_switch<'a>(
    prog: &str,
    args: &'a [String],
    global_target: Option<&'a str>,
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
    if let (Some(global), Some(positional)) = (global_target, positional_target) {
        let global_serial = aliases.get(global).map(String::as_str).unwrap_or(global);
        let positional_serial = aliases
            .get(positional)
            .map(String::as_str)
            .unwrap_or(positional);
        if global_serial != positional_serial {
            return Err(format!(
                "conflicting device selectors: -s {global:?} and positional target {positional:?}"
            ));
        }
    }
    Ok(ModeSwitch {
        port,
        target: positional_target.or(global_target),
    })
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
