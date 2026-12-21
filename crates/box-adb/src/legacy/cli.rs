//! Legacy `adb` CLI backend (feature `legacy-cli`).

use std::ffi::OsString;
use std::process::{Command, Output};

use super::AdbBackend;
use crate::device::{DeviceInfo, parse_devices_l};
use crate::error::AdbError;
use crate::shell::ShellResult;

/// Backend that drives the official Platform Tools `adb` executable.
#[derive(Debug, Clone)]
pub struct LegacyCliBackend {
    program: OsString,
}

impl Default for LegacyCliBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl LegacyCliBackend {
    /// Use `$BOX_ADB_ADB_PATH`, or `adb` from `PATH`.
    pub fn new() -> Self {
        Self {
            program: std::env::var_os("BOX_ADB_ADB_PATH")
                .unwrap_or_else(|| OsString::from("adb")),
        }
    }

    /// Use an explicit `adb` executable (tests use a fake one).
    pub fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
        }
    }

    fn output(&self, args: &[&str]) -> Result<Output, AdbError> {
        Command::new(&self.program)
            .args(args)
            .output()
            .map_err(AdbError::Io)
    }

    fn checked(&self, args: &[&str]) -> Result<Output, AdbError> {
        let out = self.output(args)?;
        if out.status.success() {
            return Ok(out);
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if stderr.is_empty() {
            Err(AdbError::DeviceFail(format!(
                "adb {args:?} failed with {}",
                out.status
            )))
        } else {
            Err(AdbError::DeviceFail(stderr))
        }
    }
}

impl AdbBackend for LegacyCliBackend {
    fn devices(&mut self) -> Result<Vec<DeviceInfo>, AdbError> {
        let out = self.checked(&["devices", "-l"])?;
        Ok(parse_devices_l(&String::from_utf8_lossy(&out.stdout)))
    }

    fn shell(&mut self, serial: &str, cmd: &str) -> Result<ShellResult, AdbError> {
        let out = self.output(&["-s", serial, "shell", cmd])?;
        Ok(ShellResult {
            stdout: out.stdout,
            stderr: out.stderr,
            exit_code: out.status.code(),
        })
    }

    fn forward(&mut self, serial: &str, local: u16, remote: &str) -> Result<u16, AdbError> {
        self.checked(&["-s", serial, "forward", &format!("tcp:{local}"), remote])?;
        Ok(local)
    }

    fn reverse(&mut self, serial: &str, remote: &str, local: u16) -> Result<(), AdbError> {
        self.checked(&["-s", serial, "reverse", remote, &format!("tcp:{local}")])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;

    /// Create a fake `adb` that logs its argv and answers known commands.
    fn fake_adb(tag: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("box_adb_legacy_{}_{}", std::process::id(), tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let log = dir.join("argv.log");
        let log_lit = log.display().to_string();
        #[cfg(windows)]
        let (name, body) = (
            "adb.cmd",
            format!(
                "@echo off\r\n\
                 echo %*>> \"{log_lit}\"\r\n\
                 echo %* | findstr /c:\"devices -l\" >nul && (\r\n\
                 \x20 echo SER1 device usb:1 product:redfin model:Pixel_5 device:redfin transport_id:3\r\n\
                 \x20 exit /b 0\r\n\
                 )\r\n\
                 echo %* | findstr /c:\"getprop\" >nul && (\r\n\
                 \x20 echo redfin\r\n\
                 \x20 exit /b 0\r\n\
                 )\r\n\
                 echo %* | findstr /c:\"exit7\" >nul && (\r\n\
                 \x20 echo boom 1>&2\r\n\
                 \x20 exit /b 7\r\n\
                 )\r\n\
                 echo %* | findstr /c:\"fail-demo\" >nul && (\r\n\
                 \x20 echo device offline 1>&2\r\n\
                 \x20 exit /b 1\r\n\
                 )\r\n\
                 exit /b 0\r\n"
            ),
        );
        #[cfg(not(windows))]
        let (name, body) = (
            "adb",
            format!(
                "#!/bin/sh\n\
                 printf '%s\\n' \"$*\" >> \"{log_lit}\"\n\
                 case \"$*\" in\n\
                 \x20 *\"devices -l\"*) printf 'SER1 device usb:1 product:redfin model:Pixel_5 device:redfin transport_id:3\\n' ;;\n\
                 \x20 *\"shell getprop\"*) printf 'redfin\\n' ;;\n\
                 \x20 *\"shell exit7\"*) printf 'boom\\n' >&2; exit 7 ;;\n\
                 \x20 *\"fail-demo\"*) printf 'device offline\\n' >&2; exit 1 ;;\n\
                 esac\n\
                 exit 0\n"
            ),
        );
        let path = dir.join(name);
        fs::write(&path, body).unwrap();
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        (path, log)
    }

    fn log_text(log: &Path) -> String {
        fs::read_to_string(log).unwrap_or_default()
    }

    #[test]
    fn legacy_cli_devices_parses_platform_tools_output() {
        let (fake, log) = fake_adb("devices");
        let mut backend = LegacyCliBackend::with_program(fake);
        let devices = backend.devices().unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].serial, "SER1");
        assert_eq!(devices[0].model.as_deref(), Some("Pixel_5"));
        assert_eq!(devices[0].transport, "usb");
        assert!(log_text(&log).contains("devices -l"));
    }

    #[test]
    fn legacy_cli_shell_returns_stdout_and_exit_code() {
        let (fake, log) = fake_adb("shell");
        let mut backend = LegacyCliBackend::with_program(fake);
        let ok = backend.shell("SER1", "getprop ro.product.device").unwrap();
        assert_eq!(ok.stdout_lossy().trim(), "redfin");
        assert_eq!(ok.exit_code, Some(0));
        let bad = backend.shell("SER1", "exit7").unwrap();
        assert_eq!(bad.exit_code, Some(7));
        assert!(bad.stderr_lossy().contains("boom"));
        let log = log_text(&log);
        assert!(log.contains("-s SER1 shell"));
        assert!(log.contains("getprop ro.product.device"));
        assert!(log.contains("exit7"));
    }

    #[test]
    fn legacy_cli_forward_and_reverse_argv() {
        let (fake, log) = fake_adb("ports");
        let mut backend = LegacyCliBackend::with_program(fake);
        assert_eq!(backend.forward("SER1", 27183, "localabstract:demo").unwrap(), 27183);
        backend.reverse("SER1", "localabstract:demo", 27184).unwrap();
        let log = log_text(&log);
        assert!(log.contains("-s SER1 forward tcp:27183 localabstract:demo"), "log: {log}");
        assert!(log.contains("-s SER1 reverse localabstract:demo tcp:27184"), "log: {log}");
    }

    #[test]
    fn legacy_cli_nonzero_exit_maps_to_device_fail() {
        let (fake, _log) = fake_adb("fail");
        let mut backend = LegacyCliBackend::with_program(fake);
        let err = backend.forward("SER1", 1, "fail-demo").unwrap_err();
        assert!(matches!(err, AdbError::DeviceFail(ref m) if m.contains("device offline")), "got {err:?}");
    }
}
