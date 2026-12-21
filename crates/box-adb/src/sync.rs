//! ADB SYNC protocol: stat, send, list and recv.

use std::io::{Read, Write};

use crate::client::AdbClient;
use crate::error::AdbError;

pub const SYNC_MAX_CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub mode: u32,
    pub size: u32,
    pub mtime: u32,
    pub name: String,
}

impl AdbClient {
    /// Query remote file `(mode, size, mtime)` via `sync:STAT`. Returns `None` if missing.
    pub fn sync_stat(
        &self,
        serial: &str,
        remote_path: &str,
    ) -> Result<Option<(u32, u32, u32)>, AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, "sync:")?;

        let path_bytes = remote_path.as_bytes();
        let mut req = Vec::with_capacity(8 + path_bytes.len());
        req.extend_from_slice(b"STAT");
        req.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
        req.extend_from_slice(path_bytes);
        stream.write_all(&req)?;

        let mut resp = [0u8; 16];
        stream.read_exact(&mut resp)?;
        if &resp[0..4] != b"STAT" {
            return Err(AdbError::BadStatus(
                String::from_utf8_lossy(&resp[0..4]).into_owned(),
            ));
        }
        let mode = u32::from_le_bytes([resp[4], resp[5], resp[6], resp[7]]);
        let size = u32::from_le_bytes([resp[8], resp[9], resp[10], resp[11]]);
        let mtime = u32::from_le_bytes([resp[12], resp[13], resp[14], resp[15]]);
        let _ = stream.write_all(b"QUIT\0\0\0\0");

        if mode == 0 && size == 0 && mtime == 0 {
            Ok(None)
        } else {
            Ok(Some((mode, size, mtime)))
        }
    }

    /// Push bytes to `remote_path` via `sync:SEND` in 64 KiB `DATA` chunks.
    pub fn sync_send(
        &self,
        serial: &str,
        remote_path: &str,
        mode: u32,
        mtime: u32,
        data: &[u8],
    ) -> Result<(), AdbError> {
        if remote_path.is_empty() || remote_path.contains(['\0', ',']) {
            return Err(AdbError::BadStatus(
                "invalid remote path for sync_send".to_owned(),
            ));
        }
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, "sync:")?;

        // Ensure regular file bits (never S_IFLNK) while keeping caller permissions.
        let safe_mode = mode & 0o777;
        let spec = format!("{remote_path},{safe_mode}");
        let spec_bytes = spec.as_bytes();
        let mut hdr = Vec::with_capacity(8 + spec_bytes.len());
        hdr.extend_from_slice(b"SEND");
        hdr.extend_from_slice(&(spec_bytes.len() as u32).to_le_bytes());
        hdr.extend_from_slice(spec_bytes);
        stream.write_all(&hdr)?;

        for chunk in data.chunks(SYNC_MAX_CHUNK) {
            let mut pkt = Vec::with_capacity(8 + chunk.len());
            pkt.extend_from_slice(b"DATA");
            pkt.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            pkt.extend_from_slice(chunk);
            stream.write_all(&pkt)?;
        }

        let mut done = [0u8; 8];
        done[0..4].copy_from_slice(b"DONE");
        done[4..8].copy_from_slice(&mtime.to_le_bytes());
        stream.write_all(&done)?;

        let mut resp = [0u8; 8];
        stream.read_exact(&mut resp)?;
        let _ = stream.write_all(b"QUIT\0\0\0\0");

        match &resp[0..4] {
            b"OKAY" => Ok(()),
            b"FAIL" => {
                let msg_len = (u32::from_le_bytes([resp[4], resp[5], resp[6], resp[7]]) as usize).min(64 * 1024);
                let mut msg_buf = vec![0u8; msg_len];
                if msg_len > 0 {
                    stream.read_exact(&mut msg_buf)?;
                }
                Err(AdbError::DeviceFail(
                    String::from_utf8_lossy(&msg_buf).into_owned(),
                ))
            }
            other => Err(AdbError::BadStatus(
                String::from_utf8_lossy(other).into_owned(),
            )),
        }
    }

    /// List directory entries on device via `sync:LIST`.
    pub fn sync_list(&self, serial: &str, remote_dir: &str) -> Result<Vec<DirEntry>, AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, "sync:")?;

        let dir_bytes = remote_dir.as_bytes();
        let mut req = Vec::with_capacity(8 + dir_bytes.len());
        req.extend_from_slice(b"LIST");
        req.extend_from_slice(&(dir_bytes.len() as u32).to_le_bytes());
        req.extend_from_slice(dir_bytes);
        stream.write_all(&req)?;

        let mut entries = Vec::new();
        loop {
            let mut tag = [0u8; 4];
            stream.read_exact(&mut tag)?;
            match &tag {
                b"DENT" => {
                    let mut meta = [0u8; 16];
                    stream.read_exact(&mut meta)?;
                    let mode = u32::from_le_bytes([meta[0], meta[1], meta[2], meta[3]]);
                    let size = u32::from_le_bytes([meta[4], meta[5], meta[6], meta[7]]);
                    let mtime = u32::from_le_bytes([meta[8], meta[9], meta[10], meta[11]]);
                    let name_len = u32::from_le_bytes([meta[12], meta[13], meta[14], meta[15]]) as usize;
                    if name_len > 4096 {
                        return Err(AdbError::PayloadTooLarge(name_len));
                    }
                    let mut name_buf = vec![0u8; name_len];
                    stream.read_exact(&mut name_buf)?;
                    let name = String::from_utf8_lossy(&name_buf).into_owned();
                    entries.push(DirEntry {
                        mode,
                        size,
                        mtime,
                        name,
                    });
                }
                b"DONE" => {
                    let mut pad = [0u8; 16];
                    let _ = stream.read_exact(&mut pad);
                    break;
                }
                b"FAIL" => {
                    let mut len_b = [0u8; 4];
                    stream.read_exact(&mut len_b)?;
                    let len = u32::from_le_bytes(len_b) as usize;
                    if len > 64 * 1024 {
                        return Err(AdbError::PayloadTooLarge(len));
                    }
                    let mut msg = vec![0u8; len];
                    stream.read_exact(&mut msg)?;
                    return Err(AdbError::DeviceFail(
                        String::from_utf8_lossy(&msg).into_owned(),
                    ));
                }
                other => {
                    return Err(AdbError::BadStatus(
                        String::from_utf8_lossy(other).into_owned(),
                    ));
                }
            }
        }
        let _ = stream.write_all(b"QUIT\0\0\0\0");
        Ok(entries)
    }

    /// Pull a remote file's bytes via `sync:RECV`.
    pub fn sync_recv(&self, serial: &str, remote_path: &str) -> Result<Vec<u8>, AdbError> {
        let mut stream = self.open_transport(serial)?;
        Self::send_cmd(&mut stream, "sync:")?;

        let path_bytes = remote_path.as_bytes();
        let mut req = Vec::with_capacity(8 + path_bytes.len());
        req.extend_from_slice(b"RECV");
        req.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
        req.extend_from_slice(path_bytes);
        stream.write_all(&req)?;

        let mut out = Vec::new();
        loop {
            let mut hdr = [0u8; 8];
            stream.read_exact(&mut hdr)?;
            let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
            match &hdr[0..4] {
                b"DATA" => {
                    if len > SYNC_MAX_CHUNK {
                        return Err(AdbError::PayloadTooLarge(len));
                    }
                    let mut chunk = vec![0u8; len];
                    stream.read_exact(&mut chunk)?;
                    out.extend_from_slice(&chunk);
                }
                b"DONE" => break,
                b"FAIL" => {
                    if len > 64 * 1024 {
                        return Err(AdbError::PayloadTooLarge(len));
                    }
                    let mut msg = vec![0u8; len];
                    if len > 0 {
                        stream.read_exact(&mut msg)?;
                    }
                    return Err(AdbError::DeviceFail(
                        String::from_utf8_lossy(&msg).into_owned(),
                    ));
                }
                other => {
                    return Err(AdbError::BadStatus(
                        String::from_utf8_lossy(other).into_owned(),
                    ));
                }
            }
        }
        let _ = stream.write_all(b"QUIT\0\0\0\0");
        Ok(out)
    }
}
