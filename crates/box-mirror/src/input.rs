//! Keyboard, mouse and touch gesture mapping.




pub(crate) const BAR_HEIGHT: usize = 48;
pub(crate) const META_SHIFT_ON: i32 = 0x1;
pub(crate) const META_CTRL_ON: i32 = 0x1000;

pub(crate) fn compute_key_metastate(ctrl_or_cmd: bool, shift: bool) -> i32 {
    let mut meta = 0;
    if ctrl_or_cmd {
        meta |= META_CTRL_ON;
    }
    if shift {
        meta |= META_SHIFT_ON;
    }
    meta
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn is_window_close_shortcut(cmd_held: bool, key: minifb::Key) -> bool {
    cmd_held && matches!(key, minifb::Key::Q | minifb::Key::W)
}

pub(crate) fn is_window_close_shortcut_os(alt_held: bool, cmd_held: bool, key: minifb::Key) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = alt_held;
        is_window_close_shortcut(cmd_held, key)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = cmd_held;
        alt_held && key == minifb::Key::F4
    }
}

pub(crate) fn should_repeat_key(alt_held: bool, cmd_or_ctrl_held: bool, _shift_held: bool) -> bool {
    !alt_held && !cmd_or_ctrl_held
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuickAction {
    Back,
    Home,
    ToggleScreen,
    Screenshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShortcutAction {
    ScreenOff,
    ScreenOn,
    Home,
    Back,
    AppSwitch,
    Power,
    ExpandNotifications,
    CollapseNotifications,
}

pub(crate) fn quick_bar_hit_test(nx: f32, ny: f32, total_h: usize) -> Option<QuickAction> {
    let bar_start = (total_h.saturating_sub(BAR_HEIGHT)) as f32 / total_h.max(1) as f32;
    if ny < bar_start {
        return None;
    }
    if nx < 0.25 {
        Some(QuickAction::Back)
    } else if nx < 0.50 {
        Some(QuickAction::Home)
    } else if nx < 0.75 {
        Some(QuickAction::ToggleScreen)
    } else {
        Some(QuickAction::Screenshot)
    }
}

pub(crate) fn match_shortcut(mod_held: bool, shift_held: bool, key_code: char) -> Option<ShortcutAction> {
    if !mod_held {
        return None;
    }
    match (key_code, shift_held) {
        ('o', false) => Some(ShortcutAction::ScreenOff),
        ('o', true) => Some(ShortcutAction::ScreenOn),
        ('h', _) => Some(ShortcutAction::Home),
        ('b', _) => Some(ShortcutAction::Back),
        ('s', _) => Some(ShortcutAction::AppSwitch),
        ('p', _) => Some(ShortcutAction::Power),
        ('n', false) => Some(ShortcutAction::ExpandNotifications),
        ('n', true) => Some(ShortcutAction::CollapseNotifications),
        _ => None,
    }
}

pub fn pinch_points(cx: i32, cy: i32, half_span: i32, phys_w: i32, phys_h: i32) -> ((i32, i32), (i32, i32)) {
    let p1x = (cx - half_span).clamp(0, phys_w.saturating_sub(1));
    let p1y = (cy - half_span).clamp(0, phys_h.saturating_sub(1));
    let p2x = (cx + half_span).clamp(0, phys_w.saturating_sub(1));
    let p2y = (cy + half_span).clamp(0, phys_h.saturating_sub(1));
    ((p1x, p1y), (p2x, p2y))
}

pub(crate) fn map_minifb_key(k: minifb::Key) -> Option<i32> {
    use minifb::Key;
    match k {
        Key::A => Some(29), Key::B => Some(30), Key::C => Some(31), Key::D => Some(32),
        Key::E => Some(33), Key::F => Some(34), Key::G => Some(35), Key::H => Some(36),
        Key::I => Some(37), Key::J => Some(38), Key::K => Some(39), Key::L => Some(40),
        Key::M => Some(41), Key::N => Some(42), Key::O => Some(43), Key::P => Some(44),
        Key::Q => Some(45), Key::R => Some(46), Key::S => Some(47), Key::T => Some(48),
        Key::U => Some(49), Key::V => Some(50), Key::W => Some(51), Key::X => Some(52),
        Key::Y => Some(53), Key::Z => Some(54),
        Key::Key0 => Some(7), Key::Key1 => Some(8), Key::Key2 => Some(9), Key::Key3 => Some(10),
        Key::Key4 => Some(11), Key::Key5 => Some(12), Key::Key6 => Some(13), Key::Key7 => Some(14),
        Key::Key8 => Some(15), Key::Key9 => Some(16),
        Key::Space => Some(62),
        Key::Tab => Some(61),
        Key::Enter => Some(66),
        Key::Backspace => Some(67),
        Key::Delete => Some(112),
        Key::Escape => Some(111),
        Key::Up => Some(19),
        Key::Down => Some(20),
        Key::Left => Some(21),
        Key::Right => Some(22),
        Key::Comma => Some(55),
        Key::Period => Some(56),
        Key::Backquote => Some(68),
        Key::Minus => Some(69),
        Key::Equal => Some(70),
        Key::LeftBracket => Some(71),
        Key::RightBracket => Some(72),
        Key::Backslash => Some(73),
        Key::Semicolon => Some(74),
        Key::Apostrophe => Some(75),
        Key::Slash => Some(76),
        _ => None,
    }
}

pub(crate) fn minifb_key_char(k: minifb::Key) -> Option<char> {
    use minifb::Key;
    Some(match k {
        Key::A => 'a', Key::B => 'b', Key::C => 'c', Key::D => 'd', Key::E => 'e',
        Key::F => 'f', Key::G => 'g', Key::H => 'h', Key::I => 'i', Key::J => 'j',
        Key::K => 'k', Key::L => 'l', Key::M => 'm', Key::N => 'n', Key::O => 'o',
        Key::P => 'p', Key::Q => 'q', Key::R => 'r', Key::S => 's', Key::T => 't',
        Key::U => 'u', Key::V => 'v', Key::W => 'w', Key::X => 'x', Key::Y => 'y',
        Key::Z => 'z',
        Key::Key0 => '0', Key::Key1 => '1', Key::Key2 => '2', Key::Key3 => '3', Key::Key4 => '4',
        Key::Key5 => '5', Key::Key6 => '6', Key::Key7 => '7', Key::Key8 => '8', Key::Key9 => '9',
        Key::Space => ' ',
        Key::Backquote => '`',
        Key::Tab => '\t',
        _ => return None,
    })
}
