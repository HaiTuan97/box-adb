//! Unit tests for the recorder.

use super::*;
use serde_json::json;

use std::env;
use std::fs;
use std::path::PathBuf;

use box_ui::UiNode;

use crate::record::state::resolve_setting;

use box_ui::Rect;

fn node(id: &str, text: &str, desc: &str, clickable: bool, bounds: [i32; 4]) -> UiNode {
    UiNode {
        resource_id: id.to_owned(),
        text: text.to_owned(),
        content_desc: desc.to_owned(),
        class_name: String::new(),
        clickable,
        enabled: true,
        bounds: Some(Rect {
            left: bounds[0],
            top: bounds[1],
            right: bounds[2],
            bottom: bounds[3],
        }),
    }
}

#[test]
fn resolve_setting_prefers_env_and_supports_off() {
    assert_eq!(resolve_setting(None, None), None);
    assert_eq!(resolve_setting(Some("0"), Some("/tmp/x.jsonl")), None);
    assert_eq!(
        resolve_setting(None, Some("/tmp/x.jsonl\n")),
        Some(PathBuf::from("/tmp/x.jsonl"))
    );
    assert_eq!(
        resolve_setting(Some("/tmp/custom.jsonl"), Some("/tmp/x.jsonl")),
        Some(PathBuf::from("/tmp/custom.jsonl"))
    );
    assert_eq!(resolve_setting(Some("1"), None), Some(default_record_path()));
}

#[test]
fn action_step_roundtrip_keeps_unicode_and_target() {
    let target = UiTarget {
        id: "new_thread_screen_composer".to_owned(),
        text: "Vẫn hơi choáng 😅\n\nĐọc cây UI".to_owned(),
        desc: String::new(),
        bounds: [0, 300, 1080, 520],
    };
    let object = json!({
        "v": 1,
        "ts": 1_700_000_000_000u64,
        "ms": 3.82,
        "argv": ["-s", "pixel5", "tap", "540", "433"],
        "ok": true,
        "target": target.to_json(),
    });
    let step = ActionStep::parse(&object.to_string()).unwrap();
    assert_eq!(step.argv, vec!["-s", "pixel5", "tap", "540", "433"]);
    assert_eq!(step.target, Some(target));
    assert_eq!(step.ok, Some(true));
    assert_eq!(step.ms, 3.82);
}

#[test]
fn action_step_rejects_missing_argv() {
    assert!(ActionStep::parse("{\"ms\":1}").is_err());
    assert!(ActionStep::parse("not json").is_err());
}

#[test]
fn target_at_picks_smallest_then_clickable_node() {
    let nodes = vec![
        node("root", "", "", false, [0, 0, 1080, 2340]),
        node("card", "Card", "", false, [100, 100, 900, 500]),
        node("button", "Post", "Post button", true, [800, 400, 900, 500]),
    ];
    let target = target_at(&nodes, 850, 450).unwrap();
    assert_eq!(target.id, "button");
    assert_eq!(target.bounds, [800, 400, 900, 500]);
    assert!(target_at(&nodes, 2000, 2000).is_none());
}

#[test]
fn find_target_prefers_id_then_desc_then_text() {
    let target = UiTarget {
        id: "composer".to_owned(),
        text: "What's new?".to_owned(),
        desc: "compose".to_owned(),
        bounds: [0, 0, 1, 1],
    };
    let by_id = vec![node("composer", "", "", true, [10, 20, 110, 220])];
    assert_eq!(find_target(&by_id, &target), Some((60, 120)));

    let by_desc = vec![node("renamed", "", "compose", true, [0, 0, 10, 10])];
    assert_eq!(find_target(&by_desc, &target), Some((5, 5)));

    let by_text = vec![node("renamed", "What's new?", "", true, [0, 0, 20, 20])];
    assert_eq!(find_target(&by_text, &target), Some((10, 10)));

    assert_eq!(find_target(&[], &target), None);
}

#[test]
fn rewrite_pointer_replaces_tap_and_long_press() {
    let mut tap = vec!["-s".to_owned(), "pixel5".to_owned(), "tap".to_owned(), "1".to_owned(), "2".to_owned()];
    assert!(rewrite_pointer(&mut tap, 30, 40));
    assert_eq!(&tap[3..], ["30", "40"]);

    let mut press = vec!["long-press".to_owned(), "1".to_owned(), "2".to_owned(), "600".to_owned()];
    assert!(rewrite_pointer(&mut press, 7, 8));
    assert_eq!(&press[1..3], ["7", "8"]);
    assert_eq!(press[3], "600");

    let mut other = vec!["dump-ui".to_owned()];
    assert!(!rewrite_pointer(&mut other, 1, 1));
}

#[test]
fn explicit_target_handles_all_global_flag_forms() {
    let owned = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(explicit_target(&owned("-s pixel5 tap 1 2")).as_deref(), Some("pixel5"));
    assert_eq!(explicit_target(&owned("--serial zfold3 tap 1 2")).as_deref(), Some("zfold3"));
    assert_eq!(explicit_target(&owned("--serial=pixel5 tap 1 2")).as_deref(), Some("pixel5"));
    assert_eq!(explicit_target(&owned("-s08101FDD4000BP tap 1 2")).as_deref(), Some("08101FDD4000BP"));
    assert_eq!(explicit_target(&owned("tap 1 2")), None);
}

#[test]
fn parse_replay_options_mixes_path_and_flags() {
    let args: Vec<String> = "run.jsonl --exact --dry-run --from 2 --to 5 --delay 100 --json"
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let (path, options) = parse_replay_options(&args).unwrap();
    assert_eq!(path, Some(PathBuf::from("run.jsonl")));
    assert!(!options.semantic);
    assert!(options.dry_run);
    assert!(options.json);
    assert_eq!(options.from, 2);
    assert_eq!(options.to, Some(5));
    assert_eq!(options.delay_ms, 100);

    assert!(parse_replay_options(&["--from".to_owned(), "0".to_owned()]).is_err());
    assert!(parse_replay_options(&["--wat".to_owned()]).is_err());
}

#[test]
fn find_target_does_not_confuse_shared_container_ids() {
    let target = UiTarget {
        id: "android:id/title".to_owned(),
        text: "Network & internet".to_owned(),
        desc: String::new(),
        bounds: [0, 0, 1, 1],
    };
    let nodes = vec![
        node("android:id/title", "Wi-Fi", "", false, [0, 0, 100, 50]),
        node("android:id/title", "Network & internet", "", false, [0, 100, 300, 150]),
        node("android:id/title", "Battery", "", false, [0, 200, 100, 250]),
    ];
    assert_eq!(find_target(&nodes, &target), Some((150, 125)));

    let bare = UiTarget {
        id: "android:id/title".to_owned(),
        text: String::new(),
        desc: String::new(),
        bounds: [0, 0, 1, 1],
    };
    assert_eq!(find_target(&nodes, &bare), None);
}

#[test]
fn load_steps_skips_blank_lines_and_reports_line_numbers() {
    let mut path = env::temp_dir();
    path.push(format!("box_record_test_{}.jsonl", std::process::id()));
    fs::write(
        &path,
        "{\"argv\":[\"status\"]}\n\n{\"argv\":[\"-s\",\"pixel5\",\"tap\",\"1\",\"2\"],\"ms\":1.2}\n",
    )
    .unwrap();
    let steps = load_steps(&path).unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[1].argv[2], "tap");

    fs::write(&path, "{\"argv\":[\"ok\"]}\nnot-json\n").unwrap();
    let err = load_steps(&path).unwrap_err();
    assert!(err.contains(":2:"), "expected line number in error, got {err}");
    let _ = fs::remove_file(&path);
}
