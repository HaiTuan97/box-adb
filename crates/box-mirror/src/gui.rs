//! Interactive mirror window: session setup, event loop and teardown.

use std::env;
use std::fs::File;
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::Duration;

use box_adb::{AdbClient, default_alias_path, load_aliases_checked, resolve_target};
use box_client::RemoteClient;
use box_proto::DisplayPowerMode;

use crate::args::{MirrorArgs, MirrorCleanupGuard};
use crate::device::query_wm_size;
use crate::gpu;
use crate::input::BAR_HEIGHT;
use crate::legacy::start_legacy;
use crate::ui::draw_quick_bar;


pub(crate) fn run_gui(opts: MirrorArgs) -> Result<(), String> {
    

    let adb = AdbClient::connect_default().map_err(|e| e.to_string())?;
    let aliases = load_aliases_checked(&default_alias_path()).map_err(|e| e.to_string())?;
    let mut devices = adb.list_devices().map_err(|e| e.to_string())?;
    if opts.select_usb {
        devices.retain(|d| !d.serial.contains(':'));
    } else if opts.select_tcpip {
        devices.retain(|d| d.serial.contains(':'));
    }
    let env_serial = env::var("ANDROID_SERIAL").ok().filter(|s| !s.is_empty());
    let target = opts.serial.as_deref().or(env_serial.as_deref());
    let serial = resolve_target(&devices, &aliases, target).map_err(|e| e.to_string())?;

    let stop_flag = Arc::new(AtomicBool::new(false));
    let mut cleanup = MirrorCleanupGuard {
        adb: adb.clone(),
        serial: serial.clone(),
        restore_stay_awake: None,
        restore_show_touches: None,
        stop_flag: Arc::clone(&stop_flag),
        video_join: None,
        kill_legacy_server: false,
    };

    if opts.stay_awake {
        let prev = adb.shell(&serial, "settings get global stay_on_while_plugged_in").ok();
        let _ = adb.shell(&serial, "settings put global stay_on_while_plugged_in 7");
        cleanup.restore_stay_awake = Some(prev);
    }
    if opts.show_touches {
        let prev = adb.shell(&serial, "settings get system show_touches").ok();
        let _ = adb.shell(&serial, "settings put system show_touches 1");
        cleanup.restore_show_touches = Some(prev);
    }

    let embedded = box_client::agent::embedded()
        .map(|agent| agent.start_mirror(&adb, &serial, !opts.no_audio, u32::from(opts.max_size)))
        .transpose()?;
    let legacy = if embedded.is_none() {
        cleanup.kill_legacy_server = true;
        Some(start_legacy(&adb, &serial, &opts)?)
    } else {
        None
    };
    let (ctrl_port, vid_port, aud_port) = match (&embedded, &legacy) {
        (Some(session), _) => (
            session.control_forward.port,
            session.video_forward.port,
            session.audio_forward.as_ref().map(|lease| lease.port),
        ),
        (_, Some((ctrl, video, audio))) => (ctrl.port, video.port, audio.as_ref().map(|lease| lease.port)),
        _ => unreachable!("mirror startup selected a session"),
    };

    let mut ctrl = None;
    for _ in 0..40 {
        if let Ok(mut c) = RemoteClient::connect(("127.0.0.1", ctrl_port))
            && c.ping(1).ok() == Some(1)
        {
            ctrl = Some(c);
            break;
        }
        thread::sleep(Duration::from_millis(150));
    }
    let mut ctrl = ctrl.ok_or_else(|| "timed out waiting for device-server ctrl socket".to_owned())?;

    if opts.screen_off {
        let _ = ctrl.set_display_power(DisplayPowerMode::Off);
    }

    let mut vid_sock = None;
    for _ in 0..30 {
        if let Ok(s) = TcpStream::connect(("127.0.0.1", vid_port)) {
            let _ = s.set_nodelay(true);
            vid_sock = Some(s);
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let vid_sock = vid_sock.ok_or_else(|| "timed out waiting for device-server video socket".to_owned())?;

    if let Some(aport) = aud_port {
        crate::audio::spawn_audio_thread(aport);
    }

    let record_file = match opts.record_path.as_deref() {
        Some(p) => {
            if !p.ends_with(".h264") && !p.ends_with(".264") {
                eprintln!(
                    "box-mirror: warning: recording writes raw Annex-B H.264 stream (even to {p})"
                );
            }
            Some(File::create(p).map_err(|e| format!("create record file {p}: {e}"))?)
        }
        None => None,
    };

    let mailbox = Arc::new(gpu::LatestFrameMailbox::new());
    let _ = vid_sock.set_read_timeout(Some(Duration::from_secs(2)));
    cleanup.video_join = Some(crate::stream::spawn_video_reader(
        vid_port,
        vid_sock,
        Arc::clone(&mailbox),
        box_proto::shm::shm_frame_path(&serial),
        Arc::clone(&stop_flag),
        record_file,
    ));

    let (phys_w, phys_h) = query_wm_size(&adb, &serial);
    let mut window = crate::ui::create_window(&opts, &serial)?;

    let mut keymap_state = crate::keymap::load_keymap(opts.keymap_path.as_deref())?;
    let mut state = crate::event::LoopState::new(opts.screen_off);
    let mut last_gen: u64 = u64::MAX;
    let mut last_screen_off = state.is_screen_off;
    let mut render_buf: Vec<u32> = vec![0u32; 720 * (1560 + BAR_HEIGHT)];
    let mut cur_vid_size = (720usize, 1560usize);
    while window.is_open() {
        let cur_gen = mailbox.generation();
        if cur_gen != last_gen || state.is_screen_off != last_screen_off {
            let mut updated = state.is_screen_off != last_screen_off && !render_buf.is_empty();
            if let Some((gen_id, gpu::FrameSurface::CpuArgb { width: w, height: h, mut pixels })) =
                mailbox.take_latest()
                && pixels.len() == w * h
            {
                cur_vid_size = (w, h);
                pixels.resize(w * (h + BAR_HEIGHT), 0);
                render_buf = pixels;
                last_gen = gen_id;
                updated = true;
            }
            if updated {
                let (w, h) = cur_vid_size;
                draw_quick_bar(&mut render_buf, w, h, state.is_screen_off);
                let _ = window.update_with_buffer(&render_buf, w, h + BAR_HEIGHT);
                last_screen_off = state.is_screen_off;
            } else {
                window.update();
            }
        } else {
            window.update();
        }
        let (cur_vid_w, cur_vid_h) = cur_vid_size;
        let video_frac = cur_vid_h as f32 / (cur_vid_h + BAR_HEIGHT).max(1) as f32;
        let (eff_w, eff_h) = if cur_vid_w > cur_vid_h && phys_w < phys_h {
            (phys_h, phys_w)
        } else {
            (phys_w, phys_h)
        };

        if crate::event::handle_input(
            &window,
            &mut ctrl,
            &adb,
            &serial,
            &opts,
            &mut keymap_state,
            eff_w,
            eff_h,
            video_frac,
            cur_vid_h,
            &mut state,
        ) {
            break;
        }
    }

    if let Some(ref mut km) = keymap_state {
        for m in km.release_all() {
            let _ = ctrl.send_pipelined(&m);
        }
        let _ = ctrl.flush();
    }
    if state.is_screen_off {
        let _ = ctrl.set_display_power(DisplayPowerMode::On);
    }
    let _ = ctrl.shutdown();
    drop(cleanup);
    Ok(())
}
