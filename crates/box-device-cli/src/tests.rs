//! Unit tests for the CLI crate.

use super::*;

use std::collections::BTreeMap;
use std::env;
use std::fs;

use crate::help::subcommand_help;
use crate::target::parse_wlan_ip;
use box_adb::load_aliases_checked;


#[cfg(test)]
fn version() -> String {
    format!("box-device-cli {}", env!("CARGO_PKG_VERSION"))
}


#[test]
fn version_and_usage_are_available_without_adb() {
    assert!(run(&["--version".to_owned()]).is_ok());
    assert!(run(&["-h".to_owned()]).is_ok());
    assert!(version().starts_with("box-device-cli "));
    assert!(usage().contains("dump-ui"));
}

#[test]
fn issue_transport_flag_rejects_unknown_backend() {
    let err = run_with_prog(
        "box-device-cli",
        &[
            "--transport".to_owned(),
            "carrier-pigeon".to_owned(),
            "devices".to_owned(),
        ],
    )
    .unwrap_err();
    assert!(err.contains("carrier-pigeon"), "got {err}");
}

#[test]
fn parse_wlan_ip_extracts_ipv4() {
    let sample = "26: wlan0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500\n    inet 192.168.1.5/24 brd 192.168.1.255 scope global wlan0\n";
    assert_eq!(parse_wlan_ip(sample).as_deref(), Some("192.168.1.5"));
    assert_eq!(parse_wlan_ip("no inet here"), None);
}

#[test]
fn alias_roundtrip_and_resolution() {
    let mut dir = env::temp_dir();
    dir.push("box_cli_alias_test.conf");
    let mut map = BTreeMap::new();
    map.insert("pixel5-work".to_owned(), "08101FDD4000BP".to_owned());
    save_aliases(&dir, &map).unwrap();
    let loaded = load_aliases_checked(&dir).unwrap();
    assert_eq!(loaded.get("pixel5-work").map(String::as_str), Some("08101FDD4000BP"));
    let _ = fs::remove_file(&dir);
}

#[test]
fn issue_shell_and_type_dash_h_not_hijacked_by_subcommand_help() {
    // Target a nonexistent serial so real execution returns Err(...) even when a phone is connected.
    let res_shell = run_with_prog(
        "box-adb device",
        &[
            "-s".to_owned(),
            "__nonexistent_serial__".to_owned(),
            "shell".to_owned(),
            "df".to_owned(),
            "-h".to_owned(),
        ],
    );
    assert!(
        res_shell.is_err(),
        "box-adb device shell df -h must NOT be hijacked by local subcommand_help"
    );

    let res_type = run_with_prog(
        "box-adb device",
        &[
            "-s".to_owned(),
            "__nonexistent_serial__".to_owned(),
            "type".to_owned(),
            "-h".to_owned(),
        ],
    );
    assert!(
        res_type.is_err(),
        "box-adb device type -h must NOT be hijacked by local subcommand_help"
    );
}

#[test]
fn issue_stop_and_screencap_aliases_have_subcommand_help() {
    assert!(
        subcommand_help("box-adb device", "stop").is_some(),
        "stop alias should have subcommand help"
    );
    assert!(
        subcommand_help("box-adb device", "screencap").is_some(),
        "screencap alias should have subcommand help"
    );
}

#[test]
fn issue_shell_forward_reverse_help_matches_implementation() {
    let shell_help = subcommand_help("box-adb device", "shell").unwrap();
    assert!(
        !shell_help.contains("shell <command> [serial_or_alias]"),
        "shell --help must not falsely document trailing [serial_or_alias], got: {shell_help}"
    );
    assert!(
        shell_help.contains("-s") && shell_help.contains("<command"),
        "shell --help should document -s before shell and <command...>, got: {shell_help}"
    );

    let fwd_help = subcommand_help("box-adb device", "forward").unwrap();
    assert!(
        fwd_help.contains("--list") && fwd_help.contains("--remove"),
        "forward --help should document --list and --remove, got: {fwd_help}"
    );

    let rev_help = subcommand_help("box-adb device", "reverse").unwrap();
    assert!(
        rev_help.contains("--list") && rev_help.contains("--remove"),
        "reverse --help should document --list and --remove, got: {rev_help}"
    );
}

#[test]
fn issue_usage_lists_long_serial_and_no_hardcoded_legacy_prog_in_errors() {
    assert!(
        usage().contains("--serial"),
        "usage() should document --serial alongside -s"
    );

    for args in [
        vec!["pair".to_owned()],
        vec!["connect".to_owned()],
        vec!["force-stop".to_owned()],
    ] {
        let err = run_with_prog("box-adb device", &args).unwrap_err();
        assert!(
            !err.contains("box-device-cli"),
            "error for {args:?} should use prog name instead of hardcoded 'box-device-cli': {err}"
        );
    }
}

#[test]
fn issue_device_supports_serial_equals_flag() {
    let res = run_with_prog(
        "box-adb device",
        &["--serial=pixel5".to_owned(), "--help".to_owned()],
    );
    assert!(
        res.is_ok(),
        "box-adb device --serial=pixel5 --help should be accepted, got: {res:?}"
    );
}

#[test]
fn issue_upgrade_agent_respects_global_dash_s() {
    let err = run_with_prog(
        "box-adb device",
        &["-s".to_owned(), "pixel5".to_owned(), "upgrade-agent".to_owned()],
    )
    .unwrap_err();
    assert!(
        !err.starts_with("usage:"),
        "box-adb device -s pixel5 upgrade-agent should accept -s without usage error, got: {err}"
    );
}

#[test]
fn issue_install_uninstall_logcat_accept_standard_adb_flags() {
    let tmp_apk = env::temp_dir().join("box_cli_dummy_test.apk");
    let _ = fs::write(&tmp_apk, b"PK\x03\x04");

    let install_err = run_with_prog(
        "box-adb device",
        &[
            "-s".to_owned(),
            "__nonexistent_serial__".to_owned(),
            "install".to_owned(),
            "-r".to_owned(),
            tmp_apk.display().to_string(),
        ],
    )
    .unwrap_err();
    let _ = fs::remove_file(&tmp_apk);
    assert!(
        !install_err.contains("APK not found: -r") && !install_err.starts_with("usage:"),
        "install -r <apk> should not treat -r as APK path, got: {install_err}"
    );

    let uninstall_err = run_with_prog(
        "box-adb device",
        &[
            "-s".to_owned(),
            "__nonexistent_serial__".to_owned(),
            "uninstall".to_owned(),
            "-k".to_owned(),
            "com.example.app".to_owned(),
            "--yes".to_owned(),
        ],
    )
    .unwrap_err();
    assert!(
        !uninstall_err.contains("invalid package") && !uninstall_err.starts_with("usage:"),
        "uninstall -k <pkg> --yes should not treat -k as package name, got: {uninstall_err}"
    );

    let logcat_d_err = run_with_prog(
        "box-adb device",
        &[
            "-s".to_owned(),
            "__nonexistent_serial__".to_owned(),
            "logcat".to_owned(),
            "-d".to_owned(),
        ],
    )
    .unwrap_err();
    assert!(
        !logcat_d_err.contains("logcat flags are not allowed"),
        "logcat -d should be accepted as standard adb flag, got: {logcat_d_err}"
    );

    let logcat_t_err = run_with_prog(
        "box-adb device",
        &[
            "-s".to_owned(),
            "__nonexistent_serial__".to_owned(),
            "logcat".to_owned(),
            "-t".to_owned(),
            "20".to_owned(),
        ],
    )
    .unwrap_err();
    assert!(
        !logcat_t_err.contains("logcat flags are not allowed") && !logcat_t_err.starts_with("usage:"),
        "logcat -t 20 should be accepted as alias for --lines 20, got: {logcat_t_err}"
    );
}
