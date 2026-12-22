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
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn mode_switches_reject_conflicting_serial_flags_before_connecting() {
    let dir = TempDir::new("mode-switch-serial-flags");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let tcp = format!("tcp:{}", listener.local_addr().unwrap());
    let socket = "localfilesystem:/tmp/box-adb-unneeded.sock";
    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        "#!/bin/sh\nprintf 'unexpected adb invocation\\n'\n",
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();
    for endpoint in [&tcp, socket] {
        for args in [
            &["-s", "PHONE_A", "usb", "-s", "PHONE_B"][..],
            &["-sPHONE_A", "--serial=PHONE_B", "tcpip"][..],
            &["-s", "PHONE_A", "device", "--serial", "PHONE_B", "usb"][..],
            &["device", "-s", "PHONE_A", "tcpip", "5555", "-sPHONE_B"][..],
        ] {
            let out = Command::new(BOX)
                .env("HOME", &dir.0)
                .env("BOX_ADB_ADB_PATH", &fake_adb)
                .args(["-L", endpoint])
                .args(args)
                .output()
                .unwrap();
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && stderr.contains("conflicting device selectors"),
                "{args:?} on {endpoint}: {stderr}"
            );
            assert!(out.stdout.is_empty());
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
        }
    }
}

#[test]
fn mode_switches_reject_surplus_operands_before_connecting() {
    let dir = TempDir::new("mode-switch-surplus");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let socket = format!("tcp:{}", listener.local_addr().unwrap());
    for args in [
        &["tcpip", "pixel5", "5038"][..],
        &["tcpip", "5038", "pixel5", "extra"][..],
        &["usb", "pixel5", "pixel6"][..],
    ] {
        let out = Command::new(BOX)
            .env("HOME", &dir.0)
            .args(["-L", &socket])
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains(&format!("usage: box-adb {}", args[0])),
            "{args:?}: {stderr}"
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn non_utf8_server_address_or_port_is_rejected() {
    let dir = TempDir::new("server-endpoint-non-utf8");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    for key in ["ANDROID_ADB_SERVER_ADDRESS", "ANDROID_ADB_SERVER_PORT"] {
        let out = Command::new(BOX)
            .env("HOME", &dir.0)
            .env_remove("ADB_SERVER_SOCKET")
            .env("ANDROID_ADB_SERVER_ADDRESS", "127.0.0.1")
            .env(
                "ANDROID_ADB_SERVER_PORT",
                listener.local_addr().unwrap().port().to_string(),
            )
            .env(key, OsStr::from_bytes(b"\xff"))
            .args(["device", "devices"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains(&format!("{key} must be valid UTF-8")),
            "{stderr}"
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn unix_socket_mode_switches_forward_the_selected_endpoint_and_device() {
    let dir = TempDir::new("mode-switch-unix");
    let cfg_dir = dir.0.join(".config/box-adb");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::write(cfg_dir.join("devices.conf"), "fold=SER\n").unwrap();
    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        r#"#!/bin/sh
case "$*" in
  '-s SER get-serialno') printf 'SER\n' ;;
  *) printf '%s\n' "${ADB_SERVER_SOCKET-unset}" "$@" ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let recording = dir.0.join("mode-switches.jsonl");
    let run = |socket, args: &[&str]| {
        let mut cmd = Command::new(BOX);
        cmd.env("HOME", &dir.0)
            .env("BOX_ADB_ADB_PATH", &fake_adb)
            .env("BOX_ADB_RECORD", &recording)
            .env("ANDROID_SERIAL", OsStr::from_bytes(b"\xff"))
            .env_remove("ADB_SERVER_SOCKET");
        if let Some(socket) = socket {
            cmd.env("ADB_SERVER_SOCKET", socket);
        }
        cmd.args(args).output().unwrap()
    };
    let spec = "localfilesystem:/tmp/box-adb-test.sock";
    for (env, args, forwarded) in [
        (None, &["-L", spec, "-s", "fold", "usb", "SER"][..], "usb\n"),
        (Some(spec), &["tcpip", "fold"][..], "tcpip\n5555\n"),
        (
            None,
            &["-L", spec, "-s", "fold", "device", "usb", "-sSER"][..],
            "usb\n",
        ),
        (
            Some(spec),
            &["device", "--serial=fold", "tcpip", "5038"][..],
            "tcpip\n5038\n",
        ),
    ] {
        let out = run(env, args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("{spec}\n-s\nSER\n{forwarded}")
        );
    }
    let invalid = run(Some(spec), &["usb", "fold", "other"]);
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty(), "Platform Tools was invoked");
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("usage: box-adb usb"));
    let records = fs::read_to_string(recording).unwrap();
    let results: Vec<_> = records
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap()["ok"].as_bool())
        .collect();
    assert_eq!(
        results,
        [Some(true), Some(true), Some(true), Some(true), Some(false)]
    );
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
        ("-L invalid", &["-L", "/tmp/box-adb-missing.sock"], None),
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
fn host_only_mode_switch_inherits_the_adb_server_port() {
    let dir = TempDir::new("mode-switch-inherited-port");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:devices-l");
        stream.write_all(b"OKAY000bSER\tdevice\n").unwrap();
        drop(stream);
        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:transport:SER");
        stream.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_request(&mut stream).as_deref(), Some("usb:"));
        stream.write_all(b"OKAYrestarting in USB mode\n").unwrap();
    });

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env(
            "ADB_SERVER_SOCKET",
            "localfilesystem:/tmp/box-adb-unused.sock",
        )
        .env("ANDROID_ADB_SERVER_ADDRESS", "invalid:host")
        .env("ANDROID_ADB_SERVER_PORT", port.to_string())
        .args(["-H", "127.0.0.1", "-s", "SER", "usb"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    server.join().unwrap();
}

#[test]
fn port_only_mode_switch_does_not_replace_an_unresolvable_inherited_host() {
    let dir = TempDir::new("mode-switch-inherited-host");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = listener.local_addr().unwrap();
    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("ADB_SERVER_SOCKET", format!("tcp:{endpoint}"))
        .env("ANDROID_ADB_SERVER_ADDRESS", "invalid:host")
        .args(["-P", &endpoint.port().to_string(), "-s", "SER", "usb"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
fn mode_switches_reject_conflicting_server_flags_before_connecting() {
    let dir = TempDir::new("mode-switch-endpoint-conflict");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let socket = format!("tcp:{}", listener.local_addr().unwrap());
    for flags in [["-H", "127.0.0.1"], ["-P", "5037"]] {
        let out = Command::new(BOX)
            .env("HOME", &dir.0)
            .args(flags)
            .args(["-L", &socket, "usb"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains("-L is incompatible with -H or -P"),
            "{stderr}"
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn tcpip_starts_the_local_adb_server_when_it_is_not_running() {
    let dir = TempDir::new("tcpip-autostart");
    let marker = dir.0.join("server-started");
    let port = {
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };

    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        r#"#!/bin/sh
[ "$#" -eq 3 ] && [ "$1" = -P ] && [ "$2" = "$BOX_TEST_PORT" ] && [ "$3" = start-server ] || exit 99
[ -z "${ADB_SERVER_SOCKET+x}${ANDROID_ADB_SERVER_ADDRESS+x}${ANDROID_ADB_SERVER_PORT+x}" ] || exit 98
: > "$BOX_TEST_START_MARKER"
"#,
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let server = thread::spawn(move || {
        // Process startup may be delayed when the compatibility tests run concurrently.
        let deadline = Instant::now() + Duration::from_secs(60);
        while !marker.exists() {
            assert!(
                Instant::now() < deadline,
                "adb start-server was not invoked"
            );
            thread::sleep(Duration::from_millis(5));
        }
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:devices-l");
        let devices = "SER\tdevice\n";
        write!(stream, "OKAY{:04x}{devices}", devices.len()).unwrap();
        drop(stream);

        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:transport:SER");
        stream.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_request(&mut stream).as_deref(), Some("tcpip:5555"));
        stream
            .write_all(b"OKAYrestarting in TCP mode port: 5555\n")
            .unwrap();
    });

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env("BOX_TEST_START_MARKER", dir.0.join("server-started"))
        .env("BOX_TEST_PORT", port.to_string())
        .env(
            "ADB_SERVER_SOCKET",
            "localfilesystem:/tmp/box-adb-unused.sock",
        )
        .env("ANDROID_ADB_SERVER_ADDRESS", "127.0.0.1")
        .env("ANDROID_ADB_SERVER_PORT", "5037")
        .env_remove("ANDROID_SERIAL")
        .args(["-P", &port.to_string(), "tcpip", "5555"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "box-adb -P {port} tcpip should auto-start the server: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("restarting in TCP mode port: 5555"));
    server.join().unwrap();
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
        .env_remove("ANDROID_ADB_SERVER_ADDRESS")
        .env_remove("ANDROID_SERIAL")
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
            .env_remove("ANDROID_ADB_SERVER_PORT")
            .env_remove("ANDROID_SERIAL");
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

#[test]
fn dash_l_wins_over_dash_p_for_device_commands() {
    let dir = TempDir::new("device-socket-precedence");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let srv = thread::spawn(move || {
        let (mut s, req) = accept_adb_request(&listener);
        assert_eq!(req, "host:devices-l");
        let body = "SER\tdevice\n";
        s.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes())
            .unwrap();
    });

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .args([
            "-L",
            &format!("tcp:{port}"),
            "-P",
            "5999",
            "device",
            "devices",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "-L should take precedence: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("SER"));
    srv.join().unwrap();
}

#[test]
fn ipv6_loopback_mode_switch_refuses_local_start() {
    let dir = TempDir::new("mode-switch-ipv6");
    let marker = dir.0.join("adb-called");
    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        format!("#!/bin/sh\ntouch '{}'\nexit 99\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();
    let port = {
        let probe = TcpListener::bind("[::1]:0").unwrap();
        probe.local_addr().unwrap().port()
    };

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_ADB_SERVER_ADDRESS")
        .env_remove("ANDROID_ADB_SERVER_PORT")
        .args(["-H", "::1", "-P", &port.to_string(), "usb"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(stderr.contains("cannot auto-start"), "{stderr}");
    assert!(!marker.exists(), "Platform Tools adb must not be started");
}

#[test]
fn mode_switch_auto_starts_with_env_port_only() {
    let dir = TempDir::new("mode-switch-env-port");
    let marker = dir.0.join("server-started");
    let port = {
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    };

    let fake_adb = dir.0.join("adb");
    fs::write(
        &fake_adb,
        r#"#!/bin/sh
[ "$#" -eq 3 ] && [ "$1" = -P ] && [ "$2" = "$BOX_TEST_PORT" ] && [ "$3" = start-server ] || exit 99
[ -z "${ADB_SERVER_SOCKET+x}${ANDROID_ADB_SERVER_ADDRESS+x}${ANDROID_ADB_SERVER_PORT+x}" ] || exit 98
: > "$BOX_TEST_START_MARKER"
"#,
    )
    .unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let server = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !marker.exists() {
            assert!(
                Instant::now() < deadline,
                "adb start-server was not invoked"
            );
            thread::sleep(Duration::from_millis(5));
        }
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:devices-l");
        let devices = "SER\tdevice\n";
        write!(stream, "OKAY{:04x}{devices}", devices.len()).unwrap();
        drop(stream);

        let (mut stream, request) = accept_adb_request(&listener);
        assert_eq!(request, "host:transport:SER");
        stream.write_all(b"OKAY").unwrap();
        assert_eq!(read_adb_request(&mut stream).as_deref(), Some("usb:"));
        stream.write_all(b"OKAYrestarting in USB mode\n").unwrap();
    });

    let out = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .env("BOX_TEST_START_MARKER", dir.0.join("server-started"))
        .env("BOX_TEST_PORT", port.to_string())
        .env("ANDROID_ADB_SERVER_PORT", port.to_string())
        .env_remove("ADB_SERVER_SOCKET")
        .env_remove("ANDROID_ADB_SERVER_ADDRESS")
        .env_remove("ANDROID_SERIAL")
        .args(["usb"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "box-adb usb should auto-start the server from the env port: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("restarting in USB mode"));
    server.join().unwrap();
}
