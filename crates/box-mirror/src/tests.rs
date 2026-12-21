//! Unit tests for the mirror crate.

use super::*;
use std::io::{self, Read};

use box_proto::{ControlMsg, TouchAction};

use crate::args::*;
use crate::audio::*;
use crate::clipboard::*;
use crate::input::*;

mod cli_args;
mod packets;

#[test]
fn t11_01_cli_parses_keymap_and_no_audio_flags() {
    let args = vec![
        "--serial".to_owned(),
        "08101FDD4000BP".to_owned(),
        "--keymap".to_owned(),
        "wasd.conf".to_owned(),
        "--no-audio".to_owned(),
        "--screen-off".to_owned(),
    ];
    let parsed = parse_args_from(&args).unwrap();
    assert_eq!(parsed.serial.as_deref(), Some("08101FDD4000BP"));
    assert_eq!(parsed.keymap_path.as_deref(), Some("wasd.conf"));
    assert!(parsed.no_audio);
    assert!(parsed.screen_off);

    let scrcpy_style = vec![
        "-Sw".to_owned(),
        "-m".to_owned(),
        "1024".to_owned(),
        "-r".to_owned(),
        "out.h264".to_owned(),
        "pixel5".to_owned(),
    ];
    let p2 = parse_args_from(&scrcpy_style).unwrap();
    assert!(p2.screen_off && p2.stay_awake);
    assert_eq!(p2.max_size, 1024);
    assert_eq!(p2.record_path.as_deref(), Some("out.h264"));
    assert_eq!(p2.serial.as_deref(), Some("pixel5"));
}

#[test]
fn quick_bar_hit_test_zones() {
    assert_eq!(quick_bar_hit_test(0.5, 0.5, 1608), None);
    assert_eq!(quick_bar_hit_test(0.10, 0.99, 1608), Some(QuickAction::Back));
    assert_eq!(quick_bar_hit_test(0.35, 0.99, 1608), Some(QuickAction::Home));
    assert_eq!(quick_bar_hit_test(0.60, 0.99, 1608), Some(QuickAction::ToggleScreen));
    assert_eq!(quick_bar_hit_test(0.90, 0.99, 1608), Some(QuickAction::Screenshot));
}

#[test]
fn t6_02_shortcut_dispatcher_mapping() {
    assert_eq!(match_shortcut(false, false, 'o'), None);
    assert_eq!(match_shortcut(true, false, 'o'), Some(ShortcutAction::ScreenOff));
    assert_eq!(match_shortcut(true, true, 'o'), Some(ShortcutAction::ScreenOn));
    assert_eq!(match_shortcut(true, false, 'h'), Some(ShortcutAction::Home));
    assert_eq!(match_shortcut(true, false, 'b'), Some(ShortcutAction::Back));
    assert_eq!(match_shortcut(true, false, 's'), Some(ShortcutAction::AppSwitch));
    assert_eq!(match_shortcut(true, false, 'n'), Some(ShortcutAction::ExpandNotifications));
}

#[test]
fn t7_02_clipboard_loop_guard() {
    let mut guard = ClipboardLoopGuard::default();
    assert!(guard.should_apply(1, "hello"));
    assert!(!guard.should_apply(1, "hello"));
    assert!(guard.should_apply(2, "hello"));
}

#[test]
fn t9_03_audio_ring_buffer_underrun_and_overflow() {
    let mut rb = AudioRingBuffer::new(4);
    let mut out = [99i16; 3];
    rb.pop_into(&mut out);
    assert_eq!(out, [0, 0, 0]);

    rb.push_pcm(&[1, 2, 3, 4, 5, 6]);
    let mut got = [0i16; 4];
    rb.pop_into(&mut got);
    assert_eq!(got, [3, 4, 5, 6]);
}

#[test]
fn audio_ring_buffer_preserves_fifo_when_wrapped() {
    let mut ring = AudioRingBuffer::new(5);
    ring.push_pcm(&[1, 2, 3, 4]);
    let mut first = [0; 3];
    ring.pop_into(&mut first);
    assert_eq!(first, [1, 2, 3]);

    ring.push_pcm(&[5, 6, 7, 8, 9]);
    let mut rest = [-1; 6];
    ring.pop_into(&mut rest);
    assert_eq!(rest, [5, 6, 7, 8, 9, 0]);

    let mut disabled = AudioRingBuffer::new(0);
    disabled.push_pcm(&[42]);
    disabled.pop_into(&mut rest);
    assert_eq!(rest, [0; 6]);
}

#[test]
fn t9_07_pinch_points_clamped_to_screen() {
    let (p1, p2) = pinch_points(540, 1170, 200, 1080, 2340);
    assert_eq!(p1, (340, 970));
    assert_eq!(p2, (740, 1370));

    let (c1, c2) = pinch_points(50, 50, 200, 1080, 2340);
    assert_eq!(c1, (0, 0));
    assert_eq!(c2, (250, 250));
}

#[test]
fn t10_01_keymapper_wasd_diagonal_and_toggle_release() {
    let cfg = "\
toggle=`
dpad=w,s,a,d,0.2,0.75,0.10
tap=space,0.85,0.80
";
    let profile = keymap::KeymapProfile::parse(cfg).unwrap();
    let mut state = keymap::KeymapState::new(profile);

    // W + D diagonal -> normalized 1/sqrt(2) on pointer_id=2
    let m1 = state.on_key('w', true, 1000.0, 2000.0);
    assert_eq!(m1.len(), 2); // Down(center) + Move(up)
    let m2 = state.on_key('d', true, 1000.0, 2000.0);
    assert_eq!(m2.len(), 1); // Move(up-right)
    if let ControlMsg::InjectTouchFast { pointer_id, x, y, .. } = m2[0] {
        assert_eq!(pointer_id, 2);
        // 0.2 + 0.1 / sqrt(2) = 0.2707 -> ~270
        assert!((268..=273).contains(&x));
        assert!(y < 1500);
    } else {
        panic!("expected InjectTouchFast");
    }

    // Simultaneous Space tap on independent pointer_id=10
    let m3 = state.on_key(' ', true, 1000.0, 2000.0);
    assert!(matches!(m3[0], ControlMsg::InjectTouchFast { pointer_id: 10, action: TouchAction::Down, .. }));

    // Toggle off -> must release BOTH pointer_id 10 and pointer_id 2 cleanly
    let rel = state.toggle();
    assert_eq!(rel.len(), 2);
    assert!(rel.iter().all(|m| matches!(m, ControlMsg::InjectTouchFast { action: TouchAction::Up, .. })));
}

#[cfg(target_os = "macos")]
#[test]
fn t4_02_videotoolbox_configures_sps_pps_cleanly() {
    use super::vt::VideoDecoder;

    let sps_pps: &[u8] = &[
        0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xC0, 0x0D, 0xD9, 0x01, 0x41, 0xFB, 0x01, 0x10,
        0x00, 0x00, 0x03, 0x00, 0x10, 0x00, 0x00, 0x03, 0x03, 0x20, 0xF1, 0x42, 0xA4, 0x80,
        0x00, 0x00, 0x00, 0x01, 0x68, 0xCB, 0x83, 0xCB, 0x20,
    ];
    let mut dec = VideoDecoder::new().expect("VideoToolbox decoder allocation");
    dec.configure(sps_pps).expect("SPS/PPS configuration must succeed");
}

#[cfg(target_os = "macos")]
#[test]
#[ignore]
fn t4_03_live_server_ping_and_first_video_frame_on_pixel5() {
    use super::vt::VideoDecoder;

    let adb = AdbClient::connect_default().unwrap();
    let serial = "08101FDD4000BP";
    push_if_needed(
        &adb,
        serial,
        Path::new("../../target/android-shim/classes.dex"),
        "/data/local/tmp/classes.dex",
        0o644,
    )
    .unwrap();
    push_if_needed(
        &adb,
        serial,
        Path::new("../../target/aarch64-linux-android/release/libbox_agent.so"),
        "/data/local/tmp/libbox_agent.so",
        0o755,
    )
    .unwrap();

    let _ = adb.kill_forward(serial, "tcp:27193");
    let _ = adb.kill_forward(serial, "tcp:27194");
    adb.forward(serial, "tcp:27193", "localabstract:pixel5_e2e_ctrl")
        .unwrap();
    adb.forward(serial, "tcp:27194", "localabstract:pixel5_e2e_vid")
        .unwrap();

    let adb_bg = adb.clone();
    thread::spawn(move || {
        let _ = adb_bg.shell(
            "08101FDD4000BP",
            "CLASSPATH=/data/local/tmp/classes.dex app_process / com.bizbox.boxagent.Server /data/local/tmp/libbox_agent.so pixel5_e2e_ctrl pixel5_e2e_vid '' 1280",
        );
    });

    let mut ctrl = None;
    for _ in 0..40 {
        if let Ok(mut c) = RemoteClient::connect("127.0.0.1:27193")
            && c.ping(42).ok() == Some(42)
        {
            ctrl = Some(c);
            break;
        }
        thread::sleep(Duration::from_millis(150));
    }
    let mut ctrl = ctrl.expect("device-server control socket should accept and pong");

    let mut vid_sock = None;
    for _ in 0..40 {
        if let Ok(s) = TcpStream::connect("127.0.0.1:27194") {
            let _ = s.set_nodelay(true);
            vid_sock = Some(s);
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let mut vid_sock = vid_sock.expect("device-server video socket should accept");

    let mut dec = VideoDecoder::new().unwrap();
    let mut configured = false;
    let mut decoded_frame = None;
    for _ in 0..30 {
        let pkt = read_video_packet(&mut vid_sock).unwrap();
        if pkt.is_config {
            dec.configure(&pkt.payload).unwrap();
            configured = true;
        } else if configured
            && let Some((w, h, buf)) = dec.decode(&pkt.payload).unwrap()
        {
            decoded_frame = Some((w, h, buf.len()));
            break;
        }
    }
    assert!(configured, "expected SPS/PPS config packet from Pixel 5");
    let (w, h, len) = decoded_frame.expect("expected decoded VideoToolbox frame from Pixel 5");
    assert!(w > 0 && h > 0 && len == w * h);

    let _ = ctrl.shutdown();
    let _ = adb.kill_forward(serial, "tcp:27193");
    let _ = adb.kill_forward(serial, "tcp:27194");
}

struct ChunkedReader<'a> {
    data: &'a [u8],
    pos: usize,
    max_chunk: usize,
    reads_after_21: usize,
}

impl<'a> Read for ChunkedReader<'a> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let n = buf.len().min(self.max_chunk).min(self.data.len() - self.pos);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        if self.pos > 21 {
            self.reads_after_21 += 1;
        }
        Ok(n)
    }
}

#[cfg(target_os = "macos")]
#[test]
fn t13_08_annexb_to_avcc_mixed_start_codes_and_many_small_nals() {
    // Fixture with 4-byte start code, 3-byte start code, and >80 tiny 3-byte NALs
    // (would have overflowed the old `len + 64` allocation).
    let mut annexb = Vec::new();
    annexb.extend_from_slice(&[0, 0, 0, 1, 0x09, 0x10]); // 2-byte AUD
    annexb.extend_from_slice(&[0, 0, 1, 0x06, 0x05, 0xFF]); // 3-byte SEI
    for i in 1..=80u8 {
        annexb.extend_from_slice(&[0, 0, 1, 0x01, i]); // 2-byte slice NAL with 3-byte prefix
    }

    let mut expected = Vec::new();
    expected.extend_from_slice(&2u32.to_be_bytes());
    expected.extend_from_slice(&[0x09, 0x10]);
    expected.extend_from_slice(&3u32.to_be_bytes());
    expected.extend_from_slice(&[0x06, 0x05, 0xFF]);
    for i in 1..=80u8 {
        expected.extend_from_slice(&2u32.to_be_bytes());
        expected.extend_from_slice(&[0x01, i]);
    }

    let mut calc_len = 0usize;
    let rc_sz = unsafe { super::vt::vt_annexb_avcc_size(annexb.as_ptr(), annexb.len(), &mut calc_len) };
    assert_eq!(rc_sz, 0);
    assert_eq!(calc_len, expected.len());

    let mut out_ptr: *mut u8 = std::ptr::null_mut();
    let mut out_len = 0usize;
    let rc = unsafe {
        super::vt::vt_annexb_to_avcc(annexb.as_ptr(), annexb.len(), &mut out_ptr, &mut out_len)
    };
    assert_eq!(rc, 0);
    assert!(!out_ptr.is_null());
    assert_eq!(out_len, calc_len);
    let got = unsafe { std::slice::from_raw_parts(out_ptr, out_len) }.to_vec();
    unsafe { super::vt::vt_avcc_free(out_ptr) };
    assert_eq!(got, expected);
}

#[cfg(target_os = "macos")]
#[test]
fn t13_09_and_t13_10_avcc_empty_boundary_and_recovery() {
    let mut calc_len = 123usize;
    let rc_empty = unsafe { super::vt::vt_annexb_avcc_size(std::ptr::null(), 0, &mut calc_len) };
    assert_eq!(rc_empty, -3);
    assert_eq!(calc_len, 0);

    let no_sc = [0x11u8, 0x22, 0x33, 0x44];
    assert_eq!(
        unsafe { super::vt::vt_annexb_avcc_size(no_sc.as_ptr(), no_sc.len(), &mut calc_len) },
        -3
    );

    let mut dec = super::vt::VideoDecoder::new().expect("VideoDecoder");
    // Valid 64x64 baseline SPS/PPS + IDR slice (or configure + empty input recovery check)
    let sps_pps = [
        0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xC0, 0x0D, 0xD9, 0x01, 0x41, 0xFB, 0x01, 0x10,
        0x00, 0x00, 0x03, 0x00, 0x10, 0x00, 0x00, 0x03, 0x03, 0x20, 0xF1, 0x42, 0xA4, 0x80,
        0x00, 0x00, 0x00, 0x01, 0x68, 0xCB, 0x83, 0xCB, 0x20,
    ];
    dec.configure(&sps_pps).expect("configure SPS/PPS");
    assert_eq!(dec.decode(&[]), Err(-3));
    // Decoder remains usable after empty input error
    assert_eq!(dec.decode(&no_sc), Err(-3));
}
