//! Legacy Java shim backend (feature `legacy-shim`).
//!
//! The shim (`android-shim/Server.java`) loads the same native library as the
//! current agent, so it speaks the same `P5RM` control protocol. The ADB
//! operations therefore delegate to the native client; the shim-specific part
//! is launching the Java process and forwarding its abstract sockets.

use std::thread;

use super::AdbBackend;
use crate::client::AdbClient;
use crate::device::DeviceInfo;
use crate::error::AdbError;
use crate::forward::ForwardLease;
use crate::shell::ShellResult;

/// Backend for the old Java shim agent.
#[derive(Clone, Debug)]
pub struct LegacyShimBackend {
    adb: AdbClient,
}

impl LegacyShimBackend {
    /// Connect to the local ADB server.
    pub fn connect_default() -> Result<Self, AdbError> {
        Ok(Self {
            adb: AdbClient::connect_default()?,
        })
    }

    /// Use an existing client.
    pub fn new(adb: AdbClient) -> Self {
        Self { adb }
    }

    /// Launch the legacy shim on `serial` and forward its control socket.
    ///
    /// Returns the forward lease; dropping it removes the host-side forward.
    pub fn start_shim(&self, serial: &str, max_size: u16) -> Result<ForwardLease, AdbError> {
        let lease = self
            .adb
            .acquire_fresh_forward(serial, "localabstract:pixel5_remote_ctrl")?;
        let adb = self.adb.clone();
        let serial = serial.to_owned();
        thread::spawn(move || {
            let _ = adb.shell_long_lived(
                &serial,
                &format!(
                    "CLASSPATH=/data/local/tmp/classes.dex app_process / com.bizbox.boxagent.Server /data/local/tmp/libbox_agent.so pixel5_remote_ctrl '' '' {max_size}"
                ),
            );
        });
        Ok(lease)
    }
}

impl AdbBackend for LegacyShimBackend {
    fn devices(&mut self) -> Result<Vec<DeviceInfo>, AdbError> {
        self.adb.list_devices()
    }

    fn shell(&mut self, serial: &str, cmd: &str) -> Result<ShellResult, AdbError> {
        self.adb.shell_v2(serial, cmd)
    }

    fn forward(&mut self, serial: &str, local: u16, remote: &str) -> Result<u16, AdbError> {
        self.adb.forward(serial, &format!("tcp:{local}"), remote)?;
        Ok(local)
    }

    fn reverse(&mut self, serial: &str, remote: &str, local: u16) -> Result<(), AdbError> {
        self.adb.reverse(serial, remote, &format!("tcp:{local}"))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    fn read_req(stream: &mut std::net::TcpStream) -> String {
        let mut hdr = [0u8; 4];
        stream.read_exact(&mut hdr).unwrap();
        let len = crate::transport::parse_hex_len(hdr).unwrap();
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn start_shim_forwards_control_socket_and_launches_java() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = thread::spawn(move || {
            // 1. acquire_fresh_forward
            let (mut fwd, _) = listener.accept().unwrap();
            assert_eq!(
                read_req(&mut fwd),
                "host-serial:SER:forward:norebind:tcp:0;localabstract:pixel5_remote_ctrl"
            );
            fwd.write_all(b"OKAY").unwrap();
            fwd.write_all(b"OKAY").unwrap();
            fwd.write_all(b"000527183").unwrap();
            // 2. shell_long_lived
            let (mut shell, _) = listener.accept().unwrap();
            assert_eq!(read_req(&mut shell), "host:transport:SER");
            shell.write_all(b"OKAY").unwrap();
            let exec = read_req(&mut shell);
            assert!(
                exec.starts_with("exec:CLASSPATH=/data/local/tmp/classes.dex app_process / com.bizbox.boxagent.Server"),
                "unexpected exec: {exec}"
            );
            assert!(exec.contains("pixel5_remote_ctrl"));
            assert!(exec.ends_with("1280"));
            shell.write_all(b"OKAY").unwrap();
        });

        let adb = AdbClient::new(addr).unwrap();
        let backend = LegacyShimBackend::new(adb);
        let lease = backend.start_shim("SER", 1280).unwrap();
        assert_eq!(lease.port, 27183);
        srv.join().unwrap();
    }
}
