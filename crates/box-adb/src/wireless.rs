//! Wireless ADB pairing, connect/disconnect and adbd mode switching.

use std::io::{self, Read};
use std::time::Duration;

use crate::client::AdbClient;
use crate::error::AdbError;
use crate::transport::read_len_string;

impl AdbClient {
    /// Pair with an Android 11+ device over Wireless Debugging (`host:pair:<code>:<addr>`).
    pub fn pair(&self, addr: &str, pairing_code: &str) -> Result<String, AdbError> {
        if pairing_code.is_empty()
            || pairing_code.contains([':', '\0'])
            || pairing_code.chars().any(char::is_whitespace)
        {
            return Err(AdbError::BadStatus("invalid pairing code".to_owned()));
        }
        let mut stream = self.open_stream()?;
        let pair_timeout = self.timeout.max(Duration::from_secs(30));
        let _ = stream.set_read_timeout(Some(pair_timeout));
        Self::send_cmd(&mut stream, &format!("host:pair:{pairing_code}:{addr}"))?;
        read_len_string(&mut stream)
    }

    /// Connect to a networked ADB device (`host:connect:<addr>`).
    pub fn connect_wireless(&self, addr: &str) -> Result<String, AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(&mut stream, &format!("host:connect:{addr}"))?;
        read_len_string(&mut stream)
    }

    /// Disconnect a networked ADB device (`host:disconnect:<addr>`).
    pub fn disconnect_wireless(&self, addr: &str) -> Result<String, AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(&mut stream, &format!("host:disconnect:{addr}"))?;
        read_len_string(&mut stream)
    }

    /// Restart adbd in TCP mode on `port` (`tcpip:<port>`), for wireless connections.
    pub fn tcpip(&self, serial: &str, port: u16) -> Result<String, AdbError> {
        if port == 0 {
            return Err(AdbError::BadStatus("invalid TCP port 0".to_owned()));
        }
        self.restart_adbd(serial, &format!("tcpip:{port}"))
    }

    /// Restart adbd in USB mode (`usb:`).
    pub fn usb(&self, serial: &str) -> Result<String, AdbError> {
        self.restart_adbd(serial, "usb:")
    }

    /// Ask adbd to restart in another mode and collect the message it sends back.
    fn restart_adbd(&self, serial: &str, service: &str) -> Result<String, AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, service)?;
        let mut buf = Vec::new();
        match stream.read_to_end(&mut buf) {
            Ok(_) => {}
            // adbd may keep the socket open while it restarts; keep what it sent.
            Err(e)
                if !buf.is_empty()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
            Err(e) => return Err(AdbError::Io(e)),
        }
        Ok(String::from_utf8_lossy(&buf).trim().to_owned())
    }
}
