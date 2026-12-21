//! Resident host daemon (`box-adb daemon`) and zero-fork shell hooks (`box-adb init zsh|bash|powershell`).
//!
//! Keeps an in-RAM device cache (`host:track-devices`) and warm `RemoteClient` control sockets per
//! Android device so `box-adb device ...` runs in ~0.3-16 ms with zero `fork+exec`, zero `dyld`
//! overhead, and zero per-command ADB discovery across macOS, Linux, and Windows.

mod device_ops;
mod dispatch;
mod info;
mod init;
mod output;
mod server;
mod state;

pub use info::{daemon_info_path, read_daemon_info};
pub use init::init_script;
pub use server::{
    daemon_start_detached, daemon_status, daemon_stop, run_daemon, run_daemon_at, send_daemon_command,
};
