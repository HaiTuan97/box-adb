use super::*;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use serde_json::Value;

fn mock_usb_switch(listener: TcpListener) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:devices-l");
        stream.write_all(b"OKAY000bSER\tdevice\n").unwrap();
        drop(stream);

        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:transport:SER");
        stream.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_request(&mut stream).as_deref(), Some("usb:"));
        stream.write_all(b"OKAYrestarting in USB mode\n").unwrap();
    })
}

fn command(dir: &TempDir) -> Command {
    let mut command = Command::new(BOX);
    command
        .env("HOME", &dir.0)
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_SERIAL")
        .env("BOX_ADB_RECORD", "off");
    command
}

fn read_record(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn replay_uses_the_recorded_tcp_endpoint_even_if_the_current_server_differs() {
    let dir = TempDir::new("replay-mode-tcp");
    let fallback = TcpListener::bind("127.0.0.1:0").unwrap();
    fallback.set_nonblocking(true).unwrap();
    let fallback_socket = format!("tcp:{}", fallback.local_addr().unwrap());

    for via_socket_flag in [false, true] {
        let recording = dir.0.join(format!("mode-{via_socket_flag}.jsonl"));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let socket = format!("tcp:{addr}");
        let port = addr.port().to_string();
        let mut record = command(&dir);
        record
            .env("ADB_SERVER_SOCKET", &fallback_socket)
            .env("BOX_ADB_RECORD", &recording)
            .env("ANDROID_SERIAL", OsStr::from_bytes(b"\xff"));
        if via_socket_flag {
            record.args(["-L", &socket]);
        } else {
            record.args(["-H", "127.0.0.1", "-P", &port]);
        }
        let server = mock_usb_switch(listener.try_clone().unwrap());
        let out = record.args(["-s", "SER", "usb"]).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        server.join().unwrap();
        assert_eq!(read_record(&recording)["adb_server"], socket);

        let server = mock_usb_switch(listener);
        let out = command(&dir)
            .env("ADB_SERVER_SOCKET", &fallback_socket)
            .args(["replay", "--exact"])
            .arg(&recording)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        server.join().unwrap();

        let unavailable = command(&dir)
            .env("ADB_SERVER_SOCKET", &fallback_socket)
            .args(["replay", "--exact"])
            .arg(&recording)
            .output()
            .unwrap();
        assert!(!unavailable.status.success());
        assert!(String::from_utf8_lossy(&unavailable.stderr).contains(&addr.to_string()));
    }
    assert_eq!(
        fallback.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
fn replay_uses_the_recorded_unix_endpoint_from_a_different_directory() {
    let dir = TempDir::new("replay-mode-unix");
    let other_dir = TempDir::new("replay-mode-other-cwd");
    let record_path = dir.0.join("mode.jsonl");
    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        "#!/bin/sh\nprintf '%s\\n' \"$ADB_SERVER_SOCKET\" \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();
    let socket = dir.0.canonicalize().unwrap().join("recorded.sock");
    let socket = format!("localfilesystem:{}", socket.display());

    let recorded = command(&dir)
        .current_dir(&dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env("BOX_ADB_RECORD", &record_path)
        .args([
            "-L",
            "localfilesystem:recorded.sock",
            "device",
            "-s",
            "SER",
            "usb",
        ])
        .output()
        .unwrap();
    assert!(
        recorded.status.success(),
        "{}",
        String::from_utf8_lossy(&recorded.stderr)
    );
    assert_eq!(read_record(&record_path)["adb_server"], socket);

    let replayed = command(&dir)
        .current_dir(&other_dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env("ADB_SERVER_SOCKET", "localfilesystem:other.sock")
        .args(["replay", "--quiet"])
        .arg(&record_path)
        .output()
        .unwrap();
    assert!(
        replayed.status.success(),
        "{}",
        String::from_utf8_lossy(&replayed.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&replayed.stdout),
        format!("{socket}\n-s\nSER\nusb\n")
    );
}

#[test]
fn legacy_mode_switch_without_a_recorded_endpoint_is_not_sent() {
    let dir = TempDir::new("replay-mode-legacy");
    let recording = dir.0.join("legacy.jsonl");
    fs::write(
        &recording,
        "{\"argv\":[\"-s\",\"SER\",\"usb\"],\"ok\":true}\n",
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let out = command(&dir)
        .env(
            "ADB_SERVER_SOCKET",
            format!("tcp:{}", listener.local_addr().unwrap()),
        )
        .args(["replay", "--exact"])
        .arg(recording)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no ADB server endpoint"));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
fn mode_switch_rejects_invalid_env_serial_before_talking_to_adb() {
    let dir = TempDir::new("mode-switch-invalid-serial");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let tcp = format!("tcp:{}", listener.local_addr().unwrap());
    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\nprintf 'called adb\\n'\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();
    for (socket, args) in [
        (tcp.as_str(), &["usb"][..]),
        (
            "localfilesystem:/tmp/box-adb-unused.sock",
            &["device", "tcpip", "5555"][..],
        ),
    ] {
        let out = command(&dir)
            .env("BOX_ADB_ADB_PATH", &fake_adb)
            .env("ANDROID_SERIAL", OsStr::from_bytes(b"\xff"))
            .args(["-L", socket])
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("ANDROID_SERIAL must be valid UTF-8")
        );
        assert!(out.stdout.is_empty());
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}
