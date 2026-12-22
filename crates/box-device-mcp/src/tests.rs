//! Unit tests for the MCP server.

use serde_json::json;
use std::{io, thread};

use box_client::RemoteClient;
use box_proto::ControlMsg;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Mutex;

use crate::input::{META_CTRL_ON, adb_key_command, parse_key_metastate};

mod device_flows;

#[test]
fn mcp_binary_help_is_recognized() {
    assert!(crate::print_help_if_requested(&["--help".to_owned()]));
    assert!(crate::print_help_if_requested(&["-h".to_owned()]));
    assert!(crate::print_help_if_requested(&["help".to_owned()]));
    assert!(!crate::print_help_if_requested(&[]));
    assert!(!crate::print_help_if_requested(&["serve".to_owned()]));
}

use super::*;
use std::net::TcpListener;

#[test]
fn mcp_initialize_and_tools_list() {
    let init_req = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" });
    let init_resp = handle_json_rpc(&init_req).unwrap();
    assert_eq!(init_resp["result"]["serverInfo"]["name"], "box-device-mcp");

    let list_req = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let list_resp = handle_json_rpc(&list_req).unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 30);
    assert!(tools.iter().any(|t| t["name"] == "box_shell"));
    assert!(tools.iter().any(|t| t["name"] == "box_text"));
    assert!(tools.iter().any(|t| t["name"] == "box_ui_find"));
    assert!(tools.iter().any(|t| t["name"] == "box_fs_list"));
    assert!(tools.iter().any(|t| t["name"] == "box_fs_pull"));
}

#[test]
fn t12_01_box_text_schema_and_validation() {
    let list_req = json!({ "jsonrpc": "2.0", "id": 120, "method": "tools/list" });
    let list_resp = handle_json_rpc(&list_req).unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    let box_text = tools.iter().find(|t| t["name"] == "box_text").expect("box_text tool missing");
    assert_eq!(box_text["inputSchema"]["required"], json!(["text"]));

    let missing_req = json!({
        "jsonrpc": "2.0",
        "id": 121,
        "method": "tools/call",
        "params": { "name": "box_text", "arguments": {} }
    });
    let missing_resp = handle_json_rpc(&missing_req).unwrap();
    assert_eq!(missing_resp["result"]["isError"], true);
    assert!(missing_resp["result"]["content"][0]["text"].as_str().unwrap().contains("missing 'text'"));
}

fn read_mock_frame(sock: &mut std::net::TcpStream) -> ControlMsg {
    use std::io::Read;
    let mut hdr = [0u8; 8];
    sock.read_exact(&mut hdr).unwrap();
    let len = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    let mut full = Vec::with_capacity(8 + len);
    full.extend_from_slice(&hdr);
    let mut body = vec![0u8; len];
    sock.read_exact(&mut body).unwrap();
    full.extend_from_slice(&body);
    ControlMsg::decode_frame(&full).unwrap()
}

#[test]
fn t12_02_box_text_dispatch_set_clipboard_utf8() {
    let expected_text = "Mới bắt đầu dùng Creator Studio Bizbox!";
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let msg = read_mock_frame(&mut sock);
        assert_eq!(
            msg,
            ControlMsg::SetClipboard {
                text: expected_text.to_owned(),
                paste: true,
            }
        );
        let pong = ControlMsg::Pong(0).encode_frame().unwrap();
        sock.write_all(&pong).unwrap();
    });

    let mut client = RemoteClient::connect(addr).unwrap();
    send_text_via_remote(&mut client, expected_text, true, false).unwrap();
    srv.join().unwrap();
}

#[test]
fn t12_03_box_text_clear_first_packet_order() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        assert_eq!(
            read_mock_frame(&mut sock),
            ControlMsg::InjectKeyMeta {
                keycode: 29,
                metastate: 0x1000,
            }
        );
        assert_eq!(
            read_mock_frame(&mut sock),
            ControlMsg::InjectKeyFast { keycode: 67 }
        );
        assert_eq!(
            read_mock_frame(&mut sock),
            ControlMsg::SetClipboard {
                text: "hello".to_owned(),
                paste: true,
            }
        );
        let pong = ControlMsg::Pong(0).encode_frame().unwrap();
        sock.write_all(&pong).unwrap();
    });

    let mut client = RemoteClient::connect(addr).unwrap();
    send_text_via_remote(&mut client, "hello", true, true).unwrap();
    srv.join().unwrap();
}

#[test]
fn mcp_unknown_tool_returns_is_error() {
    let req = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": { "name": "nonexistent_tool", "arguments": {} }
    });
    let resp = handle_json_rpc(&req).unwrap();
    assert_eq!(resp["result"]["isError"], true);
}

#[test]
fn t9_01_parse_agent_ui_json_and_tap_fast_mock() {
    let raw = r#"[{"id":"com.instagram.barcelona:id/create","text":"New thread","desc":"Create","clickable":true,"bounds":[843,2087,1025,2241]}]"#;
    let nodes = parse_agent_ui_json(raw).unwrap();
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].bounds.unwrap().center(), (934, 2164));
    assert!(parse_agent_ui_json("[]").unwrap().is_empty());

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        use std::io::Read;
        for expected_tag in [0x08u8, 0x08u8, 0x01u8] {
            let mut hdr = [0u8; 8];
            sock.read_exact(&mut hdr).unwrap();
            let len = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
            let mut body = vec![0u8; len];
            sock.read_exact(&mut body).unwrap();
            assert_eq!(body[0], expected_tag);
        }
        let pong = ControlMsg::Pong(0).encode_frame().unwrap();
        sock.write_all(&pong).unwrap();
    });

    let mut client = RemoteClient::connect(addr).unwrap();
    client.tap_fast(934, 2164).unwrap();
    srv.join().unwrap();
}

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

struct MockDevice {
    port: u16,
    requests: Arc<AtomicUsize>,
    drop_next: Arc<AtomicBool>,
}

fn spawn_mock_device(model: &'static str) -> MockDevice {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(AtomicUsize::new(0));
    let drop_next = Arc::new(AtomicBool::new(false));
    let req_bg = Arc::clone(&requests);
    let drop_bg = Arc::clone(&drop_next);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut sock) = stream else { break };
            let req_c = Arc::clone(&req_bg);
            let drop_c = Arc::clone(&drop_bg);
            thread::spawn(move || {
                while let Ok(msg) = read_mock_frame_opt(&mut sock) {
                    if drop_c.swap(false, Ordering::SeqCst) {
                        break;
                    }
                    match msg {
                        ControlMsg::Ping(seq) => {
                            let _ = sock.write_all(&ControlMsg::Pong(seq).encode_frame().unwrap());
                        }
                        ControlMsg::ExecShell { .. } => {
                            req_c.fetch_add(1, Ordering::SeqCst);
                            let _ = sock.write_all(
                                &ControlMsg::ShellOutput {
                                    output: format!("{model}\n"),
                                }
                                .encode_frame()
                                .unwrap(),
                            );
                        }
                        _ => break,
                    }
                }
            });
        }
    });
    MockDevice {
        port,
        requests,
        drop_next,
    }
}

fn read_mock_frame_opt(sock: &mut std::net::TcpStream) -> io::Result<ControlMsg> {
    use std::io::Read;
    let mut hdr = [0u8; 8];
    sock.read_exact(&mut hdr)?;
    let len = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    let mut full = Vec::with_capacity(8 + len);
    full.extend_from_slice(&hdr);
    let mut body = vec![0u8; len];
    sock.read_exact(&mut body)?;
    full.extend_from_slice(&body);
    ControlMsg::decode_frame(&full).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}")))
}

struct MockAdbState {
    devices: Vec<(String, bool)>, // (serial, online)
    forwards: Vec<(String, u16, String)>, // (serial, local_port, remote)
    discovery_count: usize,
    dev_ports: BTreeMap<String, u16>,
}

fn spawn_mock_adb(state: Arc<Mutex<MockAdbState>>) -> String {
    spawn_mock_adb_at(TcpListener::bind("127.0.0.1:0").unwrap(), state)
}

fn spawn_mock_adb_at(listener: TcpListener, state: Arc<Mutex<MockAdbState>>) -> String {
    let addr = listener.local_addr().unwrap();
    let host = addr.ip();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut sock) = stream else { break };
            let st = Arc::clone(&state);
            thread::spawn(move || {
                use std::io::Read;
                let mut len_buf = [0u8; 4];
                if sock.read_exact(&mut len_buf).is_err() {
                    return;
                }
                let hex_len = usize::from_str_radix(std::str::from_utf8(&len_buf).unwrap(), 16).unwrap();
                let mut cmd_buf = vec![0u8; hex_len];
                if sock.read_exact(&mut cmd_buf).is_err() {
                    return;
                }
                let cmd = String::from_utf8_lossy(&cmd_buf).to_string();
                let write_okay_payload = |s: &mut std::net::TcpStream, payload: &str| {
                    let _ = s.write_all(b"OKAY");
                    let _ = s.write_all(format!("{:04x}{}", payload.len(), payload).as_bytes());
                };
                if cmd == "host:devices-l" {
                    let mut g = st.lock().unwrap();
                    g.discovery_count += 1;
                    let body: String = g
                        .devices
                        .iter()
                        .map(|(ser, on)| {
                            format!("{ser} {} model:Mock\n", if *on { "device" } else { "offline" })
                        })
                        .collect();
                    write_okay_payload(&mut sock, &body);
                } else if cmd == "host:list-forward" {
                    let g = st.lock().unwrap();
                    let body: String = g
                        .forwards
                        .iter()
                        .map(|(ser, lp, rem)| format!("{ser} tcp:{lp} {rem}\n"))
                        .collect();
                    write_okay_payload(&mut sock, &body);
                } else if let Some(rest) = cmd.strip_prefix("host-serial:") {
                    if let Some((ser, sub)) = rest.split_once(":forward:") {
                        let (local, remote) = sub.split_once(';').unwrap();
                        assert_eq!(local, "norebind:tcp:0");
                        let proxy = TcpListener::bind((host, 0)).unwrap();
                        let port = proxy.local_addr().unwrap().port();
                        let mut g = st.lock().unwrap();
                        let target_port = g.dev_ports[ser];
                        g.forwards.push((ser.to_owned(), port, remote.to_owned()));
                        drop(g);
                        thread::spawn(move || {
                            for inc in proxy.incoming() {
                                let Ok(mut incoming) = inc else { break };
                                let Ok(mut outgoing) = std::net::TcpStream::connect(("127.0.0.1", target_port)) else { continue };
                                let mut incoming_write = incoming.try_clone().unwrap();
                                let mut outgoing_read = outgoing.try_clone().unwrap();
                                thread::spawn(move || {
                                    let _ = io::copy(&mut incoming, &mut outgoing);
                                    let _ = outgoing.shutdown(std::net::Shutdown::Write);
                                });
                                thread::spawn(move || {
                                    let _ = io::copy(&mut outgoing_read, &mut incoming_write);
                                    let _ = incoming_write.shutdown(std::net::Shutdown::Write);
                                });
                            }
                        });
                        sock.write_all(b"OKAY").unwrap();
                        write_okay_payload(&mut sock, &port.to_string());
                    } else if let Some((ser, sub)) = rest.split_once(":killforward:") {
                        let lport: u16 = sub.strip_prefix("tcp:").unwrap().parse().unwrap();
                        let mut g = st.lock().unwrap();
                        g.forwards.retain(|(s, p, _)| !(s == ser && *p == lport));
                        let _ = sock.write_all(b"OKAY");
                    }
                }
            });
        }
    });
    addr.to_string()
}

#[test]
fn t14_01_and_t14_05_screenshot_default_native_and_tools_list() {
    let list_req = json!({ "jsonrpc": "2.0", "id": 1405, "method": "tools/list" });
    let list_resp = handle_json_rpc(&list_req).unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 30);
    let box_text = tools.iter().find(|t| t["name"] == "box_text").unwrap();
    assert_eq!(box_text["inputSchema"]["required"], json!(["text"]));
    let box_shot = tools.iter().find(|t| t["name"] == "box_screenshot").unwrap();
    assert_eq!(box_shot["inputSchema"]["properties"]["max_size"]["default"], json!(0));
}

#[test]
fn t14_09_snapshot_refresh_reaches_agent_and_returns_active_package() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let agent = thread::spawn(move || {
        let (mut connection, _) = listener.accept().unwrap();
        assert_eq!(
            read_mock_frame(&mut connection),
            ControlMsg::GetUiSnapshot { refresh: true },
        );
        let mut payload = vec![0, 8];
        payload.extend_from_slice(b"test.app");
        payload.extend_from_slice(&[0, 0]);
        connection.write_all(&ControlMsg::UiSnapshot(payload).encode_frame().unwrap()).unwrap();
    });
    let mut remote = RemoteClient::connect(address).unwrap();
    assert_eq!(remote.get_ui_snapshot(true).unwrap().active_package.as_deref(), Some("test.app"));
    agent.join().unwrap();
}

#[test]
fn t15_01_to_t15_08_validators_and_tool_schemas() {
    // I15-01 key modifiers
    let meta = parse_key_metastate(&json!({ "modifiers": ["ctrl", "shift"] })).unwrap();
    assert_eq!(meta, META_CTRL_ON | 0x0001);
    assert!(parse_key_metastate(&json!({ "modifiers": ["bogus"] })).is_err());

    // I15-03 intent builder & whitelist
    let cmd = build_intent_cmd(&json!({
        "action": "android.intent.action.VIEW",
        "data": "https://www.threads.com/search?q=AI+video",
        "package": "com.instagram.barcelona"
    }))
    .unwrap();
    assert!(cmd.contains("am start -W -a 'android.intent.action.VIEW'"));
    assert!(cmd.contains("'com.instagram.barcelona'"));
    assert!(build_intent_cmd(&json!({ "action": "android.intent.action.DELETE" })).is_err());
    assert!(build_intent_cmd(&json!({ "data": "https://x.com; rm -rf /" })).is_err());

    // I15-04 read-only shell whitelist
    assert!(validate_readonly_shell("dumpsys account").is_ok());
    assert!(validate_readonly_shell("pm list packages -3").is_ok());
    assert!(validate_readonly_shell("wm size").is_ok());
    assert!(validate_readonly_shell("wm size 800x600").is_err());
    assert_eq!(adb_key_command(29, 0x1001).unwrap(), "input keycombination 113 59 29");
    assert_eq!(adb_key_command(29, 0x2).unwrap(), "input keycombination 57 29");
    assert!(adb_key_command(29, 0x100000).is_err());
    assert!(validate_readonly_shell("rm -rf /sdcard/x").is_err());
    assert!(validate_readonly_shell("getprop a | sh").is_err());

    // I15-05 package validation
    assert!(validate_package_name("com.instagram.barcelona").is_ok());
    assert!(validate_package_name("com.foo;id").is_err());

    // I15-07 push path validation
    assert!(validate_push_remote_path("/sdcard/Download/a.png").is_ok());
    assert!(validate_push_remote_path("/data/local/tmp/test.bin").is_ok());
    assert!(validate_push_remote_path("/system/bin/sh").is_err());
    assert!(validate_push_remote_path("/sdcard/../system/x").is_err());
    let typed = build_intent_cmd(&json!({"extras":{"message":"hello world", "count":7,"enabled":true}})).unwrap();
    assert!(typed.contains("--es 'message' 'hello world'"));
    assert!(typed.contains("--ei 'count' 7"));
    assert!(typed.contains("--ez 'enabled' true"));

    // I15-08 tools/list includes all 19 tools
    let list_resp = handle_json_rpc(&json!({ "jsonrpc": "2.0", "id": 1500, "method": "tools/list" })).unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 30);
    for name in [
        "box_long_press",
        "box_shell_ro",
        "box_intent",
        "box_device_force_stop",
        "box_screen",
        "box_fs_push",
        "box_clipboard",
    ] {
        assert!(tools.iter().any(|t| t["name"] == name), "missing tool {name}");
    }
}
