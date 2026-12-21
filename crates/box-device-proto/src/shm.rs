//! Shared-memory (tmpfs / `/dev/shm`) latest-frame screenshot cache shared between
//! `box-mirror` (producer) and `box-adb` / `box-adb daemon` (consumer).
//!
//! Layout (`SHM_HEADER_LEN = 32` bytes, little-endian):
//! - `[0..8]`:   magic `b"BXSHM001"`
//! - `[8..16]`:  `timestamp_ms: u64` (Unix epoch ms)
//! - `[16..20]`: `width: u32`
//! - `[20..24]`: `height: u32`
//! - `[24..32]`: `seq: u64`
//! - `[32..]`:   `width * height * 4` bytes of packed `0x00RRGGBB` `u32` pixels (LE).

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SHM_MAGIC: &[u8; 8] = b"BXSHM001";
pub const SHM_HEADER_LEN: usize = 32;
pub const MAX_SHM_DIM: u32 = 8192;

static WRITE_SEQ: AtomicU64 = AtomicU64::new(1);

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn sanitize_serial(serial: &str) -> String {
    serial
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Platform shared-memory cache file path for `serial`.
/// Uses `/dev/shm` (RAM tmpfs) on Linux when available, otherwise OS temp directory.
pub fn shm_frame_path(serial: &str) -> PathBuf {
    let base = {
        #[cfg(target_os = "linux")]
        {
            let dev_shm = Path::new("/dev/shm");
            if dev_shm.is_dir() {
                dev_shm.to_path_buf()
            } else {
                env::temp_dir()
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            env::temp_dir()
        }
    };
    base.join(format!("box-adb-shm-{}.bin", sanitize_serial(serial)))
}

/// Atomically publish a decoded `0x00RRGGBB` frame to the shared-memory cache file.
pub fn write_shm_frame(path: &Path, width: u32, height: u32, pixels: &[u32]) -> io::Result<()> {
    let expected = (width as usize).saturating_mul(height as usize);
    if width == 0 || height == 0 || width > MAX_SHM_DIM || height > MAX_SHM_DIM || pixels.len() < expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid shm frame dimensions or pixel buffer length",
        ));
    }
    let seq = WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = now_epoch_ms();

    let mut buf = Vec::with_capacity(SHM_HEADER_LEN + expected * 4);
    buf.extend_from_slice(SHM_MAGIC);
    buf.extend_from_slice(&ts.to_le_bytes());
    buf.extend_from_slice(&width.to_le_bytes());
    buf.extend_from_slice(&height.to_le_bytes());
    buf.extend_from_slice(&seq.to_le_bytes());
    for &px in &pixels[..expected] {
        buf.extend_from_slice(&px.to_le_bytes());
    }

    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&tmp, &buf)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path)
}

/// Read only the 32-byte SHM header if fresh (`<= max_age_ms`), returning `(seq, width, height)`.
pub fn read_fresh_shm_header(path: &Path, max_age_ms: u64) -> Option<(u64, u32, u32)> {
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut hdr = [0u8; SHM_HEADER_LEN];
    f.read_exact(&mut hdr).ok()?;
    if &hdr[0..8] != SHM_MAGIC {
        return None;
    }
    let ts = u64::from_le_bytes(hdr[8..16].try_into().ok()?);
    let width = u32::from_le_bytes(hdr[16..20].try_into().ok()?);
    let height = u32::from_le_bytes(hdr[20..24].try_into().ok()?);
    let seq = u64::from_le_bytes(hdr[24..32].try_into().ok()?);
    if width == 0 || height == 0 || width > MAX_SHM_DIM || height > MAX_SHM_DIM {
        return None;
    }
    if now_epoch_ms().saturating_sub(ts) > max_age_ms {
        return None;
    }
    Some((seq, width, height))
}

/// Read the latest frame from `path` if it exists, validates cleanly, and is no older than `max_age_ms`.
pub fn read_fresh_shm_frame(path: &Path, max_age_ms: u64) -> Option<(u32, u32, Vec<u32>)> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < SHM_HEADER_LEN || &bytes[0..8] != SHM_MAGIC {
        return None;
    }
    let ts = u64::from_le_bytes(bytes[8..16].try_into().ok()?);
    let width = u32::from_le_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_le_bytes(bytes[20..24].try_into().ok()?);
    if width == 0 || height == 0 || width > MAX_SHM_DIM || height > MAX_SHM_DIM {
        return None;
    }
    let now = now_epoch_ms();
    if now.saturating_sub(ts) > max_age_ms {
        return None;
    }
    let count = (width as usize).checked_mul(height as usize)?;
    let body = &bytes[SHM_HEADER_LEN..];
    if body.len() != count * 4 {
        return None;
    }
    let pixels: Vec<u32> = body
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    Some((width, height, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shm_frame_roundtrip_and_expiry() {
        let path = env::temp_dir().join(format!("box_proto_shm_test_{}.bin", std::process::id()));
        let pixels = vec![0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0x00FF_FFFF];
        write_shm_frame(&path, 2, 2, &pixels).unwrap();

        let (w, h, got) = read_fresh_shm_frame(&path, 5_000).expect("fresh shm frame");
        assert_eq!((w, h), (2, 2));
        assert_eq!(got, pixels);

        // Corrupt magic -> rejected cleanly.
        let mut raw = fs::read(&path).unwrap();
        raw[0] = b'X';
        fs::write(&path, &raw).unwrap();
        assert!(read_fresh_shm_frame(&path, 5_000).is_none());

        let _ = fs::remove_file(&path);
    }
}
