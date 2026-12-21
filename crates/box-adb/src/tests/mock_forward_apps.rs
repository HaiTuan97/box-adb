//! Mock-server tests for forward/reverse leases, install and app lifecycle.

use super::read_adb_req;
use crate::{AdbClient, InstallOptions, sanitize_logcat_filter};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;


#[test]
fn t16_21_fresh_forward_owns_only_the_adb_allocated_port() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut create, _) = listener.accept().unwrap();
        assert_eq!(
            read_adb_req(&mut create),
            "host-serial:TEST:forward:norebind:tcp:0;localabstract:box_adb_test"
        );
        create.write_all(b"OKAYOKAY000549203").unwrap();
        let (mut remove, _) = listener.accept().unwrap();
        assert_eq!(read_adb_req(&mut remove), "host-serial:TEST:killforward:tcp:49203");
        remove.write_all(b"OKAY").unwrap();
    });
    let adb = AdbClient::new(address).unwrap();
    let lease = adb.acquire_fresh_forward("TEST", "localabstract:box_adb_test").unwrap();
    assert_eq!(lease.port, 49203);
    drop(lease);
    server.join().unwrap();
}

#[test]
fn high_fix_validates_package_logcat_filter_and_reverse() {
    let client = AdbClient::new("127.0.0.1:1").unwrap();
    assert!(client.launch_app("SER", "com.foo;id").is_err());
    assert!(client.uninstall_app("SER", "com.foo;id", false, true).is_err());
    assert!(client.reverse("SER", "tcp:8080;evil", "tcp:8080").is_err());
    assert!(sanitize_logcat_filter("*:E;rm -rf /").is_err());
    assert!(sanitize_logcat_filter("-c").is_err());
    assert_eq!(sanitize_logcat_filter("ActivityManager:I *:S").unwrap(), "ActivityManager:I *:S");
}

#[test]
fn t16_10_and_t16_12_and_t16_14_uninstall_confirm_logcat_bounded_and_reverse_ownership() {
    let client = AdbClient::new("127.0.0.1:1").unwrap();
    assert!(client.uninstall_app("SER", "com.example.app", false, false).is_err());

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let _ = read_adb_req(&mut s);
        s.write_all(b"OKAY").unwrap();
        let _ = read_adb_req(&mut s);
        s.write_all(b"OKAY").unwrap();
        for i in 0..10 {
            let _ = s.write_all(format!("line_{i}\n").as_bytes());
        }
        thread::sleep(Duration::from_millis(150));
    });
    let c_log = AdbClient::new(addr).unwrap();
    let mut log = c_log.stream_logcat("SER", None, 4).unwrap();
    thread::sleep(Duration::from_millis(80));
    assert!(log.dropped_count() >= 6);
    let first = log.recv_timeout(Duration::from_millis(200)).unwrap();
    assert!(first.starts_with("line_"));
    log.stop();
    srv.join().unwrap();
}

#[test]
fn pkg1_forward_and_reverse_norebind_wire_protocol() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        // 1. forward_norebind
        let (mut s1, _) = listener.accept().unwrap();
        let req1 = read_adb_req(&mut s1);
        assert_eq!(req1, "host-serial:SER:forward:norebind:tcp:8080;tcp:8080");
        s1.write_all(b"OKAY").unwrap();
        s1.write_all(b"OKAY").unwrap();

        // 2. reverse_norebind (open_transport + reverse:forward:norebind:...)
        let (mut s2, _) = listener.accept().unwrap();
        let tr = read_adb_req(&mut s2);
        assert_eq!(tr, "host:transport:SER");
        s2.write_all(b"OKAY").unwrap();
        let req2 = read_adb_req(&mut s2);
        assert_eq!(req2, "reverse:forward:norebind:tcp:9090;tcp:9090");
        s2.write_all(b"OKAY").unwrap();
        s2.write_all(b"OKAY").unwrap();
    });

    let client = AdbClient::new(addr).unwrap();
    client
        .forward_norebind("SER", "tcp:8080", "tcp:8080")
        .unwrap();
    client
        .reverse_norebind("SER", "tcp:9090", "tcp:9090")
        .unwrap();
    srv.join().unwrap();
}

#[test]
fn pkg1_install_options_wire_pm_install_flags() {
    let tmp_apk = std::env::temp_dir().join("box_adb_pkg1_install_test.apk");
    std::fs::write(&tmp_apk, b"PK\x03\x04dummy").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        let mut captured_cmds = Vec::new();
        for _ in 0..2 {
            // 1. sync_send: transport + sync: + SEND + DATA + DONE -> OKAY
            let (mut s_sync, _) = listener.accept().unwrap();
            let _ = read_adb_req(&mut s_sync);
            s_sync.write_all(b"OKAY").unwrap();
            let _ = read_adb_req(&mut s_sync);
            s_sync.write_all(b"OKAY").unwrap();
            let mut hdr = [0u8; 8];
            loop {
                s_sync.read_exact(&mut hdr).unwrap();
                let tag = &hdr[0..4];
                let len = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
                if tag == b"DONE" {
                    s_sync.write_all(b"OKAY\0\0\0\0").unwrap();
                    break;
                }
                let mut body = vec![0u8; len];
                s_sync.read_exact(&mut body).unwrap();
            }

            // 2. shell_v2: pm install ...
            let (mut s_inst, _) = listener.accept().unwrap();
            let _ = read_adb_req(&mut s_inst);
            s_inst.write_all(b"OKAY").unwrap();
            let cmd = read_adb_req(&mut s_inst);
            captured_cmds.push(cmd);
            s_inst.write_all(b"OKAY").unwrap();
            let out = b"Success\n";
            s_inst.write_all(&[1]).unwrap();
            s_inst.write_all(&(out.len() as u32).to_le_bytes()).unwrap();
            s_inst.write_all(out).unwrap();
            s_inst.write_all(&[3, 1, 0, 0, 0, 0]).unwrap();

            // 3. shell_v2: rm -f ...
            let (mut s_rm, _) = listener.accept().unwrap();
            let _ = read_adb_req(&mut s_rm);
            s_rm.write_all(b"OKAY").unwrap();
            let _ = read_adb_req(&mut s_rm);
            s_rm.write_all(b"OKAY").unwrap();
            s_rm.write_all(&[3, 1, 0, 0, 0, 0]).unwrap();
        }
        captured_cmds
    });

    let client = AdbClient::new(addr).unwrap();
    let all_opts = InstallOptions {
        replace: true,
        allow_test: true,
        allow_downgrade: true,
        grant_permissions: true,
        forward_lock: true,
    };
    client
        .install_apk_with_options("SER", &tmp_apk, all_opts)
        .unwrap();
    client.install_apk("SER", &tmp_apk, false).unwrap();
    let _ = std::fs::remove_file(&tmp_apk);

    let cmds = srv.join().unwrap();
    assert!(
        cmds[0].starts_with("shell,v2,raw:pm install -r -t -d -g -l '/data/local/tmp/"),
        "expected all flags in pm install, got: {}",
        cmds[0]
    );
    assert!(
        cmds[1].starts_with("shell,v2,raw:pm install '/data/local/tmp/"),
        "expected no -r when keep_data=false, got: {}",
        cmds[1]
    );
}
