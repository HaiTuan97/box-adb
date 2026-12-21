//! Matching UI nodes to recorded targets and rewriting pointer argv.

use box_ui::{Rect, UiNode};

use crate::record::ui_target::UiTarget;

pub fn target_at(nodes: &[UiNode], x: i32, y: i32) -> Option<UiTarget> {
    let mut best: Option<(&UiNode, Rect, (i64, u8))> = None;
    for node in nodes {
        let Some(bounds) = node.bounds else {
            continue;
        };
        if x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom {
            continue;
        }
        let area = i64::from((bounds.right - bounds.left).max(0))
            * i64::from((bounds.bottom - bounds.top).max(0));
        let rank = (area, if node.clickable { 0 } else { 1 });
        if best.as_ref().is_none_or(|(_, _, best_rank)| rank < *best_rank) {
            best = Some((node, bounds, rank));
        }
    }
    best.map(|(node, bounds, _)| UiTarget {
        id: node.resource_id.clone(),
        text: node.text.clone(),
        desc: node.content_desc.clone(),
        bounds: [bounds.left, bounds.top, bounds.right, bounds.bottom],
    })
}

/// Find a recorded target again in a fresh UI tree. Composite identity
/// (id + text/desc) is preferred over a bare id, because container ids such as
/// `android:id/title` are shared by every row on a screen.
pub fn find_target(nodes: &[UiNode], target: &UiTarget) -> Option<(i32, i32)> {
    let area = |bounds: &Rect| {
        i64::from((bounds.right - bounds.left).max(0)) * i64::from((bounds.bottom - bounds.top).max(0))
    };
    let usable = || {
        nodes
            .iter()
            .filter(|node| node.bounds.is_some_and(|b| b.right > b.left && b.bottom > b.top))
    };
    let matchers: [fn(&UiNode, &UiTarget) -> bool; 5] = [
        |node, target| {
            !target.id.is_empty() && !target.text.is_empty()
                && node.resource_id == target.id && node.text == target.text
        },
        |node, target| {
            !target.id.is_empty() && !target.desc.is_empty()
                && node.resource_id == target.id && node.content_desc == target.desc
        },
        |node, target| !target.desc.is_empty() && node.content_desc == target.desc,
        |node, target| !target.text.is_empty() && node.text == target.text,
        |node, target| !target.id.is_empty() && node.resource_id == target.id,
    ];
    for (index, matches) in matchers.iter().enumerate() {
        let found: Vec<&UiNode> = usable().filter(|node| matches(node, target)).collect();
        let bounds = match found.as_slice() {
            [] => None,
            [node] => node.bounds,
            // A shared id alone is ambiguous: prefer coordinates over a wrong tap.
            _ if index == 4 => None,
            _ => found
                .iter()
                .filter_map(|node| node.bounds)
                .min_by_key(|bounds| area(bounds)),
        };
        if let Some(bounds) = bounds {
            return Some(bounds.center());
        }
    }
    None
}

/// Replace the coordinates of a recorded `tap`/`long-press` step.
pub fn rewrite_pointer(argv: &mut [String], x: i32, y: i32) -> bool {
    let Some(index) = argv
        .iter()
        .position(|arg| matches!(arg.as_str(), "tap" | "long-press"))
    else {
        return false;
    };
    if argv.len() <= index + 2 {
        return false;
    }
    argv[index + 1] = x.to_string();
    argv[index + 2] = y.to_string();
    true
}

/// Leading `-s <target>` / `--serial=<target>` value of a recorded step.
pub fn explicit_target(argv: &[String]) -> Option<String> {
    let mut index = 0;
    while index < argv.len() {
        let arg = argv[index].as_str();
        match arg {
            "-s" | "--serial" => return argv.get(index + 1).cloned(),
            _ if arg.starts_with("--serial=") => return Some(arg["--serial=".len()..].to_owned()),
            _ if arg.starts_with("-s") && arg.len() > 2 => return Some(arg[2..].to_owned()),
            _ if arg.starts_with('-') => index += 1,
            _ => break,
        }
    }
    None
}
