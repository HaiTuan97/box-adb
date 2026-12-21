//! Command-line arguments and cleanup guard for `box-mirror`.

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use box_adb::AdbClient;


pub(crate) struct MirrorArgs {
    pub(crate) serial: Option<String>,
    pub(crate) screen_off: bool,
    pub(crate) stay_awake: bool,
    pub(crate) show_touches: bool,
    pub(crate) always_on_top: bool,
    pub(crate) select_usb: bool,
    pub(crate) select_tcpip: bool,
    pub(crate) no_audio: bool,
    pub(crate) max_size: u16,
    pub(crate) max_fps: Option<usize>,
    pub(crate) window_title: Option<String>,
    pub(crate) record_path: Option<String>,
    pub(crate) keymap_path: Option<String>,
}

pub(crate) struct MirrorCleanupGuard {
    pub(crate) adb: AdbClient,
    pub(crate) serial: String,
    pub(crate) restore_stay_awake: Option<Option<String>>,
    pub(crate) restore_show_touches: Option<Option<String>>,
    pub(crate) stop_flag: Arc<AtomicBool>,
    pub(crate) video_join: Option<thread::JoinHandle<()>>,
    pub(crate) kill_legacy_server: bool,
}

impl Drop for MirrorCleanupGuard {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.video_join.take() {
            let _ = handle.join();
        }
        let _ = fs::remove_file(box_proto::shm::shm_frame_path(&self.serial));
        if let Some(prev_opt) = self.restore_show_touches.take() {
            let val = prev_opt
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()))
                .unwrap_or("0");
            let _ = self
                .adb
                .shell(&self.serial, &format!("settings put system show_touches {val}"));
        }
        if let Some(prev_opt) = self.restore_stay_awake.take() {
            let val = prev_opt
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()))
                .unwrap_or("0");
            let _ = self.adb.shell(
                &self.serial,
                &format!("settings put global stay_on_while_plugged_in {val}"),
            );
        }
        if self.kill_legacy_server {
            let _ = self
                .adb
                .shell(&self.serial, "pkill -f '[c]om.bizbox.boxagent.Server' || true");
        }
    }
}

pub(crate) fn parse_args_from(args: &[String]) -> Result<MirrorArgs, String> {
    let mut out = MirrorArgs {
        serial: None,
        screen_off: false,
        stay_awake: false,
        show_touches: false,
        always_on_top: false,
        select_usb: false,
        select_tcpip: false,
        no_audio: false,
        max_size: 1280,
        max_fps: None,
        window_title: None,
        record_path: None,
        keymap_path: None,
    };
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        match cur {
            "--screen-off" | "--turn-screen-off" | "-S" => out.screen_off = true,
            "--stay-awake" | "-w" => out.stay_awake = true,
            "--show-touches" | "-t" => out.show_touches = true,
            "--always-on-top" => out.always_on_top = true,
            "--select-usb" | "-d" => out.select_usb = true,
            "--select-tcpip" | "-e" => out.select_tcpip = true,
            "--no-audio" | "--no-audio-playback" => out.no_audio = true,
            "--no-playback" => {
                eprintln!("box-mirror: warning: --no-playback (headless mode) is not yet supported");
            }
            "--serial" | "-s" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing value for {cur}"))?;
                out.serial = Some(val.clone());
                i += 1;
            }
            "--max-size" | "-m" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing value for {cur}"))?;
                out.max_size = val
                    .parse()
                    .map_err(|_| format!("invalid value for {cur}: {val}"))?;
                i += 1;
            }
            "--max-fps" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing value for {cur}"))?;
                out.max_fps = Some(
                    val.parse()
                        .map_err(|_| format!("invalid value for {cur}: {val}"))?,
                );
                i += 1;
            }
            "--window-title" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing value for {cur}"))?;
                out.window_title = Some(val.clone());
                i += 1;
            }
            "--record" | "-r" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing value for {cur}"))?;
                out.record_path = Some(val.clone());
                i += 1;
            }
            "--keymap" => {
                let val = args
                    .get(i + 1)
                    .ok_or_else(|| format!("missing value for {cur}"))?;
                out.keymap_path = Some(val.clone());
                i += 1;
            }
            // Known scrcpy flags that take a value argument: consume their value so it cannot hijack `serial`.
            flag @ ("-b" | "--video-bit-rate" | "--bit-rate" | "--port" | "--tcpip" | "--crop"
            | "--orientation" | "--audio-source") => {
                eprintln!("box-mirror: warning: {flag} is not yet supported");
                if i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    i += 1;
                }
            }
            s if s.starts_with("--video-bit-rate=")
                || s.starts_with("--bit-rate=")
                || s.starts_with("--port=")
                || s.starts_with("--tcpip=")
                || s.starts_with("--crop=")
                || s.starts_with("--orientation=")
                || s.starts_with("--audio-source=") =>
            {
                let flag = s.split('=').next().unwrap_or(s);
                eprintln!("box-mirror: warning: {flag} is not yet supported");
            }
            s if s.starts_with("--serial=") => out.serial = Some(s["--serial=".len()..].to_owned()),
            s if s.starts_with("--max-size=") => {
                let raw = &s["--max-size=".len()..];
                out.max_size = raw
                    .parse()
                    .map_err(|_| format!("invalid value for --max-size: {raw}"))?;
            }
            s if s.starts_with("--max-fps=") => {
                let raw = &s["--max-fps=".len()..];
                out.max_fps = Some(
                    raw.parse()
                        .map_err(|_| format!("invalid value for --max-fps: {raw}"))?,
                );
            }
            s if s.starts_with("--window-title=") => {
                out.window_title = Some(s["--window-title=".len()..].to_owned());
            }
            s if s.starts_with("--record=") => out.record_path = Some(s["--record=".len()..].to_owned()),
            s if s.starts_with("--keymap=") => out.keymap_path = Some(s["--keymap=".len()..].to_owned()),
            s if s.starts_with("-m") && s.len() > 2 => {
                let raw = &s[2..];
                out.max_size = raw
                    .parse()
                    .map_err(|_| format!("invalid value for -m: {raw}"))?;
            }
            s if s.starts_with("-s") && s.len() > 2 => {
                out.serial = Some(s[2..].to_owned());
            }
            s if s.starts_with("-r") && s.len() > 2 => {
                out.record_path = Some(s[2..].to_owned());
            }
            s if s.starts_with('-') && !s.starts_with("--") && s.len() > 2
                && s[1..].chars().all(|c| matches!(c, 'S' | 'w' | 't' | 'd' | 'e')) =>
            {
                for c in s[1..].chars() {
                    match c {
                        'S' => out.screen_off = true,
                        'w' => out.stay_awake = true,
                        't' => out.show_touches = true,
                        'd' => out.select_usb = true,
                        'e' => out.select_tcpip = true,
                        _ => {}
                    }
                }
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option: {other}"));
            }
            other if out.serial.is_none() => {
                out.serial = Some(other.to_owned());
            }
            other => {
                return Err(format!("unexpected argument: {other}"));
            }
        }
        i += 1;
    }
    Ok(out)
}
