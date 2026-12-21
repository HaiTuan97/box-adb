use super::*;

#[test]
fn tier1_decoder_trait_contract_configures_sps_pps_and_decodes_argb() {
    let mut dec = MockSwDecoder {
        configured: false,
        width: 720,
        height: 1280,
    };
    assert_eq!(dec.backend(), DecoderBackend::OpenH264Cpu);

    // Must reject decode before SPS/PPS configuration.
    assert!(dec.decode(b"\x00\x00\x00\x01\x65frame").is_err());

    // Must reject malformed SPS/PPS without Annex-B start code.
    assert!(dec.configure(b"bad-header").is_err());

    // Valid SPS/PPS then IDR frame produces 0x00RRGGBB buffer with exact w*h length.
    dec.configure(b"\x00\x00\x00\x01\x67sps\x00\x00\x00\x01\x68pps")
        .unwrap();
    let surface = dec.decode(b"\x00\x00\x00\x01\x65idr").unwrap().unwrap();
    match surface {
        FrameSurface::CpuArgb {
            width,
            height,
            pixels,
        } => {
            assert_eq!((width, height), (720, 1280));
            assert_eq!(pixels.len(), 720 * 1280);
            assert_eq!(pixels[0] >> 24, 0, "top byte must be 0x00 for minifb");
        }
        _ => panic!("expected CpuArgb surface from OpenH264Cpu"),
    }
}

#[test]
fn tier1_yuv420_and_rgb8_packing_matches_minifb_0x00rrggbb() {
    // RGB8 -> 0x00RRGGBB (exact openh264 write_rgb8 bridge).
    let rgb = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0];
    let packed = rgb8_to_argb32(&rgb);
    assert_eq!(
        packed,
        vec![0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0x00FF_FFFF, 0x0000_0000]
    );

    // YUV420p -> 0x00RRGGBB (pure black Y=0,U=128,V=128 and pure white Y=255,U=128,V=128).
    let y_black = vec![0u8; 4];
    let uv_neutral = vec![128u8; 1];
    assert_eq!(
        yuv420p_to_argb32(&y_black, &uv_neutral, &uv_neutral, 2, 2),
        vec![0x0000_0000; 4]
    );

    let y_white = vec![255u8; 4];
    assert_eq!(
        yuv420p_to_argb32(&y_white, &uv_neutral, &uv_neutral, 2, 2),
        vec![0x00FF_FFFF; 4]
    );
}

#[test]
fn tier1_cross_platform_modifier_mapping_macos_vs_win_linux() {
    // macOS: Option = device shortcuts, Cmd = app/clipboard, Cmd+Q/W = close window.
    assert_eq!(
        classify_shortcut_role(HostOs::MacOs, true, false, false, "o"),
        ModifierRole::DeviceShortcut
    );
    assert_eq!(
        classify_shortcut_role(HostOs::MacOs, false, true, false, "c"),
        ModifierRole::AppClipboardOrCtrl
    );
    assert_eq!(
        classify_shortcut_role(HostOs::MacOs, false, true, false, "q"),
        ModifierRole::WindowClose
    );

    // Windows & Linux: Alt = device shortcuts, Ctrl = app/clipboard, Alt+F4 = close window.
    for os in [HostOs::Windows, HostOs::Linux] {
        assert_eq!(
            classify_shortcut_role(os, true, false, false, "o"),
            ModifierRole::DeviceShortcut
        );
        assert_eq!(
            classify_shortcut_role(os, false, false, true, "c"),
            ModifierRole::AppClipboardOrCtrl
        );
        assert_eq!(
            classify_shortcut_role(os, true, false, false, "f4"),
            ModifierRole::WindowClose
        );
        // Ctrl+S must go to Android app, never hijack as AppSwitch.
        assert_eq!(
            classify_shortcut_role(os, false, false, true, "s"),
            ModifierRole::AppClipboardOrCtrl
        );
    }
}

#[test]
fn tier1_host_clipboard_adapter_contract_prevents_echo_loop() {
    // Simulates OS-agnostic clipboard backend (arboard) + sequence loop guard.
    struct MockHostClipboard {
        text: Mutex<String>,
        last_applied_seq: AtomicU64,
    }
    impl MockHostClipboard {
        fn apply_from_device(&self, seq: u64, content: &str) -> bool {
            let prev = self.last_applied_seq.swap(seq, Ordering::AcqRel);
            if prev == seq {
                return false;
            }
            *self.text.lock().unwrap() = content.to_owned();
            true
        }
    }

    let cb = MockHostClipboard {
        text: Mutex::new(String::new()),
        last_applied_seq: AtomicU64::new(0),
    };
    assert!(cb.apply_from_device(1, "Xin chào Windows & Linux"));
    assert!(!cb.apply_from_device(1, "Xin chào Windows & Linux"));
    assert_eq!(*cb.text.lock().unwrap(), "Xin chào Windows & Linux");
    assert!(cb.apply_from_device(2, "Updated"));
    assert_eq!(*cb.text.lock().unwrap(), "Updated");
}

#[test]
fn tier1_gate_cargo_toml_enables_box_mirror_on_windows_and_linux() {
    let cli_toml = std::fs::read_to_string("../box-device-cli/Cargo.toml").unwrap();
    assert!(
        !cli_toml.contains("[target.'cfg(target_os = \"macos\")'.dependencies]\nbox-mirror"),
        "box-mirror should be a universal dependency for macOS, Windows, and Linux"
    );
    let mirror_toml = std::fs::read_to_string("Cargo.toml").unwrap();
    assert!(
        mirror_toml.contains("openh264") && mirror_toml.contains("arboard"),
        "box-mirror Cargo.toml should include openh264 (non-macOS) and arboard"
    );
}
