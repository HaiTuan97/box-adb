//! App lifecycle over ADB: install, uninstall, list and launch.

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::client::AdbClient;
use crate::error::AdbError;
use crate::shell::ShellResult;

fn validate_android_package(package: &str) -> Result<(), AdbError> {
    let valid = !package.is_empty()
        && package.len() <= 255
        && package.contains('.')
        && !package.starts_with('.')
        && !package.ends_with('.')
        && !package.contains("..")
        && package
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_');
    if !valid {
        return Err(AdbError::BadStatus(format!(
            "invalid Android package name: {package}"
        )));
    }
    Ok(())
}

/// Options passed to `pm install` when installing an APK via [`AdbClient::install_apk_with_options`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InstallOptions {
    pub replace: bool,
    pub allow_test: bool,
    pub allow_downgrade: bool,
    pub grant_permissions: bool,
    pub forward_lock: bool,
}

impl AdbClient {
    /// Push and install/update an APK (`pm install`), cleaning up the temporary APK.
    pub fn install_apk(
        &self,
        serial: &str,
        local_apk: &Path,
        keep_data: bool,
    ) -> Result<ShellResult, AdbError> {
        self.install_apk_with_options(
            serial,
            local_apk,
            InstallOptions {
                replace: keep_data,
                ..InstallOptions::default()
            },
        )
    }

    /// Push and install an APK with explicit `pm install` flags, cleaning up the temporary APK.
    pub fn install_apk_with_options(
        &self,
        serial: &str,
        local_apk: &Path,
        options: InstallOptions,
    ) -> Result<ShellResult, AdbError> {
        static INSTALL_SEQ: AtomicUsize = AtomicUsize::new(0);
        if !local_apk.is_file() {
            return Err(AdbError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("not a regular file: {}", local_apk.display()),
            )));
        }
        let data = std::fs::read(local_apk)?;
        let seq = INSTALL_SEQ.fetch_add(1, Ordering::Relaxed);
        let remote_apk = format!("/data/local/tmp/_box_install_{}_{seq}.apk", std::process::id());
        self.sync_send(serial, &remote_apk, 0o644, 1_700_000_000, &data)?;
        let install_client = Self {
            addr: self.addr,
            timeout: self.timeout.max(Duration::from_secs(120)),
        };
        let mut cmd = String::from("pm install");
        if options.replace {
            cmd.push_str(" -r");
        }
        if options.allow_test {
            cmd.push_str(" -t");
        }
        if options.allow_downgrade {
            cmd.push_str(" -d");
        }
        if options.grant_permissions {
            cmd.push_str(" -g");
        }
        if options.forward_lock {
            cmd.push_str(" -l");
        }
        cmd.push_str(&format!(" '{remote_apk}'"));
        let res = install_client.shell_v2(serial, &cmd);
        let _ = self.shell_v2(serial, &format!("rm -f '{remote_apk}'"));
        let out = res?;
        if out.exit_code.is_some_and(|c| c != 0)
            || out.stdout_lossy().contains("Failure")
        {
            return Err(AdbError::DeviceFail(format!(
                "install failed on {serial}: {}{}",
                out.stdout_lossy(),
                out.stderr_lossy()
            )));
        }
        Ok(out)
    }

    /// Uninstall an app package on `serial` (requires explicit `confirmed = true`).
    pub fn uninstall_app(
        &self,
        serial: &str,
        package: &str,
        keep_data: bool,
        confirmed: bool,
    ) -> Result<ShellResult, AdbError> {
        if !confirmed {
            return Err(AdbError::DeviceFail(format!(
                "uninstall of '{package}' on {serial} requires explicit confirmation"
            )));
        }
        validate_android_package(package)?;
        let flag = if keep_data { "-k " } else { "" };
        let out = self.shell_v2(serial, &format!("pm uninstall {flag}{package}"))?;
        if out.exit_code.is_some_and(|c| c != 0)
            || out.stdout_lossy().contains("Failure")
        {
            return Err(AdbError::DeviceFail(format!(
                "uninstall failed on {serial}: {}{}",
                out.stdout_lossy(),
                out.stderr_lossy()
            )));
        }
        Ok(out)
    }

    /// List third-party installed packages on the device, sorted alphabetically.
    pub fn list_apps(&self, serial: &str) -> Result<Vec<String>, AdbError> {
        let out = self.shell(serial, "pm list packages -3")?;
        let mut pkgs: Vec<String> = out
            .lines()
            .filter_map(|l| l.trim().strip_prefix("package:").map(str::to_owned))
            .collect();
        pkgs.sort();
        Ok(pkgs)
    }

    /// Launch an app by package name via its LAUNCHER intent.
    pub fn launch_app(&self, serial: &str, package: &str) -> Result<String, AdbError> {
        validate_android_package(package)?;
        self.shell(
            serial,
            &format!("monkey -p {package} -c android.intent.category.LAUNCHER 1"),
        )
    }
}
