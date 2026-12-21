#![cfg(unix)]

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const BOX: &str = env!("CARGO_BIN_EXE_box-adb");

/// Read one ADB request from `stream`; `None` means the peer connected and closed (a probe).
fn read_adb_request(stream: &mut TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    let mut filled = 0;
    while filled < len_buf.len() {
        match stream.read(&mut len_buf[filled..]) {
            Ok(0) => return None,
            Ok(n) => filled += n,
            Err(e) => panic!("read ADB request length: {e}"),
        }
    }
    let len = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
    let mut req = vec![0u8; len];
    stream.read_exact(&mut req).unwrap();
    Some(String::from_utf8(req).unwrap())
}

/// Accept the next connection carrying an ADB request, skipping empty probe connections.
fn accept_adb_request(listener: &TcpListener) -> (TcpStream, String) {
    loop {
        let (mut stream, _) = listener.accept().unwrap();
        if let Some(req) = read_adb_request(&mut stream) {
            return (stream, req);
        }
    }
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
#[path = "compat/tcpip.rs"]
mod tcpip;
