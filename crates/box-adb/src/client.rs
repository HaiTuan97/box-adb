//! ADB server connection and transport primitives.

use std::io::{self, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::device::{DeviceInfo, parse_devices_l};
use crate::error::AdbError;
use crate::transport::{encode_frame, read_len_string, read_status};

pub const DEFAULT_ADB_ADDR: &str = "127.0.0.1:5037";

/// Whether the ADB server address was pinned by `ADB_SERVER_SOCKET` (e.g. `-L`).
pub fn server_socket_is_explicit() -> bool {
    std::env::var_os("ADB_SERVER_SOCKET").is_some()
}

#[derive(Debug, Clone)]
pub struct AdbClient {
    pub(crate) addr: SocketAddr,
    pub(crate) timeout: Duration,
}

impl AdbClient {
    /// Connect configuration from `ADB_SERVER_SOCKET`, `ANDROID_ADB_SERVER_ADDRESS` /
    /// `ANDROID_ADB_SERVER_PORT` or the default.
    ///
    /// An explicit `ADB_SERVER_SOCKET` is never ignored: unsupported forms (such as a
    /// Unix socket path) are a configuration error instead of silently falling back
    /// to `127.0.0.1:5037`, which could target the wrong device.
    pub fn connect_default() -> Result<Self, AdbError> {
        if let Some(sock) = server_env("ADB_SERVER_SOCKET")? {
            return Self::connect_socket(&sock);
        }
        let host = server_env("ANDROID_ADB_SERVER_ADDRESS")?;
        let host = host
            .as_deref()
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .unwrap_or("127.0.0.1");
        let host = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .filter(|host| host.contains(':'))
            .unwrap_or(host);
        let port = match server_env("ANDROID_ADB_SERVER_PORT")?.as_deref() {
            Some(raw) if !raw.trim().is_empty() => raw.trim().parse::<u16>().map_err(|_| {
                AdbError::Config(format!("invalid ANDROID_ADB_SERVER_PORT {raw:?}"))
            })?,
            _ => 5037,
        };
        Self::new((host, port))
    }

    /// Use this explicit ADB server socket without consulting the environment.
    pub fn connect_socket(socket: &str) -> Result<Self, AdbError> {
        Self::new(parse_server_socket(socket)?)
    }

    pub fn new(addr: impl ToSocketAddrs) -> Result<Self, AdbError> {
        let mut addrs: Vec<SocketAddr> = addr.to_socket_addrs()?.collect();
        // Prefer IPv4 loopback before IPv6 when resolving e.g. "localhost:5037".
        addrs.sort_by_key(|a| if a.is_ipv4() { 0 } else { 1 });
        let resolved = addrs
            .into_iter()
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::AddrNotAvailable, "no socket addr"))?;
        Ok(Self {
            addr: resolved,
            timeout: Duration::from_secs(10),
        })
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The ADB server address this client talks to.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Check that an ADB server is reachable at [`Self::addr`].
    pub fn probe(&self) -> Result<(), AdbError> {
        self.open_stream().map(|_| ())
    }

    pub(crate) fn open_stream(&self) -> Result<TcpStream, AdbError> {
        let stream = TcpStream::connect_timeout(&self.addr, self.timeout)?;
        let _ = stream.set_nodelay(true);
        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;
        Ok(stream)
    }

    pub(crate) fn send_cmd(stream: &mut TcpStream, cmd: &str) -> Result<(), AdbError> {
        let frame = encode_frame(cmd)?;
        stream.write_all(&frame)?;
        read_status(stream)
    }

    pub(crate) fn open_transport(&self, serial: &str) -> Result<TcpStream, AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(&mut stream, &format!("host:transport:{serial}"))?;
        Ok(stream)
    }

    /// List attached devices (`host:devices-l`).
    pub fn list_devices(&self) -> Result<Vec<DeviceInfo>, AdbError> {
        let mut stream = self.open_stream()?;
        Self::send_cmd(&mut stream, "host:devices-l")?;
        let text = read_len_string(&mut stream)?;
        Ok(parse_devices_l(&text))
    }
}

fn server_env(key: &str) -> Result<Option<String>, AdbError> {
    match std::env::var(key) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(AdbError::Config(format!("{key} must be valid UTF-8")))
        }
    }
}

/// Parse an ADB server socket specification.
///
/// Accepted forms are `tcp:<host>:<port>`, `tcp:<port>` (loopback) and
/// `tcp::<port>` (loopback). Anything else is rejected instead of being ignored.
pub(crate) fn parse_server_socket(sock: &str) -> Result<String, AdbError> {
    let addr = sock.strip_prefix("tcp:").ok_or_else(|| {
        AdbError::Config(format!(
            "unsupported ADB_SERVER_SOCKET {sock:?}: the native client only supports tcp:<host>:<port>"
        ))
    })?;
    if addr.is_empty() {
        return Err(AdbError::Config(format!(
            "invalid ADB_SERVER_SOCKET {sock:?}: missing host and port"
        )));
    }
    if let Some(port) = addr.strip_prefix(':') {
        if port.is_empty() {
            return Err(AdbError::Config(format!(
                "invalid ADB_SERVER_SOCKET {sock:?}: missing port"
            )));
        }
        return Ok(format!("127.0.0.1:{port}"));
    }
    if !addr.is_empty() && addr.chars().all(|c| c.is_ascii_digit()) {
        return Ok(format!("127.0.0.1:{addr}"));
    }
    Ok(addr.to_owned())
}
