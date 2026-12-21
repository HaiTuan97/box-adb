//! Fast host-side JPEG encoding from `box-mirror`'s shared-memory frame cache,
//! with 32-byte header `seq` cache so unchanged frames return in <1 ms.

use std::fs;
use std::io::Cursor;
use std::sync::{Mutex, OnceLock};

use box_proto::shm::{SHM_HEADER_LEN, read_fresh_shm_header, shm_frame_path};
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};

struct CachedJpeg {
    serial: String,
    seq: u64,
    width: u32,
    height: u32,
    jpeg: Vec<u8>,
}

static JPEG_CACHE: OnceLock<Mutex<Option<CachedJpeg>>> = OnceLock::new();

/// Read a fresh `box-mirror` SHM frame for `serial` and encode it to JPEG on the host CPU.
/// If the SHM header `seq` matches the last encoded frame, returns the cached JPEG in <1 ms.
pub fn read_fresh_jpeg(serial: &str, max_age_ms: u64) -> Option<(u32, u32, Vec<u8>)> {
    let path = shm_frame_path(serial);
    let (seq, w, h) = read_fresh_shm_header(&path, max_age_ms)?;

    let cache = JPEG_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock()
        && let Some(ref entry) = *guard
        && entry.serial == serial
        && entry.seq == seq
        && entry.width == w
        && entry.height == h
    {
        return Some((w, h, entry.jpeg.clone()));
    }

    let bytes = fs::read(&path).ok()?;
    let expected_pixels = (w as usize).checked_mul(h as usize)?;
    let body = bytes.get(SHM_HEADER_LEN..)?;
    if body.len() != expected_pixels * 4 {
        return None;
    }

    let mut rgb = Vec::with_capacity(expected_pixels * 3);
    for px in body.as_chunks::<4>().0 {
        // Little-endian 0x00RRGGBB -> [B, G, R, 0]
        rgb.push(px[2]);
        rgb.push(px[1]);
        rgb.push(px[0]);
    }
    let mut jpeg = Vec::new();
    let enc = JpegEncoder::new_with_quality(Cursor::new(&mut jpeg), 85);
    enc.write_image(&rgb, w, h, ColorType::Rgb8.into()).ok()?;

    if let Ok(mut guard) = cache.lock() {
        *guard = Some(CachedJpeg {
            serial: serial.to_owned(),
            seq,
            width: w,
            height: h,
            jpeg: jpeg.clone(),
        });
    }
    Some((w, h, jpeg))
}
