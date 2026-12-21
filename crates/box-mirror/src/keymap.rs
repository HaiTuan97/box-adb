//! Custom keyboard mapping (`#712`) for `box-mirror` (`Tap`, `Dpad` WASD, `Swipe`).

use std::collections::{HashMap, HashSet};
use box_proto::{ControlMsg, TouchAction};

#[derive(Debug, Clone)]
pub struct TapBinding {
    pub key: char,
    pub nx: f32,
    pub ny: f32,
    pub pointer_id: u64,
}

#[derive(Debug, Clone)]
pub struct DpadBinding {
    pub up: char,
    pub down: char,
    pub left: char,
    pub right: char,
    pub cx: f32,
    pub cy: f32,
    pub radius: f32,
    pub pointer_id: u64,
}

#[derive(Debug, Clone)]
pub struct KeymapProfile {
    #[allow(dead_code)]
    pub toggle_key: char,
    pub taps: Vec<TapBinding>,
    pub dpad: Option<DpadBinding>,
}

impl KeymapProfile {
    /// Parse a simple line-based keymap profile:
    /// `toggle=<ch>`, `dpad=w,s,a,d,0.2,0.75,0.12`, `tap=<ch>,0.85,0.75`
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut toggle_key = '`';
        let mut taps = Vec::new();
        let mut dpad = None;
        let mut next_pid = 10u64;

        for (line_no, raw) in src.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (k, v) = line
                .split_once('=')
                .ok_or_else(|| format!("line {}: expected key=value", line_no + 1))?;
            match k.trim() {
                "toggle" => {
                    toggle_key = v.trim().chars().next().ok_or("empty toggle key")?;
                }
                "tap" => {
                    let parts: Vec<&str> = v.split(',').map(str::trim).collect();
                    if parts.len() != 3 {
                        return Err(format!("line {}: tap expects key,nx,ny", line_no + 1));
                    }
                    let ch = if parts[0].eq_ignore_ascii_case("space") {
                        ' '
                    } else {
                        parts[0].chars().next().ok_or("empty tap key")?
                    };
                    let nx: f32 = parts[1].parse().map_err(|_| "invalid tap nx")?;
                    let ny: f32 = parts[2].parse().map_err(|_| "invalid tap ny")?;
                    taps.push(TapBinding {
                        key: ch.to_ascii_lowercase(),
                        nx: nx.clamp(0.0, 1.0),
                        ny: ny.clamp(0.0, 1.0),
                        pointer_id: next_pid,
                    });
                    next_pid += 1;
                }
                "dpad" => {
                    let parts: Vec<&str> = v.split(',').map(str::trim).collect();
                    if parts.len() != 7 {
                        return Err(format!(
                            "line {}: dpad expects up,down,left,right,cx,cy,radius",
                            line_no + 1
                        ));
                    }
                    let c = |s: &str| s.chars().next().map(|ch| ch.to_ascii_lowercase()).ok_or("empty dpad key");
                    dpad = Some(DpadBinding {
                        up: c(parts[0])?,
                        down: c(parts[1])?,
                        left: c(parts[2])?,
                        right: c(parts[3])?,
                        cx: parts[4].parse::<f32>().map_err(|_| "invalid cx")?.clamp(0.0, 1.0),
                        cy: parts[5].parse::<f32>().map_err(|_| "invalid cy")?.clamp(0.0, 1.0),
                        radius: parts[6].parse::<f32>().map_err(|_| "invalid radius")?.clamp(0.01, 0.5),
                        pointer_id: 2,
                    });
                }
                other => return Err(format!("unknown keymap directive: {other}")),
            }
        }
        Ok(Self {
            toggle_key,
            taps,
            dpad,
        })
    }
}

pub struct KeymapState {
    pub enabled: bool,
    pub profile: KeymapProfile,
    held_taps: HashMap<char, (u64, i32, i32)>,
    dpad_held: HashSet<char>,
    dpad_active: Option<(i32, i32)>,
}

impl KeymapState {
    pub fn new(profile: KeymapProfile) -> Self {
        Self {
            enabled: true,
            profile,
            held_taps: HashMap::new(),
            dpad_held: HashSet::new(),
            dpad_active: None,
        }
    }

    /// Toggle keymap mode; when disabling, releases all held pointers cleanly.
    pub fn toggle(&mut self) -> Vec<ControlMsg> {
        if self.enabled {
            self.enabled = false;
            self.release_all()
        } else {
            self.enabled = true;
            Vec::new()
        }
    }

    pub fn release_all(&mut self) -> Vec<ControlMsg> {
        let mut out = Vec::new();
        for (_ch, (pid, x, y)) in self.held_taps.drain() {
            out.push(ControlMsg::InjectTouchFast {
                action: TouchAction::Up,
                pointer_id: pid,
                x,
                y,
            });
        }
        self.dpad_held.clear();
        if let Some((lx, ly)) = self.dpad_active.take()
            && let Some(ref dp) = self.profile.dpad
        {
            out.push(ControlMsg::InjectTouchFast {
                action: TouchAction::Up,
                pointer_id: dp.pointer_id,
                x: lx,
                y: ly,
            });
        }
        out
    }

    pub fn on_key(&mut self, ch: char, down: bool, phys_w: f32, phys_h: f32) -> Vec<ControlMsg> {
        if !self.enabled {
            return Vec::new();
        }
        let ch = ch.to_ascii_lowercase();
        let mut out = Vec::new();

        if let Some(ref dp) = self.profile.dpad
            && (ch == dp.up || ch == dp.down || ch == dp.left || ch == dp.right)
        {
            if down {
                self.dpad_held.insert(ch);
            } else {
                self.dpad_held.remove(&ch);
            }
            let mut dx = 0.0f32;
            let mut dy = 0.0f32;
            if self.dpad_held.contains(&dp.up) { dy -= 1.0; }
            if self.dpad_held.contains(&dp.down) { dy += 1.0; }
            if self.dpad_held.contains(&dp.left) { dx -= 1.0; }
            if self.dpad_held.contains(&dp.right) { dx += 1.0; }

            if dx == 0.0 && dy == 0.0 {
                if let Some((lx, ly)) = self.dpad_active.take() {
                    out.push(ControlMsg::InjectTouchFast {
                        action: TouchAction::Up,
                        pointer_id: dp.pointer_id,
                        x: lx,
                        y: ly,
                    });
                }
            } else {
                let len = (dx * dx + dy * dy).sqrt();
                let nx = (dp.cx + (dx / len) * dp.radius).clamp(0.0, 1.0);
                let ny = (dp.cy + (dy / len) * dp.radius).clamp(0.0, 1.0);
                let tx = (nx * phys_w).clamp(0.0, phys_w - 1.0) as i32;
                let ty = (ny * phys_h).clamp(0.0, phys_h - 1.0) as i32;
                if self.dpad_active.is_none() {
                    let cx = (dp.cx * phys_w) as i32;
                    let cy = (dp.cy * phys_h) as i32;
                    out.push(ControlMsg::InjectTouchFast {
                        action: TouchAction::Down,
                        pointer_id: dp.pointer_id,
                        x: cx,
                        y: cy,
                    });
                }
                out.push(ControlMsg::InjectTouchFast {
                    action: TouchAction::Move,
                    pointer_id: dp.pointer_id,
                    x: tx,
                    y: ty,
                });
                self.dpad_active = Some((tx, ty));
            }
            return out;
        }

        if let Some(tap) = self.profile.taps.iter().find(|t| t.key == ch) {
            let tx = (tap.nx * phys_w).clamp(0.0, phys_w - 1.0) as i32;
            let ty = (tap.ny * phys_h).clamp(0.0, phys_h - 1.0) as i32;
            if down && !self.held_taps.contains_key(&ch) {
                self.held_taps.insert(ch, (tap.pointer_id, tx, ty));
                out.push(ControlMsg::InjectTouchFast {
                    action: TouchAction::Down,
                    pointer_id: tap.pointer_id,
                    x: tx,
                    y: ty,
                });
            } else if !down && let Some((pid, lx, ly)) = self.held_taps.remove(&ch) {
                out.push(ControlMsg::InjectTouchFast {
                    action: TouchAction::Up,
                    pointer_id: pid,
                    x: lx,
                    y: ly,
                });
            }
        }
        out
    }
}

/// Load and parse an optional keymap profile from disk.
pub(crate) fn load_keymap(path: Option<&str>) -> Result<Option<KeymapState>, String> {
    match path {
        Some(p) => {
            let src = std::fs::read_to_string(p).map_err(|e| format!("read keymap {p}: {e}"))?;
            let prof = KeymapProfile::parse(&src)
                .map_err(|e| format!("parse keymap {p}: {e}"))?;
            Ok(Some(KeymapState::new(prof)))
        }
        None => Ok(None),
    }
}
