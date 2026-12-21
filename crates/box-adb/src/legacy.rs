//! Backend abstraction over how commands reach ADB.
//!
//! [`NativeBackend`] is the default and speaks the ADB wire protocol directly.
//! [`LegacyCliBackend`] (feature `legacy-cli`) shells out to the Platform Tools
//! `adb` executable for hosts that only have the official client installed.

use crate::device::DeviceInfo;
use crate::error::AdbError;
use crate::shell::ShellResult;

/// Common interface for ADB transports.
pub trait AdbBackend {
    /// List attached devices.
    fn devices(&mut self) -> Result<Vec<DeviceInfo>, AdbError>;
    /// Run a shell command, keeping stdout, stderr and the exit code.
    fn shell(&mut self, serial: &str, cmd: &str) -> Result<ShellResult, AdbError>;
    /// Forward host TCP `local` to device `remote`; returns the bound host port.
    fn forward(&mut self, serial: &str, local: u16, remote: &str) -> Result<u16, AdbError>;
    /// Reverse device `remote` to host TCP `local`.
    fn reverse(&mut self, serial: &str, remote: &str, local: u16) -> Result<(), AdbError>;
}

/// Default backend: the pure-Rust ADB client.
pub struct NativeBackend {
    client: crate::AdbClient,
}

impl NativeBackend {
    /// Connect to the local ADB server with default settings.
    pub fn connect_default() -> Result<Self, AdbError> {
        Ok(Self {
            client: crate::AdbClient::connect_default()?,
        })
    }

    /// Wrap an existing client.
    pub fn new(client: crate::AdbClient) -> Self {
        Self { client }
    }

    /// The wrapped client.
    pub fn client(&self) -> &crate::AdbClient {
        &self.client
    }
}

impl AdbBackend for NativeBackend {
    fn devices(&mut self) -> Result<Vec<DeviceInfo>, AdbError> {
        self.client.list_devices()
    }

    fn shell(&mut self, serial: &str, cmd: &str) -> Result<ShellResult, AdbError> {
        self.client.shell_v2(serial, cmd)
    }

    fn forward(&mut self, serial: &str, local: u16, remote: &str) -> Result<u16, AdbError> {
        self.client
            .forward(serial, &format!("tcp:{local}"), remote)?;
        Ok(local)
    }

    fn reverse(&mut self, serial: &str, remote: &str, local: u16) -> Result<(), AdbError> {
        self.client.reverse(serial, remote, &format!("tcp:{local}"))
    }
}

#[cfg(feature = "legacy-cli")]
pub use cli::LegacyCliBackend;
#[cfg(feature = "legacy-shim")]
pub use shim::LegacyShimBackend;
pub use transport::Transport;

#[cfg(feature = "legacy-cli")]
mod cli;
#[cfg(feature = "legacy-shim")]
mod shim;
mod transport;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_backend_implements_the_backend_trait() {
        fn assert_backend<T: AdbBackend>() {}
        assert_backend::<NativeBackend>();
    }
}
