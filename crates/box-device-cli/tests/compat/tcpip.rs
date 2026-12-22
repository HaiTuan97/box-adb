use super::*;

use std::ffi::OsStr;
use std::net::TcpListener;
use std::os::unix::ffi::OsStrExt;
use std::thread;

#[test]
fn mode_switches_reject_conflicting_device_selectors() {
    let dir = TempDir::new("mode-switch-conflict");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let socket = format!("tcp:{}", listener.local_addr().unwrap());
    for args in [
        &["tcpip", "5555", "PHONE_B"][..],
        &["tcpip", "PHONE_B"][..],
        &["usb", "PHONE_B"][..],
    ] {
        let out = Command::new(BOX)
            .env("HOME", &dir.0)
            .args(["-L", &socket, "-s", "PHONE_A"])
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains("conflicting device selectors"),
            "{args:?}: {stderr}"
        );
        while let Ok((mut stream, _)) = listener.accept() {
            // The startup probe may connect, but must send no ADB request.
            stream.set_nonblocking(false).unwrap();
            assert_eq!(read_adb_request(&mut stream), None);
        }
    }
}

#[test]
fn non_utf8_socket_is_rejected_without_connecting_to_fallback() {
    let dir = TempDir::new("socket-non-utf8");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let invalid_socket = OsStr::from_bytes(b"tcp:\xff");
    for via_env in [false, true] {
        let mut cmd = Command::new(BOX);
        cmd.env("HOME", &dir.0)
            .env("ANDROID_ADB_SERVER_ADDRESS", "127.0.0.1")
            .env(
                "ANDROID_ADB_SERVER_PORT",
                listener.local_addr().unwrap().port().to_string(),
            )
            .env_remove("ADB_SERVER_SOCKET");
        if via_env {
            cmd.env("ADB_SERVER_SOCKET", invalid_socket);
        } else {
            cmd.arg("-L").arg(invalid_socket);
        }
        let out = cmd.arg("usb").output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains("ADB_SERVER_SOCKET must be valid UTF-8"),
            "{stderr}"
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn tcpip_uses_first_numeric_arg_as_port_and_second_as_serial() {
    let dir = TempDir::new("tcpip-args");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let srv = thread::spawn(move || {
        let (mut s, req) = accept_adb_request(&listener);
        assert_eq!(req, "host:devices-l");
        let body = "1234\tdevice\n";
        s.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes())
            .unwrap();
        let (mut s, req) = accept_adb_request(&listener);
        assert_eq!(req, "host:transport:1234");
        s.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_request(&mut s).unwrap(), "tcpip:5555");
        s.write_all(b"OKAY").unwrap();
        s.write_all(b"restarting in TCP mode port: 5555\n").unwrap();
    });

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .args(["-P", &port.to_string(), "device", "tcpip", "5555", "1234"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "device tcpip 5555 1234 failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("restarting in TCP mode port: 5555"));
    srv.join().unwrap();
}

#[test]
fn tcpip_explicit_socket_never_falls_back_to_the_default_server() {
    let dir = TempDir::new("tcpip-socket");
    let marker = dir.0.join("adb-called");
    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        format!("#!/bin/sh\ntouch '{}'\nexit 99\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    type Case<'a> = (&'a str, &'a [&'a str], Option<(&'a str, &'a str)>);
    let cases: [Case; 3] = [
        ("-L tcp", &["-L", "tcp:127.0.0.1:1"], None),
        (
            "ADB_SERVER_SOCKET",
            &[],
            Some(("ADB_SERVER_SOCKET", "tcp:127.0.0.1:1")),
        ),
        ("-L unix", &["-L", "/tmp/box-adb-missing.sock"], None),
    ];
    for (label, extra_args, extra_env) in cases {
        let mut cmd = Command::new(BOX);
        cmd.env("HOME", &dir.0)
            .env("BOX_ADB_ADB_PATH", &fake_adb)
            .env_remove("ADB_SERVER_SOCKET")
            .args(extra_args)
            .args(["tcpip", "5555"]);
        if let Some((key, value)) = extra_env {
            cmd.env(key, value);
        }
        let out = cmd.output().unwrap();
        assert!(!out.status.success(), "{label}: expected failure");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("ADB_SERVER_SOCKET") || stderr.contains("refusing"),
            "{label}: unclear error: {stderr}"
        );
        assert!(
            !marker.exists(),
            "{label}: Platform Tools adb must not be started for an explicit socket"
        );
    }
}

#[test]
fn tcpip_starts_the_local_adb_server_when_it_is_not_running() {
    let dir = TempDir::new("tcpip-autostart");
    let marker = dir.0.join("server-started");
    // Reserve a free port, then release it for the mock server.
    let port = {
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };

    let mock = dir.0.join("mock_adb.py");
    fs::write(
        &mock,
        r#"import socket, sys
port = int(sys.argv[1])
srv = socket.socket()
srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(("127.0.0.1", port))
srv.listen(8)
srv.settimeout(15)

def read_req(c):
    hdr = b""
    while len(hdr) < 4:
        chunk = c.recv(4 - len(hdr))
        if not chunk:
            return None
        hdr += chunk
    n = int(hdr, 16)
    data = b""
    while len(data) < n:
        data += c.recv(n - len(data))
    return data.decode()

seq = ["host:devices-l", "host:transport:SER", "tcpip:5555"]
idx = 0
while idx < len(seq):
    c, _ = srv.accept()
    while idx < len(seq):
        req = read_req(c)
        if req is None:
            break
        assert req == seq[idx], (req, seq[idx])
        if req == "host:devices-l":
            body = b"SER\tdevice\n"
            c.sendall(b"OKAY" + ("%04x" % len(body)).encode() + body)
            idx += 1
            break
        c.sendall(b"OKAY")
        if req.startswith("tcpip:"):
            c.sendall(b"restarting in TCP mode port: 5555\n")
        idx += 1
    c.close()
srv.close()
"#,
    )
    .unwrap();

    // The server is started with `adb -P <port> start-server`; skip those flags.
    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        format!(
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in -P|-H) shift 2 ;; *) break ;; esac\ndone\nif [ \"$1\" = \"start-server\" ]; then\n  touch '{}'\n  python3 '{}' \"$ANDROID_ADB_SERVER_PORT\" &\n  exit 0\nfi\nexit 99\n",
            marker.display(),
            mock.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_ADB_SERVER_PORT")
        .args(["-P", &port.to_string(), "tcpip", "5555"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "box-adb -P {port} tcpip should auto-start the server: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("restarting in TCP mode port: 5555"));
    assert!(marker.exists(), "adb start-server was not invoked");
}

#[test]
fn tcpip_honors_android_adb_server_address() {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    let dir = TempDir::new("tcpip-addr");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen_srv = Arc::clone(&seen);
    let srv = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut s, _)) => {
                    if let Some(req) = read_adb_request(&mut s) {
                        seen_srv.lock().unwrap().push(req);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("accept: {e}"),
            }
        }
    });

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("ANDROID_ADB_SERVER_ADDRESS", "box-adb.invalid")
        .env("ANDROID_ADB_SERVER_PORT", port.to_string())
        .env_remove("ADB_SERVER_SOCKET")
        .args(["tcpip", "5555"])
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "an unresolvable ANDROID_ADB_SERVER_ADDRESS must not silently use loopback"
    );
    srv.join().unwrap();
    assert!(
        seen.lock().unwrap().is_empty(),
        "ignored address: mock server received {:?}",
        seen.lock().unwrap()
    );
}

#[test]
fn tcpip_requires_selector_with_multiple_transports() {
    let dir = TempDir::new("tcpip-multi");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let srv = thread::spawn(move || {
        let (mut s, req) = accept_adb_request(&listener);
        assert_eq!(req, "host:devices-l");
        let body = "ONLINE\tdevice\nOFFLINE\toffline\n";
        s.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes())
            .unwrap();
        // The listener is dropped here: a client that silently picks ONLINE errors out.
    });

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .args(["-P", &port.to_string(), "tcpip", "5555"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "expected ambiguity error");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("more than one device"),
        "expected ambiguity error, got: {stderr}"
    );
    srv.join().unwrap();
}

#[test]
fn tcpip_supports_port_only_socket_specifications() {
    let dir = TempDir::new("tcpip-port-socket");
    for (label, via_env) in [("-L", false), ("ADB_SERVER_SOCKET", true)] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = thread::spawn(move || {
            let (mut s, req) = accept_adb_request(&listener);
            assert_eq!(req, "host:devices-l");
            let body = "SER\tdevice\n";
            s.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes())
                .unwrap();
            let (mut s, req) = accept_adb_request(&listener);
            assert_eq!(req, "host:transport:SER");
            s.write_all(b"OKAY").unwrap();
            assert_eq!(read_adb_request(&mut s).unwrap(), "tcpip:5555");
            s.write_all(b"OKAY").unwrap();
            s.write_all(b"restarting in TCP mode port: 5555\n").unwrap();
        });

        let socket = format!("tcp:{port}");
        let mut cmd = Command::new(BOX);
        cmd.env("HOME", &dir.0)
            .env_remove("ADB_SERVER_SOCKET")
            .env_remove("ANDROID_ADB_SERVER_ADDRESS")
            .env_remove("ANDROID_ADB_SERVER_PORT");
        if via_env {
            cmd.env("ADB_SERVER_SOCKET", &socket);
        } else {
            cmd.args(["-L", &socket]);
        }
        cmd.args(["tcpip", "5555"]);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{label} {socket}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        srv.join().unwrap();
    }
}
