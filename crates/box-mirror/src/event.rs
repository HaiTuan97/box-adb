//! Mirror event-loop input handling (pointer, touch, scroll, keyboard).

use std::fs;
use std::thread;
use std::time::Duration;

use box_adb::AdbClient;
use box_client::RemoteClient;
use box_proto::{ControlMsg, DisplayPowerMode, TouchAction};

use crate::args::MirrorArgs;
use crate::clipboard::{host_clipboard_get, host_clipboard_set};
use crate::input::{
    BAR_HEIGHT, META_CTRL_ON, QuickAction, ShortcutAction, compute_key_metastate,
    is_window_close_shortcut_os, map_minifb_key, match_shortcut, minifb_key_char, pinch_points,
    quick_bar_hit_test, should_repeat_key,
};
use crate::keymap;

/// Mutable UI state carried across mirror event-loop iterations.
pub(crate) struct LoopState {
    pub(crate) pinch_active: bool,
    pub(crate) touch_active: bool,
    pub(crate) last_touch_pos: (i32, i32),
    pub(crate) pinch_start_y: f32,
    pub(crate) pinch_span: i32,
    pub(crate) is_screen_off: bool,
    pub(crate) was_down: bool,
    pub(crate) was_right_down: bool,
    pub(crate) was_middle_down: bool,
    pub(crate) prev_keymap_chars: Vec<char>,
}

impl LoopState {
    pub(crate) fn new(screen_off: bool) -> Self {
        Self {
            pinch_active: false,
            touch_active: false,
            last_touch_pos: (0, 0),
            pinch_start_y: 0.0,
            pinch_span: 180,
            is_screen_off: screen_off,
            was_down: false,
            was_right_down: false,
            was_middle_down: false,
            prev_keymap_chars: Vec::new(),
        }
    }
}

/// Handle pointer, touch, scroll and keyboard events for one frame.
/// Returns `true` when the window should close.
#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_input(
    window: &minifb::Window,
    ctrl: &mut RemoteClient,
    adb: &AdbClient,
    serial: &str,
    opts: &MirrorArgs,
    keymap_state: &mut Option<keymap::KeymapState>,
    eff_w: f32,
    eff_h: f32,
    video_frac: f32,
    video_h: usize,
    state: &mut LoopState,
) -> bool {
    use minifb::{Key, KeyRepeat, MouseButton};

        let is_down = window.get_mouse_down(MouseButton::Left);
        let is_right_down = window.get_mouse_down(MouseButton::Right);
        let is_middle_down = window.get_mouse_down(MouseButton::Middle);
        if let Some((mx, my)) = window.get_mouse_pos(minifb::MouseMode::Clamp) {
            let (win_w, win_h) = window.get_size();
            let nx = mx / win_w.max(1) as f32;
            let ny = my / win_h.max(1) as f32;

            if quick_bar_hit_test(nx, ny, video_h + BAR_HEIGHT).is_none()
                && let Some((sx, sy)) = window.get_scroll_wheel()
                && (sx.abs() > 0.1 || sy.abs() > 0.1)
            {
                let px = (nx * eff_w).clamp(0.0, eff_w - 1.0) as i32;
                let py = ((ny / video_frac) * eff_h).clamp(0.0, eff_h - 1.0) as i32;
                let round_scroll = |v: f32| -> i32 {
                    if v.abs() <= 0.1 {
                        0
                    } else if v.abs() < 1.0 {
                        v.signum() as i32
                    } else {
                        v.round() as i32
                    }
                };
                let _ = ctrl.send_pipelined(&ControlMsg::InjectScroll {
                    x: px,
                    y: py,
                    hscroll: round_scroll(sx),
                    vscroll: round_scroll(sy),
                });
                let _ = ctrl.flush();
            }

            if let Some(action) = quick_bar_hit_test(nx, ny, video_h + BAR_HEIGHT) {
                if state.touch_active && !is_down {
                    state.touch_active = false;
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Up,
                        pointer_id: 1,
                        x: state.last_touch_pos.0,
                        y: state.last_touch_pos.1,
                    });
                    let _ = ctrl.flush();
                }
                if is_down && !state.was_down {
                    match action {
                        QuickAction::Back => { let _ = ctrl.inject_key(4); }
                        QuickAction::Home => { let _ = ctrl.inject_key(3); }
                        QuickAction::ToggleScreen => {
                            state.is_screen_off = !state.is_screen_off;
                            let mode = if state.is_screen_off {
                                DisplayPowerMode::Off
                            } else {
                                DisplayPowerMode::On
                            };
                            let _ = ctrl.set_display_power(mode);
                        }
                        QuickAction::Screenshot => {
                            let adb_bg = adb.clone();
                            let serial_bg = serial.to_owned();
                            thread::spawn(move || {
                                if let Ok(png) = adb_bg.exec_out(&serial_bg, "screencap -p") {
                                    let _ = fs::write("screenshot.png", png);
                                }
                            });
                        }
                    }
                }
            } else {
                let px = (nx * eff_w).clamp(0.0, eff_w - 1.0) as i32;
                let py = ((ny / video_frac) * eff_h).clamp(0.0, eff_h - 1.0) as i32;
                if is_right_down && !state.was_right_down {
                    if state.is_screen_off {
                        state.is_screen_off = false;
                        let _ = ctrl.set_display_power(DisplayPowerMode::On);
                    } else {
                        let _ = ctrl.inject_key(4);
                    }
                }
                if is_middle_down && !state.was_middle_down {
                    let _ = ctrl.inject_key(3);
                }
                let alt_drag = window.is_key_down(Key::LeftAlt)
                    || window.is_key_down(Key::RightAlt)
                    || window.is_key_down(Key::LeftCtrl)
                    || window.is_key_down(Key::RightCtrl);
                if alt_drag && is_down {
                    let cx = (eff_w * 0.5) as i32;
                    let cy = (eff_h * 0.5) as i32;
                    if !state.pinch_active {
                        state.pinch_active = true;
                        state.pinch_start_y = my;
                        state.pinch_span = 180;
                        let (p1, p2) = pinch_points(cx, cy, state.pinch_span, eff_w as i32, eff_h as i32);
                        let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                            action: TouchAction::Down, pointer_id: 1, x: p1.0, y: p1.1,
                        });
                        let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                            action: TouchAction::Down, pointer_id: 2, x: p2.0, y: p2.1,
                        });
                        let _ = ctrl.flush();
                    } else {
                        state.pinch_span = (180 + (state.pinch_start_y - my) as i32).clamp(30, (eff_w.min(eff_h) * 0.45) as i32);
                        let (p1, p2) = pinch_points(cx, cy, state.pinch_span, eff_w as i32, eff_h as i32);
                        let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                            action: TouchAction::Move, pointer_id: 1, x: p1.0, y: p1.1,
                        });
                        let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                            action: TouchAction::Move, pointer_id: 2, x: p2.0, y: p2.1,
                        });
                        let _ = ctrl.flush();
                    }
                } else if state.pinch_active && (!is_down || !alt_drag) {
                    state.pinch_active = false;
                    let cx = (eff_w * 0.5) as i32;
                    let cy = (eff_h * 0.5) as i32;
                    let (p1, p2) = pinch_points(cx, cy, state.pinch_span, eff_w as i32, eff_h as i32);
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Up, pointer_id: 1, x: p1.0, y: p1.1,
                    });
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Up, pointer_id: 2, x: p2.0, y: p2.1,
                    });
                    let _ = ctrl.flush();
                } else if is_down && !state.was_down {
                    state.touch_active = true;
                    state.last_touch_pos = (px, py);
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Down,
                        pointer_id: 1,
                        x: px,
                        y: py,
                    });
                    let _ = ctrl.flush();
                } else if is_down && state.was_down {
                    state.touch_active = true;
                    state.last_touch_pos = (px, py);
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Move,
                        pointer_id: 1,
                        x: px,
                        y: py,
                    });
                    let _ = ctrl.flush();
                } else if !is_down && state.was_down {
                    state.touch_active = false;
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Up,
                        pointer_id: 1,
                        x: px,
                        y: py,
                    });
                    let _ = ctrl.flush();
                }
            }
        }
        state.was_down = is_down;
        state.was_right_down = is_right_down;
        state.was_middle_down = is_middle_down;

        let cmd_held = window.is_key_down(Key::LeftSuper) || window.is_key_down(Key::RightSuper);
        let ctrl_held = window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl);
        let alt_held = window.is_key_down(Key::LeftAlt) || window.is_key_down(Key::RightAlt);
        let shift_held = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);

        let mut keymap_handled_keys: Vec<Key> = Vec::new();
        if let Some(km) = keymap_state.as_mut() {
            if alt_held && window.is_key_pressed(Key::R, KeyRepeat::No)
                && let Some(ref p) = opts.keymap_path
                && let Ok(src) = fs::read_to_string(p)
                && let Ok(prof) = keymap::KeymapProfile::parse(&src)
            {
                for m in km.release_all() {
                    let _ = ctrl.send_pipelined(&m);
                }
                *km = keymap::KeymapState::new(prof);
                let _ = ctrl.flush();
            }
            let cur_pairs: Vec<(Key, char)> = window
                .get_keys()
                .into_iter()
                .filter_map(|k| minifb_key_char(k).map(|c| (k, c)))
                .collect();
            let cur_chars: Vec<char> = cur_pairs.iter().map(|(_, c)| *c).collect();
            for &(k, ch) in &cur_pairs {
                if !state.prev_keymap_chars.contains(&ch) {
                    if km.profile.toggle_key == ch {
                        for m in km.toggle() {
                            let _ = ctrl.send_pipelined(&m);
                        }
                        keymap_handled_keys.push(k);
                    } else {
                        let msgs = km.on_key(ch, true, eff_w, eff_h);
                        if !msgs.is_empty() {
                            keymap_handled_keys.push(k);
                        }
                        for m in msgs {
                            let _ = ctrl.send_pipelined(&m);
                        }
                    }
                } else if km.enabled {
                    keymap_handled_keys.push(k);
                }
            }
            for &ch in &state.prev_keymap_chars {
                if !cur_chars.contains(&ch) {
                    for m in km.on_key(ch, false, eff_w, eff_h) {
                        let _ = ctrl.send_pipelined(&m);
                    }
                }
            }
            let _ = ctrl.flush();
            state.prev_keymap_chars = cur_chars;
        }

        let repeat = if should_repeat_key(alt_held, cmd_held || ctrl_held, shift_held) {
            KeyRepeat::Yes
        } else {
            KeyRepeat::No
        };
        let mut close_requested = false;
        for k in window.get_keys_pressed(repeat) {
            if keymap_handled_keys.contains(&k) {
                continue;
            }
            if is_window_close_shortcut_os(alt_held, cmd_held, k) {
                close_requested = true;
                break;
            }
            let copy_mod = if cfg!(target_os = "macos") { cmd_held } else { ctrl_held };
            // Clipboard paste: Cmd+V (macOS) / Ctrl+V (Win/Linux) or Alt/Option+V
            if (copy_mod || alt_held) && k == Key::V {
                if let Some(text) = host_clipboard_get() {
                    let _ = ctrl.set_clipboard(&text, true);
                }
                continue;
            }
            // Clipboard copy/cut -> wait briefly so Android updates ClipboardManager before reading
            if copy_mod && (k == Key::C || k == Key::X) {
                let keycode = if k == Key::C { 31 } else { 52 };
                let _ = ctrl.send_pipelined(&ControlMsg::InjectKeyMeta {
                    keycode,
                    metastate: META_CTRL_ON,
                });
                let _ = ctrl.flush();
                thread::sleep(Duration::from_millis(120));
                if let Ok(text) = ctrl.get_clipboard()
                    && !text.is_empty()
                {
                    host_clipboard_set(&text);
                }
                continue;
            }
            // Option (Alt) = scrcpy device control shortcuts (never conflicts with Cmd+S/B/P/O/H/N in apps)
            if alt_held {
                if k == Key::Up {
                    let _ = ctrl.inject_key(24);
                    continue;
                }
                if k == Key::Down {
                    let _ = ctrl.inject_key(25);
                    continue;
                }
                let sc = match k {
                    Key::O => match_shortcut(true, shift_held, 'o'),
                    Key::H => match_shortcut(true, shift_held, 'h'),
                    Key::B => match_shortcut(true, shift_held, 'b'),
                    Key::S => match_shortcut(true, shift_held, 's'),
                    Key::P => match_shortcut(true, shift_held, 'p'),
                    Key::N => match_shortcut(true, shift_held, 'n'),
                    _ => None,
                };
                if let Some(act) = sc {
                    match act {
                        ShortcutAction::ScreenOff => {
                            state.is_screen_off = true;
                            let _ = ctrl.set_display_power(DisplayPowerMode::Off);
                        }
                        ShortcutAction::ScreenOn => {
                            state.is_screen_off = false;
                            let _ = ctrl.set_display_power(DisplayPowerMode::On);
                        }
                        ShortcutAction::Home => { let _ = ctrl.inject_key(3); }
                        ShortcutAction::Back => { let _ = ctrl.inject_key(4); }
                        ShortcutAction::AppSwitch => { let _ = ctrl.inject_key(187); }
                        ShortcutAction::Power => { let _ = ctrl.inject_key(26); }
                        ShortcutAction::ExpandNotifications => {
                            let adb_bg = adb.clone();
                            let serial_bg = serial.to_owned();
                            thread::spawn(move || {
                                let _ = adb_bg.shell(&serial_bg, "cmd statusbar expand-notifications");
                            });
                        }
                        ShortcutAction::CollapseNotifications => {
                            let adb_bg = adb.clone();
                            let serial_bg = serial.to_owned();
                            thread::spawn(move || {
                                let _ = adb_bg.shell(&serial_bg, "cmd statusbar collapse");
                            });
                        }
                    }
                    continue;
                }
            }

            if let Some(code) = map_minifb_key(k) {
                let meta = compute_key_metastate(cmd_held || ctrl_held, shift_held);
                if meta != 0 {
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectKeyMeta {
                        keycode: code,
                        metastate: meta,
                    });
                } else {
                    let _ = ctrl.send_pipelined(&ControlMsg::InjectKeyFast { keycode: code });
                }
                let _ = ctrl.flush();
            }
        }

    close_requested
}
