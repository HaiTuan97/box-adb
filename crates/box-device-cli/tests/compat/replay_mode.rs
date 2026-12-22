use super::*;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use serde_json::{Value, json};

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
    let cfg_dir = dir.0.join(".config/box-adb");
    fs::create_dir_all(&cfg_dir).unwrap();
    let aliases = cfg_dir.join("devices.conf");

    for via_socket_flag in [false, true] {
        fs::write(&aliases, "original=SER\n").unwrap();
        let recording = dir.0.join(format!("mode-{via_socket_flag}.jsonl"));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let socket = format!("tcp:{addr}");
        let port = addr.port().to_string();
        let mut record = command(&dir);
        record
            .env("ADB_SERVER_SOCKET", &fallback_socket)
            .env("BOX_ADB_RECORD", &recording);
        if via_socket_flag {
            record
                .env("ANDROID_SERIAL", OsStr::from_bytes(b"\xff"))
                .args(["-L", &socket, "-s", "original"]);
        } else {
            record.args(["-H", "127.0.0.1", "-P", &port]);
        }
        let server = mock_usb_switch(listener.try_clone().unwrap());
        let out = record.arg("usb").output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        server.join().unwrap();
        let step = read_record(&recording);
        assert_eq!(step["adb_server"], socket);
        assert_eq!(step["adb_serial"], "SER");
        // Remapped or duplicate aliases must not affect the recorded serial.
        let changed_aliases = if via_socket_flag {
            "original=OTHER\nSER=OTHER\n"
        } else {
            "original=OTHER\noriginal=THIRD\n"
        };
        fs::write(&aliases, changed_aliases).unwrap();

        let server = mock_usb_switch(listener.try_clone().unwrap());
        let out = command(&dir)
            .env("ADB_SERVER_SOCKET", &fallback_socket)
            .env("ANDROID_SERIAL", "OTHER")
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

        let list_listener = listener.try_clone().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, request) = accept_adb_request(&list_listener);
            assert_eq!(request, "host:devices-l");
            stream.write_all(b"OKAY000dOTHER\tdevice\n").unwrap();
        });
        let missing = command(&dir)
            .env("ADB_SERVER_SOCKET", &fallback_socket)
            .env("ANDROID_SERIAL", "OTHER")
            .args(["replay", "--exact"])
            .arg(&recording)
            .output()
            .unwrap();
        assert!(!missing.status.success());
        assert!(String::from_utf8_lossy(&missing.stderr).contains("device 'SER' not found"));
        server.join().unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        drop(listener);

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
        r#"#!/bin/sh
case "$*" in
  get-serialno|'-s SER get-serialno') printf '%s\n' "${BOX_TEST_SERIAL:-SER}" ;;
  '-s SER usb') printf '%s\n' "$ADB_SERVER_SOCKET" "$@" ;;
  *) exit 99 ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();
    let socket = dir.0.canonicalize().unwrap().join("recorded.sock");
    let socket = format!("localfilesystem:{}", socket.display());

    let recorded = command(&dir)
        .current_dir(&dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env("BOX_ADB_RECORD", &record_path)
        .args(["-L", "localfilesystem:recorded.sock", "device", "usb"])
        .output()
        .unwrap();
    assert!(
        recorded.status.success(),
        "{}",
        String::from_utf8_lossy(&recorded.stderr)
    );
    let step = read_record(&record_path);
    assert_eq!(step["adb_server"], socket);
    assert_eq!(step["adb_serial"], "SER");

    let replay = || {
        let mut cmd = command(&dir);
        cmd.current_dir(&other_dir.0)
            .env("BOX_ADB_ADB_PATH", &fake_adb)
            .env("ADB_SERVER_SOCKET", "localfilesystem:other.sock")
            .env("ANDROID_SERIAL", "OTHER")
            .args(["replay", "--quiet"])
            .arg(&record_path);
        cmd
    };
    let replayed = replay().output().unwrap();
    assert!(
        replayed.status.success(),
        "{}",
        String::from_utf8_lossy(&replayed.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&replayed.stdout),
        format!("{socket}\n-s\nSER\nusb\n")
    );

    let changed = replay().env("BOX_TEST_SERIAL", "OTHER").output().unwrap();
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("refusing to switch ADB mode"));
    assert!(changed.stdout.is_empty());
}

#[test]
fn legacy_mode_switch_missing_the_endpoint_or_serial_is_not_sent() {
    let dir = TempDir::new("replay-mode-legacy");
    let recording = dir.0.join("legacy.jsonl");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("tcp:{}", listener.local_addr().unwrap());
    let mut step = json!({
        "argv": ["-s", "SER", "usb"],
        "ok": true,
        "wait": {"ui": {"text_contains": "ready"}}
    });
    for missing in ["ADB server endpoint", "ADB device serial"] {
        fs::write(&recording, step.to_string()).unwrap();
        let out = command(&dir)
            .env("ADB_SERVER_SOCKET", &endpoint)
            .args(["replay", "--exact"])
            .arg(&recording)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains(&format!("no {missing}")));
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        step["adb_server"] = json!(endpoint);
    }
}

#[test]
fn pinned_wait_checks_ui_through_the_recorded_adb_transport() {
    let dir = TempDir::new("replay-pinned-direct-ui");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let recording = dir.0.join("guarded.jsonl");
    let step = json!({
        "argv": ["usb"],
        "adb_server": format!("tcp:{}", listener.local_addr().unwrap()),
        "adb_serial": "SER",
        "wait": {"ui": {"text_contains": "ready"}}
    });
    fs::write(&recording, step.to_string()).unwrap();
    let worker = thread::spawn(move || {
        for expected in ["list", "dump", "cleanup", "list", "usb"] {
            let (mut stream, request) = accept_adb_request(&listener);
            if expected == "list" {
                assert_eq!(request, "host:devices-l");
                stream.write_all(b"OKAY000bSER\tdevice\n").unwrap();
                continue;
            }
            assert_eq!(request, "host:transport:SER");
            stream.write_all(b"OKAY").unwrap();
            let service = read_adb_request(&mut stream).unwrap();
            match expected {
                "dump" => {
                    assert!(
                        service.starts_with("shell,v2,raw:uiautomator dump "),
                        "{service}"
                    );
                    let xml =
                        b"<hierarchy><node text=\"ready\" bounds=\"[0,0][10,10]\" /></hierarchy>";
                    stream.write_all(b"OKAY\x01").unwrap();
                    stream.write_all(&(xml.len() as u32).to_le_bytes()).unwrap();
                    stream.write_all(xml).unwrap();
                    stream.write_all(b"\x03\x01\x00\x00\x00\x00").unwrap();
                }
                "cleanup" => {
                    assert!(service.starts_with("shell,v2,raw:rm -f "), "{service}");
                    stream.write_all(b"OKAY\x03\x01\x00\x00\x00\x00").unwrap();
                }
                "usb" => {
                    assert_eq!(service, "usb:");
                    stream.write_all(b"OKAYrestarting in USB mode\n").unwrap();
                }
                _ => unreachable!(),
            }
        }
    });
    let out = command(&dir)
        .args(["replay", "--exact"])
        .arg(recording)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    worker.join().unwrap();
}

#[test]
fn replay_rejects_a_guarded_non_mode_command_with_a_pinned_serial() {
    let dir = TempDir::new("replay-non-mode-serial");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let recording = dir.0.join("guarded-tap.jsonl");
    let step = json!({
        "argv": ["--transport", "native", "-s", "usb", "tap", "100", "200"],
        "adb_server": format!("tcp:{}", listener.local_addr().unwrap()),
        "adb_serial": "OTHER",
        "wait": {"ui": {"text_contains": "ready"}}
    });
    fs::write(&recording, step.to_string()).unwrap();
    let out = command(&dir)
        .args(["replay", "--exact"])
        .arg(recording)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success()
            && stderr.contains("adb_serial is only supported for recorded tcpip and usb commands"),
        "{stderr}"
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
fn unix_wait_or_expect_fails_before_any_command_is_sent() {
    let dir = TempDir::new("replay-unix-guard");
    let fake_adb = dir.0.join("adb");
    let marker = dir.0.join("adb-called");
    fs::write(&fake_adb, "#!/bin/sh\n: > \"$BOX_TEST_MARKER\"\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();
    let recording = dir.0.join("guarded.jsonl");
    for guard in ["wait", "expect"] {
        let mut step = json!({
            "argv": ["usb"],
            "adb_server": "localfilesystem:/tmp/box-adb-guarded.sock",
            "adb_serial": "SER"
        });
        step[guard] = json!({"ui": {"text_contains": "ready"}});
        fs::write(&recording, step.to_string()).unwrap();
        let out = command(&dir)
            .env("BOX_ADB_ADB_PATH", &fake_adb)
            .env("BOX_TEST_MARKER", &marker)
            .args(["replay", "--exact"])
            .arg(&recording)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{guard}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("cannot evaluate wait/expect before execution"),
            "{stderr}"
        );
        assert!(!marker.exists(), "{guard} invoked Platform Tools");
    }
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
