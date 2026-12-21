//! UI tree helpers: binary nodes to UiNode and fast/adb fallback.

use box_adb::AdbClient;
use box_client::RemoteClient;
use box_ui::{Rect, UiNode, dump_ui_via_adb};

use crate::agent::connect_remote;
use crate::record;

fn to_ui_nodes(nodes: Vec<box_proto::UiNodeBin>) -> Vec<UiNode> {
    nodes
        .into_iter()
        .map(|n| UiNode {
            resource_id: n.id,
            text: n.text,
            content_desc: n.desc,
            class_name: String::new(),
            clickable: n.clickable,
            enabled: true,
            bounds: Some(Rect {
                left: n.bounds[0],
                top: n.bounds[1],
                right: n.bounds[2],
                bottom: n.bounds[3],
            }),
        })
        .collect()
}

pub(crate) fn fast_or_adb_ui_nodes(
    adb: &AdbClient,
    serial: &str,
    refresh: bool,
) -> Result<Vec<UiNode>, String> {
    if let Ok((mut remote, _lease)) = connect_remote(adb, serial) {
        let bin_nodes = remote
            .get_ui_snapshot(refresh)
            .map(|snap| snap.nodes)
            .or_else(|_| remote.get_ui_tree_bin());
        if let Ok(nodes) = bin_nodes {
            return Ok(to_ui_nodes(nodes));
        }
    }
    dump_ui_via_adb(adb, serial).map_err(|e| e.to_string())
}


pub(crate) fn note_pointer_target(adb: &AdbClient, serial: &str, x: i32, y: i32) {
    if !record::is_active() {
        return;
    }
    if let Ok(nodes) = fast_or_adb_ui_nodes(adb, serial, false)
        && let Some(target) = record::target_at(&nodes, x, y)
    {
        record::note_target(target);
    }
}

/// Same as [`note_pointer_target`], but reuses an already-open agent socket.
pub(crate) fn note_pointer_target_on(remote: &mut RemoteClient, x: i32, y: i32) {
    if !record::is_active() {
        return;
    }
    let nodes = remote
        .get_ui_snapshot(false)
        .map(|snap| to_ui_nodes(snap.nodes))
        .or_else(|_| remote.get_ui_tree_bin().map(to_ui_nodes));
    if let Ok(nodes) = nodes
        && let Some(target) = record::target_at(&nodes, x, y)
    {
        record::note_target(target);
    }
}

/// A node returned by the on-device `findUiNodeJson` search (live tree).
#[derive(Debug, PartialEq)]
pub(crate) struct FoundNode {
    pub id: String,
    pub text: String,
    pub desc: String,
    pub clickable: bool,
    pub bounds: Rect,
}

pub(crate) fn parse_found_node(raw: &str) -> Option<FoundNode> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let node = value.as_array()?.first()?;
    let bounds = node.get("bounds")?.as_array()?;
    if bounds.len() != 4 {
        return None;
    }
    let mut values = [0i32; 4];
    for (slot, raw) in values.iter_mut().zip(bounds) {
        *slot = raw.as_i64()?.try_into().ok()?;
    }
    Some(FoundNode {
        id: node.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_owned(),
        text: node.get("text").and_then(|v| v.as_str()).unwrap_or_default().to_owned(),
        desc: node.get("desc").and_then(|v| v.as_str()).unwrap_or_default().to_owned(),
        clickable: node.get("clickable").and_then(|v| v.as_bool()).unwrap_or(false),
        bounds: Rect {
            left: values[0],
            top: values[1],
            right: values[2],
            bottom: values[3],
        },
    })
}

pub(crate) fn found_label(node: &FoundNode) -> String {
    for (key, value) in [("text", &node.text), ("desc", &node.desc), ("id", &node.id)] {
        if !value.is_empty() {
            return format!("{key}={value:?}");
        }
    }
    "-".to_owned()
}

/// Search the live accessibility tree on-device (no cached snapshot).
pub(crate) fn find_node_fast(
    remote: &mut RemoteClient,
    query: &str,
) -> Result<Option<FoundNode>, String> {
    let raw = remote.find_ui_node(query).map_err(|e| format!("{e:?}"))?;
    Ok(parse_found_node(&raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_live_found_node_json() {
        let raw = r#"[{"id":"com.instagram.barcelona:id/row","text":"AI phim","desc":"","clickable":true,"bounds":[10,20,110,220]}]"#;
        let node = parse_found_node(raw).unwrap();
        assert_eq!(node.text, "AI phim");
        assert!(node.clickable);
        assert_eq!(node.bounds.center(), (60, 120));
        assert!(parse_found_node("[]").is_none());
        assert!(parse_found_node("not json").is_none());
    }
}
