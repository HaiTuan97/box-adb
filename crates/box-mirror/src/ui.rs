//! On-screen quick bar drawing.

use crate::args::MirrorArgs;
use crate::input::BAR_HEIGHT;
use minifb::{Window, WindowOptions};

pub(crate) fn draw_quick_bar(buf: &mut [u32], width: usize, video_h: usize, screen_is_off: bool) {
    if width == 0 {
        return;
    }

    let colors = [
        0x0026_2B33u32,
        0x002E_3440u32,
        if screen_is_off { 0x003B_82F6 } else { 0x0026_2B33 },
        0x002E_3440u32,
    ];
    let border = 0x004C_566A;
    let offset = video_h * width;
    let bar = &mut buf[offset..offset + BAR_HEIGHT * width];
    let (top, rest) = bar.split_at_mut(width);
    top.fill(border);

    // floor(4x / width) first reaches zone i at ceil(i * width / 4).
    let (row, rest) = rest.split_at_mut(width);
    for (zone, color) in colors.into_iter().enumerate() {
        let start = (zone * width).div_ceil(4);
        let end = ((zone + 1) * width).div_ceil(4);
        let segment = &mut row[start..end];
        if start == 0 {
            segment.fill(color);
        } else if let Some((first, rest)) = segment.split_first_mut() {
            *first = border;
            rest.fill(color);
        }
    }
    for dest in rest.chunks_exact_mut(width) {
        dest.copy_from_slice(row);
    }
}

/// Create the mirror window with the configured title, size and FPS.
pub(crate) fn create_window(opts: &MirrorArgs, serial: &str) -> Result<minifb::Window, String> {
    let title = opts
        .window_title
        .clone()
        .unwrap_or_else(|| format!("{serial} (box-mirror: Back | Home | Screen-Off | Shot)"));
    let mut window = Window::new(
        &title,
        450,
        1005,
        WindowOptions {
            resize: true,
            topmost: opts.always_on_top,
            scale_mode: minifb::ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| e.to_string())?;
    window.set_target_fps(opts.max_fps.unwrap_or(60).max(1));
    Ok(window)
}
