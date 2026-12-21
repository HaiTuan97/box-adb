//! MCP tool handlers (ui).

use serde_json::{Value, json};

use box_adb::AdbClient;
use box_ui::{By, Rect, dump_ui_via_adb, find_first};

use crate::agent::parse_agent_ui_json;
use crate::session::{pick_serial, with_cached_remote};
use crate::validate::snapshot_nodes;

pub(crate) fn call(name: &str, args: &Value) -> Result<Value, String> {
    let serial_opt = args.get("serial").and_then(Value::as_str);
    match name {
        "box_ui_snapshot" => {
            let refresh = args.get("refresh").and_then(Value::as_bool).unwrap_or(false);
            let snapshot = with_cached_remote(serial_opt, |r| r.get_ui_snapshot(refresh).map_err(|e| format!("{e:?}")));
            let (nodes, active_package, transport, refresh_applied) = match snapshot {
                Ok(snapshot) => (snapshot_nodes(snapshot.nodes), snapshot.active_package, "fast_socket", refresh),
                Err(_) => {
                    match with_cached_remote(serial_opt, |r| r.get_ui_tree_bin().map_err(|e| format!("{e:?}"))) {
                        Ok(nodes) => (snapshot_nodes(nodes), None, "legacy_socket", false),
                        Err(_) => {
                            let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
                            let serial = pick_serial(&client, serial_opt)?;
                            let nodes = dump_ui_via_adb(&client, &serial).map_err(|e| e.to_string())?;
                            let nodes = nodes.into_iter().filter(|n| n.clickable || !n.text.is_empty() || !n.content_desc.is_empty())
                                .map(|n| json!({
                                    "id": n.resource_id, "text": n.text, "desc": n.content_desc, "clickable": n.clickable,
                                    "center": n.bounds.map(Rect::center),
                                })).collect();
                            (nodes, None, "adb", refresh)
                        }
                    }
                }
            };
            Ok(json!({ "nodes": nodes, "active_package": active_package, "transport": transport,
                "refresh_applied": refresh_applied }))
        }
        "box_ui_find" => {
            let query = args.get("query").and_then(Value::as_str).ok_or("missing 'query'")?;
            let nodes = with_cached_remote(serial_opt, |r| {
                let raw = r.find_ui_node(query).map_err(|e| format!("{e:?}"))?;
                parse_agent_ui_json(&raw)
            })?;
            let out: Vec<Value> = nodes
                .into_iter()
                .map(|n| json!({
                    "id": n.resource_id,
                    "text": n.text,
                    "desc": n.content_desc,
                    "clickable": n.clickable,
                    "center": n.bounds.map(|b| b.center()),
                }))
                .collect();
            Ok(json!({ "matches": out }))
        }
        "box_ui_tap" => {
            static TAP_SEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let seed = TAP_SEED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let (tx, ty) = if let (Some(x), Some(y)) = (
                args.get("x").and_then(Value::as_i64),
                args.get("y").and_then(Value::as_i64),
            ) {
                let x = i32::try_from(x).ok().filter(|&v| v >= 0).ok_or("invalid 'x' coordinate")?;
                let y = i32::try_from(y).ok().filter(|&v| v >= 0).ok_or("invalid 'y' coordinate")?;
                (x, y)
            } else {
                let (pred_query, pred) = if let Some(id) = args.get("id_suffix").and_then(Value::as_str) {
                    (id, By::IdSuffix(id))
                } else if let Some(t) = args.get("text_contains").and_then(Value::as_str) {
                    (t, By::TextContains(t))
                } else if let Some(d) = args.get("desc_contains").and_then(Value::as_str) {
                    (d, By::DescContains(d))
                } else {
                    return Err("provide (x,y) or one of id_suffix/text_contains/desc_contains".to_owned());
                };
                let fast_hit = with_cached_remote(serial_opt, |r| {
                    let raw = r.find_ui_node(pred_query).map_err(|e| format!("{e:?}"))?;
                    let nodes = parse_agent_ui_json(&raw)?;
                    if let Some(m) = find_first(&nodes, &pred)
                        && let Some(b) = m.bounds
                    {
                        return Ok(Some(b.jittered_point(seed)));
                    }
                    let all_raw = r.get_ui_tree().map_err(|e| format!("{e:?}"))?;
                    let all_nodes = parse_agent_ui_json(&all_raw)?;
                    Ok(find_first(&all_nodes, &pred).and_then(|n| n.bounds.map(|b| b.jittered_point(seed))))
                });
                match fast_hit {
                    Ok(Some(pt)) => pt,
                    Ok(None) => return Err("element not found".to_owned()),
                    Err(_) => {
                        let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
                        let serial = pick_serial(&client, serial_opt)?;
                        let nodes = dump_ui_via_adb(&client, &serial).map_err(|e| e.to_string())?;
                        let found = find_first(&nodes, &pred).ok_or("element not found")?;
                        found.bounds.ok_or("element has no bounds")?.jittered_point(1)
                    }
                }
            };
            if with_cached_remote(serial_opt, |r| r.tap_fast(tx, ty).map_err(|e| format!("{e:?}"))).is_err() {
                let client = AdbClient::connect_default().map_err(|e| e.to_string())?;
                let serial = pick_serial(&client, serial_opt)?;
                client.shell(&serial, &format!("input tap {tx} {ty}")).map_err(|e| e.to_string())?;
            }
            Ok(json!({ "tapped": [tx, ty] }))
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}
