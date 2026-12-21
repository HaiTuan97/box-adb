use super::*;

#[test]
fn forwards_arguments_streams_and_status() {
    let dir = TempDir::new("forward");
    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\nprintf '%s\\n' \"$@\"\nprintf '\\000\\377'\ncat\nprintf '%s' 'stderr from adb' >&2\nexit 73\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = Command::new(BOX)
        .env("BOX_ADB_ADB_PATH", fake_adb)
        .args([
            "-s",
            "serial with spaces",
            "shell",
            "printf '%s' 'two words'",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"stdin payload\n")
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(73));
    assert_eq!(
        result.stdout,
        b"-s\nserial with spaces\nshell\nprintf '%s' 'two words'\n\0\xffstdin payload\n"
    );
    assert_eq!(result.stderr, b"stderr from adb");
}

#[test]
fn refuses_adapter_alias_pointing_back_to_itself() {
    let dir = TempDir::new("recursion");
    let recursive = dir.0.join("adb");
    symlink(BOX, &recursive).unwrap();
    let output = Command::new(BOX)
        .env("BOX_ADB_ADB_PATH", recursive)
        .arg("version")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("distinct from box-adb"));
}

#[test]
fn legacy_names_select_device_and_mcp_modes() {
    let dir = TempDir::new("legacy");
    let cli = dir.0.join("box-device-cli");
    symlink(BOX, &cli).unwrap();
    let output = Command::new(cli).arg("--version").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("box-device-cli "));

    let mcp = dir.0.join("box-device-mcp");
    symlink(Path::new(BOX), &mcp).unwrap();
    let mut process = Command::new(mcp)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n")
        .unwrap();
    let output = process.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"name\":\"box-device-mcp\""));
}

#[test]
fn resolves_alias_for_adb_passthrough_dash_s() {
    let dir = TempDir::new("alias-pass");
    let cfg_dir = dir.0.join(".config/box-adb");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::write(cfg_dir.join("devices.conf"), "pixel5=08101FDD4000BP\n").unwrap();

    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", fake_adb)
        .args(["-s", "pixel5", "shell", "echo", "hi"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "-s\n08101FDD4000BP\nshell\necho\nhi\n"
    );
}

#[test]
fn issue_alias_rewrite_does_not_corrupt_remote_shell_dash_s() {
    let dir = TempDir::new("alias-shell-safe");
    let cfg_dir = dir.0.join(".config/box-adb");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::write(cfg_dir.join("devices.conf"), "pixel5=08101FDD4000BP\n").unwrap();

    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .args(["-s", "pixel5", "shell", "grep", "-s", "pixel5", "/sdcard/log"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "-s\n08101FDD4000BP\nshell\ngrep\n-s\npixel5\n/sdcard/log\n",
        "leading -s alias should resolve, but -s pixel5 after subcommand must stay untouched"
    );
}

#[test]
fn issue_resolves_attached_dash_s_alias_for_adb_passthrough() {
    let dir = TempDir::new("alias-attached");
    let cfg_dir = dir.0.join(".config/box-adb");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::write(cfg_dir.join("devices.conf"), "pixel5=08101FDD4000BP\n").unwrap();

    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .args(["-spixel5", "shell", "echo", "hi"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("08101FDD4000BP"),
        "attached -spixel5 should resolve alias to serial, got: {stdout:?}"
    );
}

#[test]
fn issue_resolves_android_serial_env_alias_for_adb_passthrough() {
    let dir = TempDir::new("alias-env");
    let cfg_dir = dir.0.join(".config/box-adb");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::write(cfg_dir.join("devices.conf"), "pixel5=08101FDD4000BP\n").unwrap();

    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\nprintf '%s\\n' \"$ANDROID_SERIAL\"\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("ANDROID_SERIAL", "pixel5")
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .args(["shell", "echo", "hi"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "08101FDD4000BP",
        "ANDROID_SERIAL alias should be resolved before execing adb"
    );
}

#[test]
fn issue_scrcpy_symlink_selects_mirror_mode() {
    let dir = TempDir::new("scrcpy-symlink");
    let scrcpy = dir.0.join("scrcpy");
    symlink(BOX, &scrcpy).unwrap();

    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\necho FAKE_ADB_CALLED\nexit 99\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(&scrcpy)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .arg("--help")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "scrcpy --help symlink should succeed in mirror mode, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("FAKE_ADB_CALLED") && stdout.contains("--max-size"),
        "scrcpy symlink should dispatch to mirror help, got: {stdout:?}"
    );
}

#[test]
fn issue_box_mcp_symlink_supports_help_without_blocking() {
    let dir = TempDir::new("mcp-help");
    let mcp = dir.0.join("box-device-mcp");
    symlink(BOX, &mcp).unwrap();

    let output = Command::new(&mcp)
        .arg("--help")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("MCP") || stdout.contains("mcp"),
        "box-device-mcp --help should print MCP help, got: {stdout:?}"
    );
}

#[test]
fn issue_serial_equals_before_device_and_mirror_routes_correctly() {
    let dir = TempDir::new("serial-eq");
    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\necho FAKE_ADB_CALLED\nexit 99\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let dev_out = Command::new(BOX)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .args(["--serial=pixel5", "device", "--help"])
        .output()
        .unwrap();
    assert!(
        dev_out.status.success(),
        "box-adb --serial=pixel5 device --help should route to device mode, stderr: {}",
        String::from_utf8_lossy(&dev_out.stderr)
    );

    let mir_out = Command::new(BOX)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .args(["--serial=pixel5", "mirror", "--help"])
        .output()
        .unwrap();
    assert!(
        mir_out.status.success(),
        "box-adb --serial=pixel5 mirror --help should route to mirror mode, stderr: {}",
        String::from_utf8_lossy(&mir_out.stderr)
    );
}

#[test]
fn issue_box_adb_help_flushes_box_help_when_piped() {
    let dir = TempDir::new("help-flush");
    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\necho FAKE_ADB_HELP\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(BOX)
        .env("BOX_ADB_ADB_PATH", &fake_adb)
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("box-adb") && stdout.contains("FAKE_ADB_HELP"),
        "piped box-adb --help must flush box_help() before execing adb, got: {stdout:?}"
    );
}

#[test]
fn issue_mcp_and_agent_info_accept_help_subcommand() {
    let mcp_out = Command::new(BOX).args(["mcp", "help"]).output().unwrap();
    assert!(
        mcp_out.status.success(),
        "box-adb mcp help should succeed, stderr: {}",
        String::from_utf8_lossy(&mcp_out.stderr)
    );

    let info_out = Command::new(BOX).args(["agent-info", "help"]).output().unwrap();
    assert!(
        info_out.status.success(),
        "box-adb agent-info help should succeed, stderr: {}",
        String::from_utf8_lossy(&info_out.stderr)
    );
}

#[test]
fn issue_mirror_version_prints_version_without_launching_gui() {
    let output = Command::new(BOX)
        .args(["mirror", "--version"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "box-adb mirror --version should exit 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("box-mirror") || stdout.contains("box-adb"),
        "box-adb mirror --version should print version, got: {stdout:?}"
    );
}

#[test]
fn tcpip_and_usb_toggle_natively_with_alias_targeting() {
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    let dir = TempDir::new("tcpip-usb");
    let cfg_dir = dir.0.join(".config/box-adb");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::write(cfg_dir.join("devices.conf"), "pixel5=SER\n").unwrap();

    // If box-adb execs Platform Tools instead of handling the command, this exits 99.
    let fake_adb = dir.0.join("adb");
    fs::write(&fake_adb, "#!/bin/sh\nexit 99\n").unwrap();
    fs::set_permissions(&fake_adb, fs::Permissions::from_mode(0o755)).unwrap();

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
        for (service, reply) in [
            ("tcpip:5555", "restarting in TCP mode port: 5555\n"),
            ("usb:", "restarting in USB mode\n"),
        ] {
            // Alias resolution first: pixel5 -> SER.
            let (mut s, _) = listener.accept().unwrap();
            assert_eq!(read_req(&mut s), "host:devices-l");
            let body = "SER\tdevice\n";
            s.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes())
                .unwrap();
            // Then the transport and the adbd mode service.
            let (mut s, _) = listener.accept().unwrap();
            assert_eq!(read_req(&mut s), "host:transport:SER");
            s.write_all(b"OKAY").unwrap();
            let request = read_req(&mut s);
            assert_eq!(request, service);
            seen.push(request);
            s.write_all(b"OKAY").unwrap();
            s.write_all(reply.as_bytes()).unwrap();
        }
        seen
    });

    let port = port.to_string();
    let run = |args: &[&str]| {
        Command::new(BOX)
            .env("HOME", &dir.0)
            .env("BOX_ADB_ADB_PATH", &fake_adb)
            .args(args)
            .output()
            .unwrap()
    };

    let tcpip = run(&["-P", &port, "-s", "pixel5", "tcpip", "5555"]);
    assert!(
        tcpip.status.success(),
        "box-adb tcpip failed: {}",
        String::from_utf8_lossy(&tcpip.stderr)
    );
    assert!(
        String::from_utf8_lossy(&tcpip.stdout).contains("restarting in TCP mode port: 5555"),
        "tcpip stdout: {:?}",
        String::from_utf8_lossy(&tcpip.stdout)
    );

    let usb = run(&["-P", &port, "-s", "pixel5", "usb"]);
    assert!(
        usb.status.success(),
        "box-adb usb failed: {}",
        String::from_utf8_lossy(&usb.stderr)
    );
    assert!(
        String::from_utf8_lossy(&usb.stdout).contains("restarting in USB mode"),
        "usb stdout: {:?}",
        String::from_utf8_lossy(&usb.stdout)
    );

    assert_eq!(srv.join().unwrap(), vec!["tcpip:5555", "usb:"]);
}
