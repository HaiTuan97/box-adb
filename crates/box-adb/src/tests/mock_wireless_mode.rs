//! Mock-server tests for `tcpip` / `usb` adbd mode switching.

use super::read_adb_req;
use crate::{AdbClient, AdbError};
use std::io::{self, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[test]
fn tcpip_switches_adbd_to_tcp_mode() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut stream), "host:transport:TEST");
        stream.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_req(&mut stream), "tcpip:5555");
        stream.write_all(b"OKAY").unwrap();
        stream
            .write_all(b"restarting in TCP mode port: 5555\n")
            .unwrap();
    });
    let adb = AdbClient::new(address).unwrap();
    let out = adb.tcpip("TEST", 5555).unwrap();
    assert_eq!(out, "restarting in TCP mode port: 5555");
    server.join().unwrap();
}

#[test]
fn usb_switches_adbd_back_to_usb_mode() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut stream), "host:transport:TEST");
        stream.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_req(&mut stream), "usb:");
        stream.write_all(b"OKAY").unwrap();
        stream.write_all(b"restarting in USB mode\n").unwrap();
    });
    let adb = AdbClient::new(address).unwrap();
    let out = adb.usb("TEST").unwrap();
    assert_eq!(out, "restarting in USB mode");
    server.join().unwrap();
}

#[test]
fn tcpip_rejects_port_zero() {
    let client = AdbClient::new("127.0.0.1:1").unwrap();
    assert!(client.tcpip("TEST", 0).is_err());
}

#[test]
fn mode_switch_requires_some_response_data_on_timeout() {
    for response in ["", "restarting in USB mode\n"] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (finished, hold_open) = mpsc::channel::<()>();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert_eq!(read_adb_req(&mut stream), "host:transport:TEST");
            stream.write_all(b"OKAY").unwrap();
            assert_eq!(read_adb_req(&mut stream), "usb:");
            stream.write_all(b"OKAY").unwrap();
            stream.write_all(response.as_bytes()).unwrap();
            let _ = hold_open.recv();
        });
        let result = AdbClient::new(address)
            .unwrap()
            .with_timeout(Duration::from_millis(250))
            .usb("TEST");
        drop(finished);
        server.join().unwrap();
        if response.is_empty() {
            assert!(
                matches!(&result, Err(AdbError::Io(error))
                    if matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock)),
                "{result:?}"
            );
        } else {
            assert_eq!(result.unwrap(), response.trim());
        }
    }
}

#[test]
fn server_socket_parser_accepts_port_only_and_rejects_paths() {
    use crate::client::parse_server_socket;

    assert_eq!(parse_server_socket("tcp:5038").unwrap(), "127.0.0.1:5038");
    assert_eq!(parse_server_socket("tcp::5038").unwrap(), "127.0.0.1:5038");
    assert_eq!(
        parse_server_socket("tcp:localhost:5038").unwrap(),
        "localhost:5038"
    );
    assert!(parse_server_socket("/tmp/adb.sock").is_err());
    assert!(parse_server_socket("tcp:").is_err());
    assert!(parse_server_socket("tcp::").is_err());
}
