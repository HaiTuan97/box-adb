use super::*;

#[test]
fn mirror_passes_the_selected_socket_to_an_external_executable() {
    let dir = TempDir::new("server-flag-defaults");
    let mirror = dir.0.join("box-mirror");
    fs::write(
        &mirror,
        "#!/bin/sh\nprintf '%s|%s|%s\\n' \"$ANDROID_ADB_SERVER_ADDRESS\" \"$ANDROID_ADB_SERVER_PORT\" \"${ADB_SERVER_SOCKET-unset}\"\n",
    )
    .unwrap();
    fs::set_permissions(&mirror, fs::Permissions::from_mode(0o755)).unwrap();

    for (flags, expected) in [
        (&["-P", "5038"][..], "127.0.0.1|5038|tcp:127.0.0.1:5038\n"),
        (&["-H", "::1"][..], "::1|5037|tcp:[::1]:5037\n"),
        (
            &["-H", "remote.example", "-P", "5038"][..],
            "remote.example|5038|tcp:remote.example:5038\n",
        ),
    ] {
        let out = Command::new(BOX)
            .env("BOX_ADB_MIRROR_PATH", &mirror)
            .env("ANDROID_ADB_SERVER_ADDRESS", "inherited.example")
            .env("ANDROID_ADB_SERVER_PORT", "5039")
            .env("ADB_SERVER_SOCKET", "tcp:5040")
            .args(flags)
            .arg("mirror")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{flags:?}");
    }
}

#[test]
fn pkg1_global_dash_h_p_l_before_device_honors_custom_adb_server_and_validates_port() {
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let srv = thread::spawn(move || {
        for _ in 0..2 {
            let (mut s, _) = listener.accept().unwrap();
            let mut len_buf = [0u8; 4];
            s.read_exact(&mut len_buf).unwrap();
            let len = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
            let mut req = vec![0u8; len];
            s.read_exact(&mut req).unwrap();
            let body = "SER123\tdevice\tmodel:Mock\n";
            let reply = format!("OKAY{:04x}{body}", body.len());
            s.write_all(reply.as_bytes()).unwrap();
        }
    });

    // 1. -H + -P must override an inherited bogus ADB_SERVER_SOCKET.
    let out1 = Command::new(BOX)
        .env("ADB_SERVER_SOCKET", "tcp:127.0.0.1:1")
        .args([
            "-H",
            "127.0.0.1",
            "-P",
            &port.to_string(),
            "device",
            "devices",
        ])
        .output()
        .unwrap();
    assert!(
        out1.status.success(),
        "box-adb -H 127.0.0.1 -P {port} device devices should succeed, stderr: {}",
        String::from_utf8_lossy(&out1.stderr)
    );
    assert!(String::from_utf8_lossy(&out1.stdout).contains("SER123"));

    // 2. -L tcp:host:port must connect to that socket.
    let out2 = Command::new(BOX)
        .env("ADB_SERVER_SOCKET", "tcp:127.0.0.1:1")
        .args(["-L", &format!("tcp:127.0.0.1:{port}"), "device", "devices"])
        .output()
        .unwrap();
    assert!(
        out2.status.success(),
        "box-adb -L tcp:127.0.0.1:{port} device devices should succeed, stderr: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    assert!(String::from_utf8_lossy(&out2.stdout).contains("SER123"));

    srv.join().unwrap();

    // 3. Invalid -P port must error explicitly rather than silently falling back to 5037.
    let bad = Command::new(BOX)
        .args(["-P", "notaport", "device", "devices"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("port") || stderr.contains("notaport"),
        "invalid -P should report clear port error, got: {stderr:?}"
    );
}

#[test]
fn pkg1_cli_forward_and_reverse_no_rebind_send_norebind_over_wire() {
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    let read_req = |s: &mut std::net::TcpStream| -> String {
        let mut len_buf = [0u8; 4];
        s.read_exact(&mut len_buf).unwrap();
        let len = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
        let mut req = vec![0u8; len];
        s.read_exact(&mut req).unwrap();
        String::from_utf8(req).unwrap()
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let srv = thread::spawn(move || {
        let mut seen = Vec::new();
        // Command 1: device forward --no-rebind -> host:devices-l + host-serial:SER:forward:norebind:...
        let (mut s1, _) = listener.accept().unwrap();
        let _ = read_req(&mut s1);
        let body = "SER\tdevice\n";
        s1.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes())
            .unwrap();

        let (mut s2, _) = listener.accept().unwrap();
        seen.push(read_req(&mut s2));
        s2.write_all(b"OKAYOKAY").unwrap();

        // Command 2: device reverse --no-rebind -> host:devices-l + host:transport:SER + reverse:forward:norebind:...
        let (mut s3, _) = listener.accept().unwrap();
        let _ = read_req(&mut s3);
        s3.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes())
            .unwrap();

        let (mut s4, _) = listener.accept().unwrap();
        let _ = read_req(&mut s4);
        s4.write_all(b"OKAY").unwrap();
        seen.push(read_req(&mut s4));
        s4.write_all(b"OKAYOKAY").unwrap();

        seen
    });

    let fwd = Command::new(BOX)
        .args([
            "-P",
            &port.to_string(),
            "-s",
            "SER",
            "device",
            "forward",
            "--no-rebind",
            "tcp:8080",
            "tcp:8080",
        ])
        .output()
        .unwrap();
    assert!(
        fwd.status.success(),
        "forward --no-rebind failed: {}",
        String::from_utf8_lossy(&fwd.stderr)
    );

    let rev = Command::new(BOX)
        .args([
            "-P",
            &port.to_string(),
            "-s",
            "SER",
            "device",
            "reverse",
            "--no-rebind",
            "tcp:9090",
            "tcp:9090",
        ])
        .output()
        .unwrap();
    assert!(
        rev.status.success(),
        "reverse --no-rebind failed: {}",
        String::from_utf8_lossy(&rev.stderr)
    );

    let seen = srv.join().unwrap();
    assert_eq!(
        seen[0],
        "host-serial:SER:forward:norebind:tcp:8080;tcp:8080"
    );
    assert_eq!(seen[1], "reverse:forward:norebind:tcp:9090;tcp:9090");
}
