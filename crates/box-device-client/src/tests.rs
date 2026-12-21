//! Unit tests for the remote control client.

use std::io::{Read, Write};

use box_proto::{ControlMsg, DisplayPowerMode};

use super::*;
use std::net::TcpListener;
use std::thread;

#[test]
fn t2_01_host_client_ping_and_tap_roundtrip() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let srv = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        for expected_seq in [10u64, 0, 0, 0, u64::MAX] {
            let mut hdr = [0u8; 8];
            sock.read_exact(&mut hdr).unwrap();
            let len = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
            let mut body = vec![0u8; len];
            sock.read_exact(&mut body).unwrap();
            let resp = ControlMsg::Pong(expected_seq).encode_frame().unwrap();
            sock.write_all(&resp).unwrap();
        }
    });

    let mut client = RemoteClient::connect(addr).unwrap();
    assert_eq!(client.ping(10).unwrap(), 10);
    client.set_display_power(DisplayPowerMode::Off).unwrap();
    client.tap(540, 1200).unwrap();
    client.shutdown().unwrap();
    srv.join().unwrap();
}
