//! Unit tests for the ADB client.

use super::*;
use std::io::Read;
use std::net::TcpStream;

mod mock_forward_apps;
mod mock_sync_shell;
mod mock_wireless_mode;

fn read_adb_req(stream: &mut TcpStream) -> String {
    let mut hdr = [0u8; 4];
    stream.read_exact(&mut hdr).unwrap();
    let len = parse_hex_len(hdr).unwrap();
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).unwrap();
    String::from_utf8(buf).unwrap()
}
