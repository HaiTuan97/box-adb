//! Parse the global device options shared by live, daemon and replay dispatch.

use box_adb::Transport;

pub(crate) struct DeviceArgs<'a> {
    pub(crate) argv: Vec<String>,
    pub(crate) target_flags: Vec<&'a str>,
    pub(crate) direct_usb: bool,
    pub(crate) transport: Transport,
}

impl<'a> DeviceArgs<'a> {
    pub(crate) fn parse(
        prog: &str,
        args: &'a [String],
        mut transport: Transport,
    ) -> Result<Self, String> {
        let mut target_flags = Vec::new();
        let mut direct_usb = false;
        let mut explicit_transport = false;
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
                let val = args.get(idx + 1).ok_or_else(|| {
                    format!("usage: {prog} --transport <native|legacy-cli|legacy-shim>")
                })?;
                transport = Transport::parse(val).map_err(|e| e.to_string())?;
                explicit_transport = true;
                idx += 2;
                continue;
            }
            if !is_pass_subcmd && let Some(val) = a.strip_prefix("--transport=") {
                transport = Transport::parse(val).map_err(|e| e.to_string())?;
                explicit_transport = true;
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
        let parsed = Self {
            argv: rest_owned,
            target_flags,
            direct_usb,
            transport,
        };
        let command = parsed.command();
        if command != "devices" {
            if direct_usb {
                return Err(format!(
                    "--direct-usb is only supported by `{prog} devices` (got `{command}`)"
                ));
            }
            if explicit_transport && transport != Transport::Native {
                return Err(format!(
                    "legacy transports are only supported by `{prog} devices` (got `{command}`)"
                ));
            }
        }
        Ok(parsed)
    }

    pub(crate) fn command(&self) -> &str {
        self.argv.first().map(String::as_str).unwrap_or("help")
    }

    pub(crate) fn is_mode_switch(&self) -> bool {
        matches!(self.command(), "tcpip" | "usb")
    }
}
