//! CLI argument and shortcut tests.

use super::*;

use crate::args::parse_args_from;
use crate::input::{META_CTRL_ON, META_SHIFT_ON, compute_key_metastate};

#[test]
fn issue_scrcpy_unknown_flag_values_do_not_hijack_serial() {
    let with_bitrate = vec!["-b".to_owned(), "4M".to_owned()];
    assert_ne!(
        parse_args_from(&with_bitrate).unwrap().serial.as_deref(),
        Some("4M"),
        "-b 4M must not treat '4M' as device serial"
    );

    let with_fps = vec!["--max-fps".to_owned(), "30".to_owned()];
    assert_ne!(
        parse_args_from(&with_fps).unwrap().serial.as_deref(),
        Some("30"),
        "--max-fps 30 must not treat '30' as device serial"
    );

    let with_title = vec!["--window-title".to_owned(), "MyPhone".to_owned()];
    assert_ne!(
        parse_args_from(&with_title).unwrap().serial.as_deref(),
        Some("MyPhone"),
        "--window-title MyPhone must not treat 'MyPhone' as device serial"
    );
}

#[test]
fn issue_scrcpy_attached_short_flags_and_audio_playback_semantics() {
    let attached = vec!["-m1024".to_owned(), "-spixel5".to_owned()];
    let parsed = parse_args_from(&attached).unwrap();
    assert_eq!(parsed.max_size, 1024, "-m1024 should parse max_size=1024");
    assert_eq!(
        parsed.serial.as_deref(),
        Some("pixel5"),
        "-spixel5 should parse serial='pixel5'"
    );

    let no_audio_pb = vec!["--no-audio-playback".to_owned()];
    assert!(
        parse_args_from(&no_audio_pb).unwrap().no_audio,
        "--no-audio-playback should disable audio playback"
    );

    let no_playback = vec!["--no-playback".to_owned()];
    assert!(
        !parse_args_from(&no_playback).unwrap().no_audio,
        "--no-playback must not be conflated with --no-audio"
    );
}

#[test]
fn pkg2_parse_args_rejects_unknown_flags_missing_values_and_invalid_numbers() {
    assert!(
        parse_args_from(&["--unknown-flag".to_owned(), "bar".to_owned()]).is_err(),
        "unknown flags must return Err instead of letting values hijack serial"
    );
    assert!(
        parse_args_from(&["--serial".to_owned()]).is_err(),
        "missing value for --serial must return Err"
    );
    assert!(
        parse_args_from(&["--max-size".to_owned(), "abc".to_owned()]).is_err(),
        "non-numeric --max-size must return Err"
    );
    assert!(
        parse_args_from(&["-mabc".to_owned()]).is_err(),
        "non-numeric -mabc must return Err"
    );
    assert!(
        parse_args_from(&["--max-fps=xyz".to_owned()]).is_err(),
        "non-numeric --max-fps=xyz must return Err"
    );
}

#[test]
fn pkg2_parse_args_accepts_known_unsupported_scrcpy_equals_flags() {
    let args = vec![
        "--video-bit-rate=8M".to_owned(),
        "--tcpip=192.168.1.5".to_owned(),
        "--port=27183".to_owned(),
        "pixel5".to_owned(),
    ];
    let parsed = parse_args_from(&args).unwrap();
    assert_eq!(parsed.serial.as_deref(), Some("pixel5"));
}

#[test]
fn pkg2_modifier_metastate_combines_ctrl_and_shift_bits() {
    assert_eq!(compute_key_metastate(false, false), 0);
    assert_eq!(compute_key_metastate(false, true), META_SHIFT_ON);
    assert_eq!(compute_key_metastate(true, false), META_CTRL_ON);
    assert_eq!(compute_key_metastate(true, true), META_CTRL_ON | META_SHIFT_ON);
}

#[test]
fn pkg2_cmd_q_and_cmd_w_trigger_clean_window_exit() {
    use minifb::Key;
    assert!(is_window_close_shortcut(true, Key::Q));
    assert!(is_window_close_shortcut(true, Key::W));
    assert!(!is_window_close_shortcut(false, Key::Q));
    assert!(!is_window_close_shortcut(true, Key::C));
}

#[test]
fn pkg2_key_repeat_allowed_for_typing_but_not_shortcuts() {
    assert!(should_repeat_key(false, false, false));
    assert!(should_repeat_key(false, false, true)); // Shift+key typing repeats
    assert!(!should_repeat_key(true, false, false)); // Option shortcut does not repeat
    assert!(!should_repeat_key(false, true, false)); // Cmd/Ctrl shortcut does not repeat
}

#[test]
fn issue_scrcpy_escape_punctuation_and_delete_keycodes() {
    use minifb::Key;
    assert_eq!(
        map_minifb_key(Key::Escape),
        Some(111),
        "Escape should map to KEYCODE_ESCAPE (111) instead of closing window"
    );
    assert_eq!(map_minifb_key(Key::Period), Some(56));
    assert_eq!(map_minifb_key(Key::Comma), Some(55));
    assert_eq!(map_minifb_key(Key::Minus), Some(69));
    assert_eq!(map_minifb_key(Key::Equal), Some(70));
    assert_eq!(map_minifb_key(Key::Slash), Some(76));
    assert_eq!(map_minifb_key(Key::Delete), Some(112));
}

#[test]
fn issue_scrcpy_power_and_collapse_notifications_shortcuts() {
    assert!(
        match_shortcut(true, false, 'p').is_some(),
        "MOD+p should trigger Power key shortcut"
    );
    assert!(
        match_shortcut(true, true, 'n').is_some(),
        "MOD+Shift+n should collapse notifications"
    );
}
