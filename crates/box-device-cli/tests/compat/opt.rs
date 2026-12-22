use super::*;

const MISPLACED_TRANSPORT_FLAGS: &[(&[&str], &str)] = &[
    (&["device", "--direct-usb", "status"], "--direct-usb"),
    (&["device", "status", "--direct-usb"], "--direct-usb"),
    (
        &["device", "--transport", "legacy-cli", "shell", "true"],
        "legacy transports",
    ),
    (
        &["device", "--transport=legacy-shim", "tcpip", "5555"],
        "legacy transports",
    ),
];

#[test]
fn t16_27_cli_rejects_misplaced_transport_flags_before_contacting_adb() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = format!("tcp:{}", listener.local_addr().unwrap());
    let home = TempDir::new("invalid-transport");
    for (args, flag) in MISPLACED_TRANSPORT_FLAGS {
        let output = Command::new(BOX)
            .env("HOME", &home.0)
            .env("ADB_SERVER_SOCKET", &socket)
            .env_remove("BOX_ADB_TRANSPORT")
            .args(*args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains(flag)
                && message.contains("only supported by `box-adb device devices`"),
            "{message}"
        );
    }
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
}

#[test]
fn opt_step1_init_scripts_cover_zsh_bash_and_powershell() {
    for (sh, needle) in [
        ("zsh", "zmodload zsh/net/tcp"),
        ("bash", "/dev/tcp/127.0.0.1"),
        ("powershell", "System.Net.Sockets.TcpClient"),
    ] {
        let out = Command::new(BOX).args(["init", sh]).output().unwrap();
        assert!(
            out.status.success(),
            "box-adb init {sh} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains(needle),
            "init {sh} missing {needle:?}, got: {stdout}"
        );
        if sh == "powershell" {
            assert!(stdout.contains("(Test-BoxAdbModeSwitch -CommandArgs $Args)"));
            assert!(stdout.contains("$arg -cin @(\"tcpip\", \"usb\")"));
        }
    }
    let bad = Command::new(BOX).args(["init", "fish"]).output().unwrap();
    assert!(!bad.status.success());
}

#[test]
fn unix_shell_hooks_bypass_the_daemon_for_mode_switches() {
    let dir = TempDir::new("shell-mode-switch");
    let fake = dir.0.join("box-adb");
    fs::write(&fake, "#!/bin/sh\nprintf 'exe: %s\\n' \"$*\"\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    for sh in ["bash", "zsh"] {
        let Some(shell) = ["/bin", "/usr/bin"]
            .into_iter()
            .map(|dir| Path::new(dir).join(sh))
            .find(|path| path.is_file())
        else {
            continue;
        };
        let out = Command::new(shell)
            .env("PATH", &dir.0)
            .env("BOX_TEST_BIN", BOX)
            .env("BOX_TEST_SHELL", sh)
            .args(["-c", r#"
eval "$("$BOX_TEST_BIN" init "$BOX_TEST_SHELL")"
_box_adb_connect() { printf 'daemon\n'; return 1; }
box-adb device usb
box-adb -s phone device --transport native tcpip 5555
box-adb --serial=phone device --serial phone usb
box-adb device type usb
"#])
            .output()
            .unwrap();
        assert!(out.status.success(), "{sh}: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "exe: device usb\nexe: -s phone device --transport native tcpip 5555\nexe: --serial=phone device --serial phone usb\ndaemon\nexe: device type usb\n",
            "{sh}"
        );
    }
}

#[test]
fn opt_step1_daemon_loop_handles_ping_auth_version_devices_and_stop() {
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    // Spin up a mock ADB server returning one device on host:devices-l.
    let adb_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let adb_port = adb_listener.local_addr().unwrap().port();
    let _adb_srv = thread::spawn(move || {
        while let Ok((mut s, _)) = adb_listener.accept() {
            let mut len_buf = [0u8; 4];
            if s.read_exact(&mut len_buf).is_err() {
                continue;
            }
            let Ok(len) = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap_or(""), 16)
            else {
                continue;
            };
            let mut req = vec![0u8; len];
            if s.read_exact(&mut req).is_err() {
                continue;
            }
            let body = "MOCKSER99\tdevice\tmodel:Pixel\n";
            let _ = s.write_all(format!("OKAY{:04x}{body}", body.len()).as_bytes());
        }
    });

    let dir = TempDir::new("daemon-e2e");
    let mut daemon = Command::new(BOX)
        .env("HOME", &dir.0)
        .env("ADB_SERVER_SOCKET", format!("tcp:127.0.0.1:{adb_port}"))
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let info_path = dir.0.join(".config/box-adb/daemon.info");
    let mut info = None;
    for _ in 0..160 {
        if let Some(parsed) = box_cli::daemon::read_daemon_info(&info_path) {
            info = Some(parsed);
            break;
        }
        if let Ok(Some(st)) = daemon.try_wait() {
            let mut err = String::new();
            if let Some(mut se) = daemon.stderr.take() {
                let _ = se.read_to_string(&mut err);
            }
            panic!("daemon exited early ({st}): {err}");
        }
        thread::sleep(std::time::Duration::from_millis(50));
    }
    let (port, token, _pid) = info.expect("daemon should publish daemon.info");

    // 1. Unauthorized token must fail.
    let (_, err_unauth, code_unauth) =
        box_cli::daemon::send_daemon_command(port, "wrong-token", ".", &["__PING__"])
            .unwrap();
    assert_ne!(code_unauth, 0);
    assert!(err_unauth.contains("unauthorized"));

    // 2. Valid __PING__ and --box-version.
    let (pong, _, code) =
        box_cli::daemon::send_daemon_command(port, &token, ".", &["__PING__"]).unwrap();
    assert_eq!(code, 0);
    assert_eq!(pong.trim(), "PONG");

    let (ver, _, code) =
        box_cli::daemon::send_daemon_command(port, &token, ".", &["--box-version"])
            .unwrap();
    assert_eq!(code, 0);
    assert!(ver.starts_with("box-adb "));

    // 3. Cached RAM `device devices` returns MOCKSER99 without failing.
    let (devs, _, code) =
        box_cli::daemon::send_daemon_command(port, &token, ".", &["device", "devices"])
            .unwrap();
    assert_eq!(code, 0);
    assert!(devs.contains("MOCKSER99"), "got: {devs:?}");

    // 3b. Daemon handles `device alias list` and `device --direct-usb devices`.
    let (_, alias_err, alias_code) = box_cli::daemon::send_daemon_command(
        port,
        &token,
        ".",
        &["device", "alias", "list"],
    )
    .unwrap();
    assert_eq!(alias_code, 0, "daemon alias list failed: {alias_err}");

    let (_, usb_err, usb_code) = box_cli::daemon::send_daemon_command(
        port,
        &token,
        ".",
        &["device", "--direct-usb", "devices"],
    )
    .unwrap();
    assert_eq!(usb_code, 0, "daemon --direct-usb devices failed: {usb_err}");

    for (args, flag) in MISPLACED_TRANSPORT_FLAGS.iter().take(3) {
        let (output, error, code) =
            box_cli::daemon::send_daemon_command(port, &token, ".", args).unwrap();
        assert_ne!(code, 0, "{args:?}");
        assert!(output.is_empty(), "{output}");
        assert!(
            error.contains(flag) && error.contains("only supported by `box-adb device devices`"),
            "{error}"
        );
    }

    // 4. Clean shutdown via __STOP__.
    let (stopped, _, code) =
        box_cli::daemon::send_daemon_command(port, &token, ".", &["__STOP__"]).unwrap();
    assert_eq!(code, 0);
    assert_eq!(stopped.trim(), "STOPPED");
    let status = daemon.wait().unwrap();
    assert!(status.success());
}

#[test]
fn opt_step2_box_adb_does_not_link_gui_gpu_audio_frameworks() {
    let out = Command::new("otool").args(["-L", BOX]).output().unwrap();
    assert!(out.status.success());
    let libs = String::from_utf8_lossy(&out.stdout);
    for forbidden in [
        "AppKit.framework",
        "Cocoa.framework",
        "Metal.framework",
        "QuartzCore.framework",
        "VideoToolbox.framework",
        "CoreAudio.framework",
        "AudioUnit.framework",
    ] {
        assert!(
            !libs.contains(forbidden),
            "decoupled box-adb CLI must NOT link {forbidden}, otool -L:\n{libs}"
        );
    }
}

#[test]
fn opt_step3_shm_jpeg_fast_path_and_direct_usb_devices() {
    // 1. SHM screenshot fast-path: publish a 4x4 frame and verify JPEG encoding succeeds.
    let serial = format!("SHMTEST{}", std::process::id());
    let path = box_proto::shm::shm_frame_path(&serial);
    let pixels = vec![0x0012_3456u32; 16];
    box_proto::shm::write_shm_frame(&path, 4, 4, &pixels).unwrap();
    let (w, h, jpeg) =
        box_cli::shm::read_fresh_jpeg(&serial, 5_000).expect("SHM JPEG fast path");
    assert_eq!((w, h), (4, 4));
    assert!(jpeg.starts_with(&[0xFF, 0xD8]), "valid JPEG SOI marker");
    let _ = fs::remove_file(&path);

    // 2. --direct-usb devices works even with an unreachable ADB server port.
    let out = Command::new(BOX)
        .env("ADB_SERVER_SOCKET", "tcp:127.0.0.1:1")
        .args(["device", "--direct-usb", "devices"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "box-adb device --direct-usb devices must bypass ADB server 5037, stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
