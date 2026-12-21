//! On-device E2E tests (run with: cargo test -p box-adb --test device_e2e -- --ignored)

use box_adb::{AdbClient, DeviceState};

#[test]
#[ignore]
fn t1_05_device_detected_on_pixel5() {
    let client = AdbClient::connect_default().unwrap();
    let devices = client.list_devices().unwrap();
    assert!(
        devices
            .iter()
            .any(|d| d.serial == "08101FDD4000BP" && d.state == DeviceState::Device),
        "Pixel 5 not found in {devices:?}"
    );
}

#[test]
#[ignore]
fn t1_06_shell_getprop_redfin() {
    let client = AdbClient::connect_default().unwrap();
    let out = client.shell("08101FDD4000BP", "getprop ro.product.device").unwrap();
    assert_eq!(out.trim(), "redfin");
}

#[test]
#[ignore]
fn t1_07_sync_send_and_stat_on_pixel5() {
    let client = AdbClient::connect_default().unwrap();
    let remote = "/data/local/tmp/adb_proto_test.bin";
    let data = b"pixel5-rust-adb-sync-test\n\x00\xff";
    client
        .sync_send("08101FDD4000BP", remote, 0o644, 1_700_000_000, data)
        .unwrap();
    let stat = client.sync_stat("08101FDD4000BP", remote).unwrap();
    assert!(stat.is_some());
    let (_mode, size, _mtime) = stat.unwrap();
    assert_eq!(size as usize, data.len());
}

#[test]
#[ignore]
fn t1_08_forward_and_killforward_on_pixel5() {
    let client = AdbClient::connect_default().unwrap();
    let serial = "08101FDD4000BP";
    client
        .forward(serial, "tcp:27189", "localabstract:pixel5_remote_test")
        .unwrap();
    client.kill_forward(serial, "tcp:27189").unwrap();
}

#[test]
#[ignore]
fn t1_09_list_apps_finds_threads_on_pixel5() {
    let client = AdbClient::connect_default().unwrap();
    let apps = client.list_apps("08101FDD4000BP").unwrap();
    assert!(
        apps.iter().any(|p| p == "com.instagram.barcelona"),
        "expected Threads package in {apps:?}"
    );
}

#[test]
#[ignore]
fn t11_03_sync_list_and_recv_on_pixel5() {
    let client = AdbClient::connect_default().unwrap();
    let entries = client.sync_list("08101FDD4000BP", "/data/local/tmp").unwrap();
    assert!(
        entries.iter().any(|e| e.name == "classes.dex"),
        "expected classes.dex in {entries:?}"
    );
    let remote_dex = client
        .sync_recv("08101FDD4000BP", "/data/local/tmp/classes.dex")
        .unwrap();
    let local_dex = std::fs::read("../../target/android-shim/classes.dex").unwrap();
    assert_eq!(remote_dex, local_dex);
}
