//! Session-pool serial routing tests.

use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;

#[test]
#[ignore]
fn t9_02_and_t10_03_mcp_fast_socket_and_get_frame_on_pixel5() {
    let status_req = json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": { "name": "box_device_status", "arguments": {} }
    });
    let status_resp = handle_json_rpc(&status_req).unwrap();
    assert!(status_resp["result"]["content"][0]["text"].as_str().unwrap().contains("08101FDD4000BP"));

    let ui_req = json!({
        "jsonrpc": "2.0",
        "id": 11,
        "method": "tools/call",
        "params": { "name": "box_ui_snapshot", "arguments": {} }
    });
    let ui_resp = handle_json_rpc(&ui_req).unwrap();
    assert_ne!(ui_resp["result"]["isError"], true);

    let shot_path = "/Users/vongthai/.gemini/antigravity/brain/d8579c4f-0d88-4015-b67f-86b4ac0e40fd/scratch/t10_03_frame.jpg";
    let shot_req = json!({
        "jsonrpc": "2.0",
        "id": 12,
        "method": "tools/call",
        "params": { "name": "box_screenshot", "arguments": { "save_path": shot_path, "max_size": 1080 } }
    });
    let shot_resp = handle_json_rpc(&shot_req).unwrap();
    let txt = shot_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(txt.contains("fast_socket"), "expected fast_socket GetFrame, got: {txt}");
    let bytes = fs::read(shot_path).unwrap();
    assert!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]), "expected valid JPEG header");

    // T11-04: box_fs_list & box_fs_pull
    let ls_req = json!({
        "jsonrpc": "2.0",
        "id": 13,
        "method": "tools/call",
        "params": { "name": "box_fs_list", "arguments": { "path": "/data/local/tmp" } }
    });
    let ls_resp = handle_json_rpc(&ls_req).unwrap();
    assert!(ls_resp["result"]["content"][0]["text"].as_str().unwrap().contains("classes.dex"));

    let pulled_path = "/Users/vongthai/.gemini/antigravity/brain/d8579c4f-0d88-4015-b67f-86b4ac0e40fd/scratch/t11_04_classes.dex";
    let pull_req = json!({
        "jsonrpc": "2.0",
        "id": 14,
        "method": "tools/call",
        "params": { "name": "box_fs_pull", "arguments": { "remote_path": "/data/local/tmp/classes.dex", "save_path": pulled_path } }
    });
    let pull_resp = handle_json_rpc(&pull_req).unwrap();
    assert_ne!(pull_resp["result"]["isError"], true);
    let local_dex = fs::read("../../target/android-shim/classes.dex").unwrap();
    assert_eq!(fs::read(pulled_path).unwrap(), local_dex);
}

#[test]
fn t13_01_alternating_serial_ignores_foreign_forward() {
    let dev_a = spawn_mock_device("Model-A");
    let dev_b = spawn_mock_device("Model-B");
    let mut dev_ports = BTreeMap::new();
    dev_ports.insert("SER_A".to_owned(), dev_a.port);
    dev_ports.insert("SER_B".to_owned(), dev_b.port);
    let state = Arc::new(Mutex::new(MockAdbState {
        devices: vec![("SER_A".to_owned(), true), ("SER_B".to_owned(), true)],
        forwards: vec![("SER_A".to_owned(), 27183, "localabstract:pixel5_remote_ctrl".to_owned())],
        discovery_count: 0,
        dev_ports,
    }));
    let adb_addr = spawn_mock_adb(Arc::clone(&state));
    let mut pool = RemoteSessionPool::default();

    let (ser, model) = pool
        .with_remote(&adb_addr, Some("SER_B"), |r| r.exec_shell("getprop ro.product.model").map_err(|e| format!("{e:?}")))
        .unwrap();
    assert_eq!(ser, "SER_B");
    assert_eq!(model.trim(), "Model-B");
    assert_eq!(dev_a.requests.load(Ordering::SeqCst), 0);
}

#[test]
fn t13_02_cache_hit_skips_adb_discovery_and_switches_a_a_b_a() {
    let dev_a = spawn_mock_device("Model-A");
    let dev_b = spawn_mock_device("Model-B");
    let mut dev_ports = BTreeMap::new();
    dev_ports.insert("SER_A".to_owned(), dev_a.port);
    dev_ports.insert("SER_B".to_owned(), dev_b.port);
    let state = Arc::new(Mutex::new(MockAdbState {
        devices: vec![("SER_A".to_owned(), true), ("SER_B".to_owned(), true)],
        forwards: vec![
            ("SER_A".to_owned(), dev_a.port, "localabstract:pixel5_remote_ctrl".to_owned()),
            ("SER_B".to_owned(), dev_b.port, "localabstract:pixel5_remote_ctrl".to_owned()),
        ],
        discovery_count: 0,
        dev_ports,
    }));
    let adb_addr = spawn_mock_adb(Arc::clone(&state));
    let mut pool = RemoteSessionPool::default();

    // Warm A
    let (_, m1) = pool.with_remote(&adb_addr, Some("SER_A"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    let disc_after_warm_a = state.lock().unwrap().discovery_count;
    // Two cache hits on A -> 0 additional ADB discoveries
    let (_, m2) = pool.with_remote(&adb_addr, Some("SER_A"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    let (_, m3) = pool.with_remote(&adb_addr, Some("SER_A"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    assert_eq!(state.lock().unwrap().discovery_count, disc_after_warm_a);

    // Switch to B, then back to A
    let (_, mb) = pool.with_remote(&adb_addr, Some("SER_B"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    let (_, ma2) = pool.with_remote(&adb_addr, Some("SER_A"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    assert_eq!((m1.trim(), m2.trim(), m3.trim(), mb.trim(), ma2.trim()), ("Model-A", "Model-A", "Model-A", "Model-B", "Model-A"));
}

#[test]
fn t13_03_reconnect_online_and_offline_preserves_other_device() {
    let dev_a = spawn_mock_device("Model-A");
    let dev_b = spawn_mock_device("Model-B");
    let mut dev_ports = BTreeMap::new();
    dev_ports.insert("SER_A".to_owned(), dev_a.port);
    dev_ports.insert("SER_B".to_owned(), dev_b.port);
    let state = Arc::new(Mutex::new(MockAdbState {
        devices: vec![("SER_A".to_owned(), true), ("SER_B".to_owned(), true)],
        forwards: vec![
            ("SER_A".to_owned(), dev_a.port, "localabstract:pixel5_remote_ctrl".to_owned()),
            ("SER_B".to_owned(), dev_b.port, "localabstract:pixel5_remote_ctrl".to_owned()),
        ],
        discovery_count: 0,
        dev_ports,
    }));
    let adb_addr = spawn_mock_adb(Arc::clone(&state));
    let mut pool = RemoteSessionPool::default();

    // Warm A and B
    pool.with_remote(&adb_addr, Some("SER_A"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    pool.with_remote(&adb_addr, Some("SER_B"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();

    // Drop B's cached connection while B is still online -> reconnect succeeds
    dev_b.drop_next.store(true, Ordering::SeqCst);
    let (_, mb) = pool.with_remote(&adb_addr, Some("SER_B"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    assert_eq!(mb.trim(), "Model-B");

    // Drop B's cached connection AND mark B offline -> error names SER_B, A still works
    dev_b.drop_next.store(true, Ordering::SeqCst);
    state.lock().unwrap().devices[1].1 = false;
    let err = pool.with_remote(&adb_addr, Some("SER_B"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap_err();
    assert!(err.contains("SER_B"), "expected error naming SER_B, got: {err}");

    let (_, ma) = pool.with_remote(&adb_addr, Some("SER_A"), |r| r.exec_shell("m").map_err(|e| format!("{e:?}"))).unwrap();
    assert_eq!(ma.trim(), "Model-A");
}

#[test]
fn t16_26_same_serial_uses_the_selected_adb_endpoint_and_cleans_up_there() {
    let serial = "SHARED";
    let first = spawn_mock_device("First endpoint");
    let second = spawn_mock_device("Second endpoint");
    let mock_state = |port| Arc::new(Mutex::new(MockAdbState {
        devices: vec![(serial.to_owned(), true)],
        forwards: Vec::new(),
        discovery_count: 0,
        dev_ports: BTreeMap::from([(serial.to_owned(), port)]),
    }));
    let first_state = mock_state(first.port);
    let second_state = mock_state(second.port);
    let first_addr = spawn_mock_adb(Arc::clone(&first_state));
    // When IPv6 is available, the forwarded listener is also on ::1.
    let second_listener = TcpListener::bind("[::1]:0")
        .unwrap_or_else(|_| TcpListener::bind("127.0.0.1:0").unwrap());
    let second_addr = spawn_mock_adb_at(second_listener, Arc::clone(&second_state));
    let read_model = |remote: &mut RemoteClient| {
        remote.exec_shell("getprop ro.product.model").map_err(|error| format!("{error:?}"))
    };
    let mut pool = RemoteSessionPool::default();

    for (endpoint, selector, expected) in [
        (&first_addr, Some(serial), "First endpoint"),
        (&second_addr, Some(serial), "Second endpoint"),
        (&first_addr, None, "First endpoint"),
        (&second_addr, None, "Second endpoint"),
    ] {
        let (actual_serial, model) = pool.with_remote(endpoint, selector, read_model).unwrap();
        assert_eq!(actual_serial, serial);
        assert_eq!(model.trim(), expected);
    }
    assert_eq!(first_state.lock().unwrap().discovery_count, 1);
    assert_eq!(second_state.lock().unwrap().discovery_count, 1);

    let first_client = box_adb::AdbClient::new(&first_addr).unwrap();
    pool.disconnect(&first_client, serial);
    assert!(first_state.lock().unwrap().forwards.is_empty());
    assert_eq!(second_state.lock().unwrap().forwards.len(), 1);
    drop(pool);
    assert!(second_state.lock().unwrap().forwards.is_empty());
}

#[test]
#[ignore]
fn t13_04_two_devices_alternating_status_on_pixel5_and_zfold3() {
    for (ser, expected_model) in [("08101FDD4000BP", "Pixel 5"), ("RFCRA0MGGGT", "SM-F926B")] {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 1304,
            "method": "tools/call",
            "params": { "name": "box_device_status", "arguments": { "serial": ser } }
        });
        let resp = handle_json_rpc(&req).unwrap();
        let txt = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(txt.contains(expected_model), "expected {expected_model} for {ser}, got: {txt}");
    }
    // Alternate back to Pixel 5
    let req = json!({
        "jsonrpc": "2.0",
        "id": 1305,
        "method": "tools/call",
        "params": { "name": "box_device_status", "arguments": { "serial": "08101FDD4000BP" } }
    });
    let resp = handle_json_rpc(&req).unwrap();
    let txt = resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(txt.contains("Pixel 5"), "expected Pixel 5 on switchback, got: {txt}");
}

#[test]
#[ignore]
fn t14_02_and_t14_04_and_t14_06_live_native_screenshot_and_box_text_on_pixel5() {
    let shot_native = "/Users/vongthai/.gemini/antigravity/brain/d8579c4f-0d88-4015-b67f-86b4ac0e40fd/scratch/t14_02_native.jpg";
    let r_native = handle_json_rpc(&json!({
        "jsonrpc": "2.0", "id": 14021, "method": "tools/call",
        "params": { "name": "box_screenshot", "arguments": { "serial": "08101FDD4000BP", "save_path": shot_native } }
    })).unwrap();
    let info_native: Value = serde_json::from_str(r_native["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(info_native["transport"], "fast_socket");
    assert_eq!(info_native["width"], 1080);
    assert_eq!(info_native["height"], 2340);

    let shot_720 = "/Users/vongthai/.gemini/antigravity/brain/d8579c4f-0d88-4015-b67f-86b4ac0e40fd/scratch/t14_02_720.jpg";
    let r_720 = handle_json_rpc(&json!({
        "jsonrpc": "2.0", "id": 14022, "method": "tools/call",
        "params": { "name": "box_screenshot", "arguments": { "serial": "08101FDD4000BP", "save_path": shot_720, "max_size": 720 } }
    })).unwrap();
    let info_720: Value = serde_json::from_str(r_720["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(info_720["transport"], "fast_socket");
    assert_eq!(info_720["width"], 332);
    assert_eq!(info_720["height"], 720);
}
