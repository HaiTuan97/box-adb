#![cfg(unix)]

use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BOX: &str = env!("CARGO_BIN_EXE_box-adb");

/// Read one ADB request from `stream`; `None` means the peer connected and closed (a probe).
fn read_adb_request(stream: &mut TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    if stream
        .read(&mut len_buf[..1])
        .expect("read ADB request header")
        == 0
    {
        return None;
    }
    stream
        .read_exact(&mut len_buf[1..])
        .expect("read full ADB request header");
    let len = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
    let mut req = vec![0u8; len];
    stream
        .read_exact(&mut req)
        .expect("read full ADB request body");
    Some(String::from_utf8(req).unwrap())
}

/// Accept the next connection carrying an ADB request, skipping empty probe connections.
fn accept_adb_request(listener: &TcpListener) -> (TcpStream, String) {
    let timeout = Duration::from_secs(10);
    let deadline = Instant::now() + timeout;
    listener.set_nonblocking(true).unwrap();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(!remaining.is_zero(), "timed out waiting for an ADB request");
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(remaining)).unwrap();
                stream.set_write_timeout(Some(remaining)).unwrap();
                if let Some(req) = read_adb_request(&mut stream) {
                    return (stream, req);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("accept ADB connection: {error}"),
        }
    }
}

#[test]
#[should_panic(expected = "read full ADB request body")]
fn mock_rejects_a_truncated_adb_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    peer.write_all(b"0008host").unwrap();
    peer.shutdown(std::net::Shutdown::Write).unwrap();
    accept_adb_request(&listener);
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("box-adb-{label}-{}-{stamp:x}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[path = "compat/adb_compat.rs"]
mod adb_compat;
#[path = "compat/opt.rs"]
mod opt;
#[path = "compat/pkg.rs"]
mod pkg;
#[path = "compat/replay_mode.rs"]
mod replay_mode;
#[path = "compat/tcpip.rs"]
mod tcpip;
