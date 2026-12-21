//! Shell execution and structured shell results.

use std::io::{self, Read};

use crate::client::AdbClient;
use crate::error::AdbError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellResult {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exit_code: Option<i32>,
}

impl ShellResult {
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
    pub fn stderr_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

impl AdbClient {
    /// Run a shell command and return UTF-8 output (`shell:<cmd>`).
    pub fn shell(&self, serial: &str, cmd: &str) -> Result<String, AdbError> {
        let bytes = self.exec_out(serial, cmd)?;
        String::from_utf8(bytes).map_err(|_| AdbError::InvalidUtf8)
    }

    /// Run a command via `exec:` without a read timeout (for long-lived daemon processes).
    pub fn shell_long_lived(&self, serial: &str, cmd: &str) -> Result<Vec<u8>, AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, &format!("exec:{cmd}"))?;
        stream.set_read_timeout(None)?;
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf)?;
        Ok(buf)
    }

    /// Run a command via `exec:` and return raw binary bytes without newline translation.
    pub fn exec_out(&self, serial: &str, cmd: &str) -> Result<Vec<u8>, AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, &format!("exec:{cmd}"))?;
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf)?;
        Ok(buf)
    }

    /// Execute a command via ADB `shell,v2,raw:` protocol capturing stdout, stderr, and exit code.
    /// Falls back to legacy `exec:` (with `exit_code = None`) if `shell,v2` is unsupported.
    pub fn shell_v2(&self, serial: &str, cmd: &str) -> Result<ShellResult, AdbError> {
        let mut stream = self.open_transport(serial)?;
        match Self::send_cmd(&mut stream, &format!("shell,v2,raw:{cmd}")) {
            Ok(()) => {
                let mut stdout = Vec::new();
                let mut stderr = Vec::new();
                let mut exit_code = None;
                loop {
                    let mut hdr = [0u8; 5];
                    match stream.read_exact(&mut hdr) {
                        Ok(()) => {}
                        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                        Err(e) => return Err(AdbError::Io(e)),
                    }
                    let id = hdr[0];
                    let len = u32::from_le_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
                    if len > 16 * 1024 * 1024 {
                        return Err(AdbError::PayloadTooLarge(len));
                    }
                    let mut payload = vec![0u8; len];
                    if len > 0 {
                        stream.read_exact(&mut payload)?;
                    }
                    match id {
                        1 => stdout.extend_from_slice(&payload),
                        2 => stderr.extend_from_slice(&payload),
                        3 => {
                            if let Some(&code) = payload.first() {
                                exit_code = Some(i32::from(code));
                            }
                            break;
                        }
                        _ => {}
                    }
                }
                Ok(ShellResult {
                    stdout,
                    stderr,
                    exit_code,
                })
            }
            Err(AdbError::DeviceFail(_)) => {
                let stdout = self.exec_out(serial, cmd)?;
                Ok(ShellResult {
                    stdout,
                    stderr: Vec::new(),
                    exit_code: None,
                })
            }
            Err(e) => Err(e),
        }
    }
}
