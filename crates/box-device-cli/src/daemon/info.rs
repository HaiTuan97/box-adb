//! Daemon info file: locate, write, read and field escaping.

use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};

use box_adb::default_alias_path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn daemon_info_path() -> PathBuf {
    default_alias_path()
        .parent()
        .map(|p| p.join("daemon.info"))
        .unwrap_or_else(|| PathBuf::from(".box-adb-daemon.info"))
}

pub(crate) fn generate_auth_token() -> String {
    #[cfg(unix)]
    {
        use std::io::Read;
        let mut bytes = [0u8; 16];
        if let Ok(mut f) = fs::File::open("/dev/urandom") {
            if f.read_exact(&mut bytes).is_ok() {
                return bytes.iter().map(|b| format!("{b:02x}")).collect();
            }
        }
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u64;
    let h1 = {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(stamp);
        h.write_u64(pid);
        h.finish()
    };
    let h2 = {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(h1 ^ 0x9E37_79B9_7F4A_7C15);
        h.write_u128(stamp.rotate_left(17));
        h.finish()
    };
    format!("{h1:016x}{h2:016x}")
}

pub(crate) fn write_daemon_info(path: &Path, port: u16, token: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("info.tmp");
    let content = format!("{port} {token} {}\n", std::process::id());
    fs::write(&tmp, &content).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn read_daemon_info(path: &Path) -> Option<(u16, String, u32)> {
    let raw = fs::read_to_string(path).ok()?;
    let mut parts = raw.split_whitespace();
    let port: u16 = parts.next()?.parse().ok()?;
    let token = parts.next()?.to_owned();
    let pid: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    if token.is_empty() {
        return None;
    }
    Some((port, token, pid))
}

pub(crate) fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn unescape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
