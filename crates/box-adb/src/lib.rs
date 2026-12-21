//! Pure-Rust ADB TCP client talking to ADB Server (`127.0.0.1:5037`) + direct USB (`nusb`) discovery.

pub mod usb;

mod apps;
mod client;
mod device;
mod error;
mod forward;
mod legacy;
mod logcat;
mod shell;
mod sync;
mod transport;
mod watch;
mod wireless;

#[cfg(test)]
mod tests;

pub use apps::InstallOptions;
pub use client::{AdbClient, DEFAULT_ADB_ADDR, server_socket_is_explicit};
pub use device::{
    DeviceInfo, DeviceState, TargetError, default_alias_path, load_aliases_checked,
    parse_aliases_checked, parse_devices_l, resolve_target,
};
pub use error::AdbError;
pub use forward::{ForwardEntry, ForwardLease, ReverseEntry, ReverseLease};
pub use legacy::{AdbBackend, NativeBackend, Transport};
#[cfg(feature = "legacy-cli")]
pub use legacy::LegacyCliBackend;
#[cfg(feature = "legacy-shim")]
pub use legacy::LegacyShimBackend;
pub use logcat::LogcatStream;
pub use shell::ShellResult;
pub use sync::{DirEntry, SYNC_MAX_CHUNK};
pub use transport::{encode_frame, parse_hex_len, read_len_string, read_status};
pub use watch::DeviceWatcherHandle;

#[cfg(test)]
pub(crate) use logcat::sanitize_logcat_filter;
