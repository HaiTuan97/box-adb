//! Wireless ADB pairing and connect/disconnect.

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
}
