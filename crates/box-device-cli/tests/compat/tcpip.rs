use super::*;

use std::net::TcpListener;
use std::thread;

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

    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"start-server\" ]; then\n  touch '{}'\n  python3 '{}' {} &\n  exit 0\nfi\nexit 99\n",
            marker.display(),
            mock.display(),
            port
        ),
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env("ANDROID_ADB_SERVER_PORT", port.to_string())
        .env_remove("ADB_SERVER_SOCKET")
        .args(["tcpip", "5555"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "box-adb tcpip should auto-start the server: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("restarting in TCP mode port: 5555"));
    assert!(marker.exists(), "adb start-server was not invoked");
}
