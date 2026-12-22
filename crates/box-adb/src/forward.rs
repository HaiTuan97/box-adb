//! Port forward/reverse leases and ownership-safe allocation.

use std::io::Read;
use std::net::{SocketAddr, TcpListener};

use crate::client::AdbClient;
use crate::error::AdbError;
use crate::transport::{read_len_string, read_status};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardEntry {
    pub serial: String,
    pub local: String,
    pub remote: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverseEntry {
    pub serial: String,
    pub remote: String,
    pub local: String,
}

pub struct ForwardLease {
    adb: AdbClient,
    pub serial: String,
    pub local: String,
    pub port: u16,
    pub owned: bool,
}

impl ForwardLease {
    /// The forwarded TCP listener is on the ADB server's host.
    pub fn addr(&self) -> SocketAddr {
        let mut addr = self.adb.addr();
        addr.set_port(self.port);
        addr
    }
}

impl Drop for ForwardLease {
    fn drop(&mut self) {
        if self.owned {
            let _ = self.adb.kill_forward(&self.serial, &self.local);
        }
    }
}

pub struct ReverseLease {
    adb: AdbClient,
    pub serial: String,
    pub remote: String,
    pub owned: bool,
}

impl Drop for ReverseLease {
    fn drop(&mut self) {
        if self.owned {
            let _ = self.adb.kill_reverse(&self.serial, &self.remote);
        }
    }
}

impl AdbClient {
    /// Forward `local` (e.g. `tcp:27183`) to `remote` (e.g. `localabstract:pixel5_remote_test`).
    pub fn forward(&self, serial: &str, local: &str, remote: &str) -> Result<(), AdbError> {
        self.forward_inner(serial, local, remote, false)
    }

    /// Forward `local` to `remote` with `norebind` (`host-serial:<serial>:forward:norebind:<local>;<remote>`).
    pub fn forward_norebind(&self, serial: &str, local: &str, remote: &str) -> Result<(), AdbError> {
        self.forward_inner(serial, local, remote, true)
    }

    fn forward_inner(
        &self,
        serial: &str,
        local: &str,
        remote: &str,
        norebind: bool,
    ) -> Result<(), AdbError> {
        if [local, remote].iter().any(|s| {
            s.is_empty() || s.bytes().any(|b| b == b';' || b == 0 || b.is_ascii_control())
        }) {
            return Err(AdbError::BadStatus(
                "invalid forward endpoint specification".to_owned(),
            ));
        }
        let mut stream = self.open_stream()?;
        let prefix = if norebind { "forward:norebind:" } else { "forward:" };
        Self::send_cmd(
            &mut stream,
            &format!("host-serial:{serial}:{prefix}{local};{remote}"),
        )?;
        // ADB server sends an optional second OKAY/port frame for forward.
        let mut extra = [0u8; 4];
        match stream.read_exact(&mut extra) {
            Ok(()) if &extra == b"FAIL" => {
                let msg = read_len_string(&mut stream)?;
                return Err(AdbError::DeviceFail(msg));
            }
            Ok(()) | Err(_) => {}
        }
        Ok(())
    }

    /// Remove a port forward (`host-serial:<serial>:killforward:<local>`).
    pub fn kill_forward(&self, serial: &str, local: &str) -> Result<(), AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(
            &mut stream,
            &format!("host-serial:{serial}:killforward:{local}"),
        )
    }

    /// List active ADB port forwards (`host:list-forward`).
    pub fn list_forwards(&self) -> Result<Vec<ForwardEntry>, AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(&mut stream, "host:list-forward")?;
        let raw = read_len_string(&mut stream)?;
        let mut entries = Vec::new();
        for line in raw.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                entries.push(ForwardEntry {
                    serial: parts[0].to_owned(),
                    local: parts[1].to_owned(),
                    remote: parts[2].to_owned(),
                });
            }
        }
        Ok(entries)
    }

    /// Acquire a port forward on `serial`, reusing an existing mapping if already owned or allocating a free port.
    pub fn acquire_forward(
        &self,
        serial: &str,
        preferred_port: Option<u16>,
        remote: &str,
    ) -> Result<ForwardLease, AdbError> {
        let forwards = self.list_forwards().unwrap_or_default();
        if let Some(existing) = forwards
            .iter()
            .find(|f| f.serial == serial && f.remote == remote && f.local.starts_with("tcp:"))
            && let Ok(port) = existing.local[4..].parse::<u16>()
        {
            return Ok(ForwardLease {
                adb: self.clone(),
                serial: serial.to_owned(),
                local: existing.local.clone(),
                port,
                owned: false,
            });
        }
        let port = match preferred_port {
            Some(p) if !forwards.iter().any(|f| f.local == format!("tcp:{p}")) => p,
            _ => {
                let l = TcpListener::bind("127.0.0.1:0")?;
                l.local_addr()?.port()
            }
        };
        let local = format!("tcp:{port}");
        self.forward(serial, &local, remote)?;
        Ok(ForwardLease {
            adb: self.clone(),
            serial: serial.to_owned(),
            local,
            port,
            owned: true,
        })
    }

    /// Allocate a fresh TCP port on the ADB server. Each caller owns its mapping.
    pub fn acquire_fresh_forward(
        &self,
        serial: &str,
        remote: &str,
    ) -> Result<ForwardLease, AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(
            &mut stream,
            &format!("host-serial:{serial}:forward:norebind:tcp:0;{remote}"),
        )?;
        read_status(&mut stream)?;
        let assigned = read_len_string(&mut stream)?;
        let port = assigned
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or_else(|| AdbError::BadStatus(format!("invalid forwarded port: {assigned}")))?;
        Ok(ForwardLease {
            adb: self.clone(),
            serial: serial.to_owned(),
            local: format!("tcp:{port}"),
            port,
            owned: true,
        })
    }

    /// Create a reverse port mapping (`reverse:forward:<remote>;<local>`).
    pub fn reverse(&self, serial: &str, remote: &str, local: &str) -> Result<(), AdbError> {
        self.reverse_inner(serial, remote, local, false)
    }

    /// Create a reverse port mapping with `norebind` (`reverse:forward:norebind:<remote>;<local>`).
    pub fn reverse_norebind(&self, serial: &str, remote: &str, local: &str) -> Result<(), AdbError> {
        self.reverse_inner(serial, remote, local, true)
    }

    fn reverse_inner(
        &self,
        serial: &str,
        remote: &str,
        local: &str,
        norebind: bool,
    ) -> Result<(), AdbError> {
        if [remote, local].iter().any(|s| {
            s.is_empty()
                || s.bytes()
                    .any(|b| b == b';' || b == 0 || b.is_ascii_whitespace() || b.is_ascii_control())
        }) {
            return Err(AdbError::BadStatus(
                "invalid reverse endpoint specification".to_owned(),
            ));
        }
        let mut stream = self.open_transport(serial)?;
        let prefix = if norebind {
            "reverse:forward:norebind:"
        } else {
            "reverse:forward:"
        };
        Self::send_cmd(&mut stream, &format!("{prefix}{remote};{local}"))?;
        let mut extra = [0u8; 4];
        if stream.read_exact(&mut extra).is_ok() && &extra == b"FAIL" {
            let msg = read_len_string(&mut stream)?;
            return Err(AdbError::DeviceFail(msg));
        }
        Ok(())
    }

    /// List reverse port mappings on `serial` (`reverse:list-forward`).
    pub fn list_reverses(&self, serial: &str) -> Result<Vec<ReverseEntry>, AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, "reverse:list-forward")?;
        let raw = read_len_string(&mut stream)?;
        let mut out = Vec::new();
        for line in raw.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                out.push(ReverseEntry {
                    serial: serial.to_owned(),
                    remote: parts[1].to_owned(),
                    local: parts[2].to_owned(),
                });
            }
        }
        Ok(out)
    }

    /// Remove a reverse port mapping (`reverse:killforward:<remote>`).
    pub fn kill_reverse(&self, serial: &str, remote: &str) -> Result<(), AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, &format!("reverse:killforward:{remote}"))
    }

    /// Acquire an owned reverse port mapping on `serial`, leaving pre-existing mappings untouched on Drop.
    pub fn acquire_reverse(
        &self,
        serial: &str,
        remote: &str,
        local: &str,
    ) -> Result<ReverseLease, AdbError> {
        let existing = self.list_reverses(serial).unwrap_or_default();
        if existing.iter().any(|r| r.remote == remote && r.local == local) {
            return Ok(ReverseLease {
                adb: self.clone(),
                serial: serial.to_owned(),
                remote: remote.to_owned(),
                owned: false,
            });
        }
        self.reverse(serial, remote, local)?;
        Ok(ReverseLease {
            adb: self.clone(),
            serial: serial.to_owned(),
            remote: remote.to_owned(),
            owned: true,
        })
    }
}
