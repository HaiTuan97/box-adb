//! Mock-server tests for sync, shell, transport and device selection.

use super::read_adb_req;
use crate::{
    AdbClient, AdbError, DeviceInfo, DeviceState, TargetError, encode_frame, parse_aliases_checked,
    parse_devices_l, parse_hex_len, resolve_target,
};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;


#[test]
fn t1_01_frame_encode_and_hex_parse() {
    assert_eq!(encode_frame("").unwrap(), b"0000");
    assert_eq!(encode_frame("host:devices").unwrap(), b"000Chost:devices");
    let max = "a".repeat(0xFFFF);
    let encoded = encode_frame(&max).unwrap();
    assert_eq!(&encoded[0..4], b"FFFF");
    assert!(matches!(
        encode_frame(&"a".repeat(0x10000)),
        Err(AdbError::PayloadTooLarge(0x10000))
    ));
    assert!(matches!(
        parse_hex_len(*b"ZZZZ"),
        Err(AdbError::InvalidHexLength(_))
    ));
}

#[test]
fn t1_02_parse_devices_l_variants() {
    let sample = "\
08101FDD4000BP         device usb:339738624X product:redfin model:Pixel_5 device:redfin transport_id:3
emulator-5554          offline
ABC123                 unauthorized
";
    let devices = parse_devices_l(sample);
    assert_eq!(devices.len(), 3);
    assert_eq!(devices[0].serial, "08101FDD4000BP");
    assert_eq!(devices[0].state, DeviceState::Device);
    assert_eq!(devices[0].model.as_deref(), Some("Pixel_5"));
    assert_eq!(devices[0].device.as_deref(), Some("redfin"));
    assert_eq!(devices[1].state, DeviceState::Offline);
    assert_eq!(devices[2].state, DeviceState::Unauthorized);
}

#[test]
fn t1_03_sync_send_chunks_over_64kb() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut sock), "host:transport:DEV1");
        sock.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_req(&mut sock), "sync:");
        sock.write_all(b"OKAY").unwrap();

        let mut hdr = [0u8; 8];
        sock.read_exact(&mut hdr).unwrap();
        assert_eq!(&hdr[0..4], b"SEND");
        let spec_len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        let mut spec = vec![0u8; spec_len];
        sock.read_exact(&mut spec).unwrap();
        assert_eq!(spec, b"/data/local/tmp/test.bin,420");

        let mut received = Vec::new();
        let mut chunk_count = 0usize;
        loop {
            let mut tag = [0u8; 8];
            sock.read_exact(&mut tag).unwrap();
            let val = u32::from_le_bytes([tag[4], tag[5], tag[6], tag[7]]) as usize;
            if &tag[0..4] == b"DATA" {
                chunk_count += 1;
                let mut chunk = vec![0u8; val];
                sock.read_exact(&mut chunk).unwrap();
                received.extend_from_slice(&chunk);
            } else if &tag[0..4] == b"DONE" {
                assert_eq!(val, 1_700_000_000);
                break;
            } else {
                panic!("unexpected sync tag");
            }
        }
        assert_eq!(chunk_count, 4); // 200 KB => 64+64+64+8
        assert_eq!(received.len(), 200 * 1024);
        sock.write_all(b"OKAY\0\0\0\0").unwrap();
    });

    let client = AdbClient::new(addr).unwrap();
    let payload = vec![0xABu8; 200 * 1024];
    client
        .sync_send("DEV1", "/data/local/tmp/test.bin", 0o644, 1_700_000_000, &payload)
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn t1_04_exec_out_preserves_binary_bytes() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let expected: Vec<u8> = (0u8..=255).collect();
    let expected_srv = expected.clone();

    let handle = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut sock), "host:transport:DEV1");
        sock.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_req(&mut sock), "exec:cat /data/local/tmp/bin");
        sock.write_all(b"OKAY").unwrap();
        sock.write_all(&expected_srv).unwrap();
    });

    let client = AdbClient::new(addr).unwrap();
    let got = client.exec_out("DEV1", "cat /data/local/tmp/bin").unwrap();
    assert_eq!(got, expected);
    handle.join().unwrap();
}

#[test]
fn t15_10_interrupted_sync_upload_is_not_reported_as_complete() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut socket), "host:transport:DEV1");
        socket.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_req(&mut socket), "sync:");
        socket.write_all(b"OKAY").unwrap();
        let mut header = [0; 8];
        for command in [b"SEND", b"DATA"] {
            socket.read_exact(&mut header).unwrap();
            assert_eq!(&header[..4], command);
            let size = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
            socket.read_exact(&mut vec![0; size]).unwrap();
        }
        // Disconnect after one chunk without acknowledging completion.
    });
    let client = AdbClient::new(address).unwrap();
    let data = vec![42; 128 * 1024];
    assert!(client.sync_send("DEV1", "/data/local/tmp/fixture", 0o644, 0, &data).is_err());
    server.join().unwrap();
}

#[test]
fn t11_02_sync_list_and_recv_mock() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let h = thread::spawn(move || {
        // 1. LIST
        let (mut s1, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut s1), "host:transport:DEV1");
        s1.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_req(&mut s1), "sync:");
        s1.write_all(b"OKAY").unwrap();
        let mut hdr = [0u8; 8];
        s1.read_exact(&mut hdr).unwrap();
        assert_eq!(&hdr[0..4], b"LIST");
        let plen = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        let mut p = vec![0u8; plen];
        s1.read_exact(&mut p).unwrap();
        s1.write_all(b"DENT").unwrap();
        s1.write_all(&0o100644u32.to_le_bytes()).unwrap();
        s1.write_all(&123u32.to_le_bytes()).unwrap();
        s1.write_all(&1000u32.to_le_bytes()).unwrap();
        s1.write_all(&8u32.to_le_bytes()).unwrap();
        s1.write_all(b"demo.txt").unwrap();
        s1.write_all(b"DONE").unwrap();
        s1.write_all(&[0u8; 16]).unwrap();

        // 2. RECV
        let (mut s2, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut s2), "host:transport:DEV1");
        s2.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_req(&mut s2), "sync:");
        s2.write_all(b"OKAY").unwrap();
        s2.read_exact(&mut hdr).unwrap();
        assert_eq!(&hdr[0..4], b"RECV");
        let rlen = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        let mut rp = vec![0u8; rlen];
        s2.read_exact(&mut rp).unwrap();
        s2.write_all(b"DATA").unwrap();
        s2.write_all(&5u32.to_le_bytes()).unwrap();
        s2.write_all(b"hello").unwrap();
        s2.write_all(b"DONE\0\0\0\0").unwrap();
    });

    let client = AdbClient::new(addr).unwrap();
    let entries = client.sync_list("DEV1", "/sdcard").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "demo.txt");
    assert_eq!(entries[0].size, 123);

    let bytes = client.sync_recv("DEV1", "/sdcard/demo.txt").unwrap();
    assert_eq!(bytes, b"hello");
    h.join().unwrap();
}

#[test]
fn t16_01_target_and_alias_resolution_variants() {
    let devices = vec![
        DeviceInfo {
            serial: "SER1".to_owned(),
            state: DeviceState::Device,
            product: None,
            model: Some("Pixel_5".to_owned()),
            device: None,
            transport: "usb".to_owned(),
            transport_id: Some("1".to_owned()),
        },
        DeviceInfo {
            serial: "SER_OFF".to_owned(),
            state: DeviceState::Offline,
            product: None,
            model: None,
            device: None,
            transport: "wifi".to_owned(),
            transport_id: None,
        },
        DeviceInfo {
            serial: "SER_UNAUTH".to_owned(),
            state: DeviceState::Unauthorized,
            product: None,
            model: None,
            device: None,
            transport: "usb".to_owned(),
            transport_id: None,
        },
    ];
    assert!(matches!(
        parse_aliases_checked("p5=SER1\np5=SER2\n"),
        Err(TargetError::DuplicateAlias(a)) if a == "p5"
    ));
    let aliases = parse_aliases_checked("p5=SER1\noff=SER_OFF\nunauth=SER_UNAUTH\n").unwrap();
    assert_eq!(resolve_target(&devices, &aliases, None).unwrap(), "SER1");
    assert_eq!(resolve_target(&devices, &aliases, Some("p5")).unwrap(), "SER1");
    assert_eq!(resolve_target(&devices, &aliases, Some("off")), Err(TargetError::Offline("off".to_owned())));
    assert_eq!(resolve_target(&devices, &aliases, Some("unauth")), Err(TargetError::Unauthorized("unauth".to_owned())));
    assert_eq!(resolve_target(&devices, &aliases, Some("missing")), Err(TargetError::NotFound("missing".to_owned())));

    let mut two = devices.clone();
    two[1].state = DeviceState::Device;
    assert!(matches!(resolve_target(&two, &aliases, None), Err(TargetError::Ambiguous(v)) if v.len() == 2));
}

#[test]
fn t16_03_device_watcher_streams_and_cancels_cleanly() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut s), "host:track-devices-l");
        s.write_all(b"OKAY").unwrap();
        for payload in [
            "SER_A device usb:1\nSER_B device usb:2\n",
            "SER_A offline usb:1\nSER_B device usb:2\n",
            "SER_B device usb:2\n",
            "SER_A device usb:1\nSER_B device usb:2\n",
        ] {
            let frame = encode_frame(payload).unwrap();
            s.write_all(&frame).unwrap();
        }
        thread::sleep(Duration::from_millis(200));
    });
    let client = AdbClient::new(addr).unwrap();
    let (rx, mut handle) = client.watch_devices().unwrap();
    let e1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let e2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let e3 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let e4 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(e1[0].state, DeviceState::Device);
    assert_eq!(e2[0].state, DeviceState::Offline);
    assert_eq!(e3.len(), 1);
    assert_eq!(e4.len(), 2);
    handle.cancel();
    srv.join().unwrap();
}

#[test]
fn t16_08_shell_v2_stdout_stderr_exit_code_and_legacy_fallback() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        for case in 0..3 {
            let (mut s, _) = listener.accept().unwrap();
            let _ = read_adb_req(&mut s);
            s.write_all(b"OKAY").unwrap();
            let _ = read_adb_req(&mut s);
            if case < 2 {
                s.write_all(b"OKAY").unwrap();
                let write_pkt = |sock: &mut TcpStream, id: u8, data: &[u8]| {
                    sock.write_all(&[id]).unwrap();
                    sock.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
                    sock.write_all(data).unwrap();
                };
                write_pkt(&mut s, 1, b"out1");
                write_pkt(&mut s, 2, b"err1");
                write_pkt(&mut s, 3, &[if case == 0 { 0 } else { 42 }]);
            } else {
                let fail = encode_frame("unknown command").unwrap();
                s.write_all(b"FAIL").unwrap();
                s.write_all(&fail).unwrap();
                let (mut s2, _) = listener.accept().unwrap();
                let _ = read_adb_req(&mut s2);
                s2.write_all(b"OKAY").unwrap();
                let _ = read_adb_req(&mut s2);
                s2.write_all(b"OKAY").unwrap();
                s2.write_all(b"legacy_out").unwrap();
            }
        }
    });

    let client = AdbClient::new(addr).unwrap();
    let r0 = client.shell_v2("SER", "ok").unwrap();
    assert_eq!((r0.stdout_lossy().as_str(), r0.stderr_lossy().as_str(), r0.exit_code), ("out1", "err1", Some(0)));
    let r1 = client.shell_v2("SER", "fail").unwrap();
    assert_eq!(r1.exit_code, Some(42));
    let r2 = client.shell_v2("SER", "legacy").unwrap();
    assert_eq!((r2.stdout_lossy().as_str(), r2.exit_code), ("legacy_out", None));
    srv.join().unwrap();
}
