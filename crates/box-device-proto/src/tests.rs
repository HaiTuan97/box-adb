//! Unit tests for the protocol crate.

#[test]
fn t14_09_snapshot_preserves_package_and_refresh() {
    let req = ControlMsg::GetUiSnapshot { refresh: true };
    assert_eq!(ControlMsg::decode_frame(&req.encode_frame().unwrap()).unwrap(), req);
    let mut bytes = vec![0, 3, b'a', b'.', b'b', 0, 0];
    let snapshot = decode_ui_snapshot(&bytes).unwrap();
    assert_eq!(snapshot.active_package.as_deref(), Some("a.b"));
    assert!(snapshot.nodes.is_empty());
    bytes[2] = 0xff;
    assert_eq!(decode_ui_snapshot(&bytes), Err(ProtoError::InvalidUtf8));
    assert_eq!(decode_ui_snapshot(&[0, 3, b'a']), Err(ProtoError::Truncated));
}

use super::*;

#[test]
fn t0_04_and_t2_01_roundtrip_control_messages() {
    let cases = vec![
        ControlMsg::Ping(42),
        ControlMsg::Pong(42),
        ControlMsg::SetDisplayPower(DisplayPowerMode::Off),
        ControlMsg::SetDisplayPower(DisplayPowerMode::On),
        ControlMsg::SetClipboard {
            text: "Mới bắt đầu dùng Creator Studio Bizbox!".to_owned(),
            paste: true,
        },
        ControlMsg::InjectTouch {
            action: TouchAction::Down,
            pointer_id: 1,
            x: 540,
            y: 1200,
        },
        ControlMsg::InjectKey { keycode: 4 },
        ControlMsg::GetUiTree,
        ControlMsg::Shutdown,
    ];

    for msg in cases {
        let encoded = msg.encode_frame().expect("encode must succeed");
        let decoded = ControlMsg::decode_frame(&encoded).expect("decode must succeed");
        assert_eq!(msg, decoded);
    }
}

#[test]
fn t2_02_rejects_malformed_and_oversized_frames() {
    assert_eq!(ControlMsg::decode_frame(b"BAD!12345"), Err(ProtoError::InvalidMagic));
    assert_eq!(ControlMsg::decode_frame(b"P5RM"), Err(ProtoError::Truncated));

    let mut oversized = Vec::from(MAGIC);
    oversized.extend_from_slice(&((MAX_FRAME_SIZE as u32) + 1).to_be_bytes());
    oversized.push(0x01);
    assert_eq!(
        ControlMsg::decode_frame(&oversized),
        Err(ProtoError::Oversized(MAX_FRAME_SIZE + 1))
    );
}

#[test]
fn t4_01_video_packet_roundtrip() {
    let cfg = VideoPacket {
        width: 1080,
        height: 2340,
        pts_us: 0,
        is_config: true,
        is_keyframe: false,
        payload: vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xC0, 0x28],
    };
    let encoded = cfg.encode().unwrap();
    let decoded = VideoPacket::decode(&encoded).unwrap();
    assert_eq!(cfg, decoded);

    let idr = VideoPacket {
        width: 1080,
        height: 2340,
        pts_us: 33_333,
        is_config: false,
        is_keyframe: true,
        payload: vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84],
    };
    assert_eq!(VideoPacket::decode(&idr.encode().unwrap()).unwrap(), idr);
}

#[test]
fn t5_01_scale_for_max_size_preserves_aspect_and_alignment() {
    let (pw, ph) = scale_for_max_size(1080, 2340, 1024);
    assert!(pw <= 1024 && ph <= 1024);
    assert_eq!(pw % 8, 0);
    assert_eq!(ph % 8, 0);

    let (fw, fh) = scale_for_max_size(1768, 2208, 1280);
    assert!(fw <= 1280 && fh <= 1280);
    assert_eq!(fw % 8, 0);
    assert_eq!(fh % 8, 0);
}

#[test]
fn t6_01_and_t7_01_scroll_keymeta_and_audio_roundtrip() {
    let scroll = ControlMsg::InjectScroll {
        x: 540,
        y: 1200,
        hscroll: 0,
        vscroll: -2,
    };
    assert_eq!(
        ControlMsg::decode_frame(&scroll.encode_frame().unwrap()).unwrap(),
        scroll
    );

    let key_meta = ControlMsg::InjectKeyMeta {
        keycode: 29,
        metastate: 0x1000,
    };
    assert_eq!(
        ControlMsg::decode_frame(&key_meta.encode_frame().unwrap()).unwrap(),
        key_meta
    );

    let clip = ControlMsg::DeviceClipboard {
        seq: 5,
        text: "Xin chào Fold 3".to_owned(),
    };
    assert_eq!(
        ControlMsg::decode_frame(&clip.encode_frame().unwrap()).unwrap(),
        clip
    );

    let audio = AudioPacket {
        sample_rate: 48_000,
        channels: 2,
        pts_us: 12_345,
        payload: vec![0xAA, 0xBB, 0xCC, 0xDD],
    };
    assert_eq!(AudioPacket::decode(&audio.encode().unwrap()).unwrap(), audio);
}

#[test]
fn t10_02_get_frame_audio_config_and_inject_mouse_roundtrip() {
    let cases = vec![
        ControlMsg::GetFrame {
            max_size: 1080,
            format: FrameFormat::Jpeg,
            quality: 85,
        },
        ControlMsg::FrameData {
            width: 720,
            height: 1560,
            format: FrameFormat::Jpeg,
            data: vec![0xFF, 0xD8, 0xFF, 0xE0],
        },
        ControlMsg::AudioConfig {
            direction: AudioDirection::Uplink,
            codec: AudioCodec::Opus,
            sample_rate: 48_000,
            channels: 2,
        },
        ControlMsg::InjectMouse {
            action: MouseAction::HoverMove,
            buttons: 0,
            x: 540,
            y: 1200,
        },
        ControlMsg::ExecShell {
            cmd: "getprop ro.product.model".to_owned(),
        },
        ControlMsg::ShellOutput {
            output: "Pixel 5".to_owned(),
        },
        ControlMsg::GetUiTreeBin,
        ControlMsg::GetClipboard,
        ControlMsg::UiTreeBin(vec![0, 1, 1, 0, 0, 0, 10, 0, 0, 0, 20, 0, 0, 0, 30, 0, 0, 0, 40, 0, 2, b'i', b'd', 0, 2, b'h', b'i', 0, 0]),
    ];
    for msg in cases {
        let enc = msg.encode_frame().unwrap();
        assert_eq!(ControlMsg::decode_frame(&enc).unwrap(), msg);
    }
    let nodes = decode_ui_bin(&[0, 1, 1, 0, 0, 0, 10, 0, 0, 0, 20, 0, 0, 0, 30, 0, 0, 0, 40, 0, 2, b'i', b'd', 0, 2, b'h', b'i', 0, 0]).unwrap();
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].text, "hi");
    assert_eq!(nodes[0].bounds, [10, 20, 30, 40]);
}

#[test]
fn t13_11_scale_image_for_max_size_contract() {
    // Invalid source dimensions
    assert_eq!(scale_image_for_max_size(0, 1080, 720), Err(ProtoError::InvalidDimensions));
    assert_eq!(scale_image_for_max_size(1080, 0, 720), Err(ProtoError::InvalidDimensions));

    // Zero max_size preserves original dimensions (including odd)
    assert_eq!(scale_image_for_max_size(101, 103, 0), Ok((101, 103)));

    // Portrait, landscape, square, odd across limits 1, 15, 16, 720, and source-equal
    for (w, h) in [(1080u16, 2340u16), (2340, 1080), (1000, 1000), (101, 203)] {
        assert_eq!(scale_image_for_max_size(w, h, w.max(h)), Ok((w, h)));
        for lim in [1u16, 15, 16, 720] {
            let (ow, oh) = scale_image_for_max_size(w, h, lim).unwrap();
            assert!(ow >= 1 && oh >= 1);
            assert!(ow <= lim && oh <= lim, "({ow},{oh}) exceeded {lim}");
        }
    }
    assert_eq!(scale_image_for_max_size(1080, 2340, 720), Ok((332, 720)));
}

#[test]
fn t13_12_scale_video_for_max_size_alignment_and_rejects_impossible() {
    assert_eq!(scale_video_for_max_size(1080, 2340, 1), Err(ProtoError::InvalidDimensions));
    assert_eq!(scale_video_for_max_size(1080, 2340, 15), Err(ProtoError::InvalidDimensions));
    // Extreme aspect ratio where short edge < 16 after scaling
    assert_eq!(scale_video_for_max_size(1080, 2340, 20), Err(ProtoError::InvalidDimensions));

    // Portrait & landscape near alignment boundary
    let (pw, ph) = scale_video_for_max_size(1080, 2340, 720).unwrap();
    assert_eq!((pw % 8, ph % 8), (0, 0));
    assert!(pw >= 16 && ph >= 16 && pw <= 720 && ph <= 720);

    let (lw, lh) = scale_video_for_max_size(2340, 1080, 720).unwrap();
    assert_eq!((lw % 8, lh % 8), (0, 0));
    assert!(lw >= 16 && lh >= 16 && lw <= 720 && lh <= 720);
}

#[test]
fn high_fix_rejects_short_body_and_length_overflow_without_panic() {
    for tag in [0x0Au8, 0x0E, 0x13, 0x14, 0x16] {
        assert_eq!(
            ControlMsg::decode_frame(&[b'P', b'5', b'R', b'M', 0, 0, 0, 1, tag]),
            Err(ProtoError::Truncated)
        );
    }
    // SetClipboard with inner len = 0xFFFF_FFFC (must not overflow on 32-bit or panic)
    let frame = [b'P', b'5', b'R', b'M', 0, 0, 0, 6, 0x04, 0x00, 0xFF, 0xFF, 0xFF, 0xFC];
    assert_eq!(ControlMsg::decode_frame(&frame), Err(ProtoError::Oversized(0xFFFF_FFFC)));
}
