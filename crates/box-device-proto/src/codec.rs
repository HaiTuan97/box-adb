//! Shared codec helpers, packet types and size contracts.

use std::fmt;

use crate::consts::{AUDIO_MAGIC, MAX_FRAME_SIZE, VIDEO_MAGIC};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtoError {
    InvalidMagic,
    Truncated,
    Oversized(usize),
    UnknownTag(u8),
    InvalidUtf8,
    InvalidDimensions,
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "invalid frame magic"),
            Self::Truncated => write!(f, "truncated frame"),
            Self::Oversized(n) => write!(f, "oversized frame: {n} bytes"),
            Self::UnknownTag(t) => write!(f, "unknown message tag: {t:#x}"),
            Self::InvalidUtf8 => write!(f, "invalid UTF-8 payload"),
            Self::InvalidDimensions => write!(f, "invalid frame dimensions or max_size"),
        }
    }
}

impl std::error::Error for ProtoError {}

pub(crate) fn read_i32(slice: &[u8]) -> Result<i32, ProtoError> {
    let arr: [u8; 4] = slice
        .get(0..4)
        .ok_or(ProtoError::Truncated)?
        .try_into()
        .map_err(|_| ProtoError::Truncated)?;
    Ok(i32::from_be_bytes(arr))
}

pub(crate) fn read_u32(slice: &[u8]) -> Result<u32, ProtoError> {
    let arr: [u8; 4] = slice
        .get(0..4)
        .ok_or(ProtoError::Truncated)?
        .try_into()
        .map_err(|_| ProtoError::Truncated)?;
    Ok(u32::from_be_bytes(arr))
}

pub(crate) fn read_u64(slice: &[u8]) -> Result<u64, ProtoError> {
    let arr: [u8; 8] = slice
        .get(0..8)
        .ok_or(ProtoError::Truncated)?
        .try_into()
        .map_err(|_| ProtoError::Truncated)?;
    Ok(u64::from_be_bytes(arr))
}

pub(crate) fn read_prefixed_slice(body: &[u8], len_offset: usize) -> Result<&[u8], ProtoError> {
    let len_end = len_offset.checked_add(4).ok_or(ProtoError::Truncated)?;
    let len_bytes = body.get(len_offset..len_end).ok_or(ProtoError::Truncated)?;
    let len = read_u32(len_bytes)? as usize;
    if len > MAX_FRAME_SIZE {
        return Err(ProtoError::Oversized(len));
    }
    let payload_end = len_end.checked_add(len).ok_or(ProtoError::Oversized(len))?;
    body.get(len_end..payload_end).ok_or(ProtoError::Truncated)
}

/// Scale static image `(w, h)` so `max(w, h) <= max_size` (`0` = unlimited) and both edges >= 1 px.
pub fn scale_image_for_max_size(w: u16, h: u16, max_size: u16) -> Result<(u16, u16), ProtoError> {
    if w == 0 || h == 0 {
        return Err(ProtoError::InvalidDimensions);
    }
    if max_size == 0 || (w <= max_size && h <= max_size) {
        return Ok((w, h));
    }
    let (sw, sh) = if w >= h {
        let nw = max_size;
        let nh = ((u32::from(h) * u32::from(max_size)) / u32::from(w)) as u16;
        (nw.max(1), nh.max(1))
    } else {
        let nh = max_size;
        let nw = ((u32::from(w) * u32::from(max_size)) / u32::from(h)) as u16;
        (nw.max(1), nh.max(1))
    };
    Ok((sw, sh))
}

/// Scale video `(w, h)` with codec alignment (>= 16 px); rejects impossible `max_size` (`1..16`).
pub fn scale_video_for_max_size(w: u16, h: u16, max_size: u16) -> Result<(u16, u16), ProtoError> {
    if w < 16 || h < 16 || (max_size > 0 && max_size < 16) {
        return Err(ProtoError::InvalidDimensions);
    }
    if max_size == 0 || (w <= max_size && h <= max_size) {
        return Ok((w & !1, h & !1));
    }
    let (sw, sh) = if w >= h {
        let nw = max_size;
        let nh = ((u32::from(h) * u32::from(max_size)) / u32::from(w)) as u16;
        (nw, nh)
    } else {
        let nh = max_size;
        let nw = ((u32::from(w) * u32::from(max_size)) / u32::from(h)) as u16;
        (nw, nh)
    };
    let aw = sw & !7;
    let ah = sh & !7;
    if aw < 16 || ah < 16 {
        return Err(ProtoError::InvalidDimensions);
    }
    Ok((aw, ah))
}

/// Scale `(w, h)` so `max(w, h) <= max_size` while keeping aspect ratio and alignment.
pub fn scale_for_max_size(w: u16, h: u16, max_size: u16) -> (u16, u16) {
    scale_video_for_max_size(w, h, max_size).unwrap_or((16, 16))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiNodeBin {
    pub id: String,
    pub text: String,
    pub desc: String,
    pub clickable: bool,
    pub bounds: [i32; 4],
}

#[derive(Debug, PartialEq, Eq)]
pub struct UiSnapshot {
    pub active_package: Option<String>,
    pub nodes: Vec<UiNodeBin>,
}

/// Decode a two-byte package length, UTF-8 package name and the regular P5UI tree.
pub fn decode_ui_snapshot(buf: &[u8]) -> Result<UiSnapshot, ProtoError> {
    let (len, rest) = buf.split_first_chunk::<2>().ok_or(ProtoError::Truncated)?;
    let (package, nodes) = rest
        .split_at_checked(usize::from(u16::from_be_bytes(*len)))
        .ok_or(ProtoError::Truncated)?;
    let package = std::str::from_utf8(package).map_err(|_| ProtoError::InvalidUtf8)?;
    Ok(UiSnapshot {
        active_package: (!package.is_empty()).then(|| package.to_owned()),
        nodes: decode_ui_bin(nodes)?,
    })
}

/// Decode compact binary `P5UI` node list emitted by `Server.getUiTreeBin()`.
pub fn decode_ui_bin(mut buf: &[u8]) -> Result<Vec<UiNodeBin>, ProtoError> {
    fn take<const N: usize>(buf: &mut &[u8]) -> Result<[u8; N], ProtoError> {
        let (bytes, tail) = buf.split_first_chunk::<N>().ok_or(ProtoError::Truncated)?;
        *buf = tail;
        Ok(*bytes)
    }

    fn read_str(buf: &mut &[u8]) -> Result<String, ProtoError> {
        let len = u16::from_be_bytes(take::<2>(buf)?) as usize;
        let (bytes, tail) = buf.split_at_checked(len).ok_or(ProtoError::Truncated)?;
        *buf = tail;
        Ok(std::str::from_utf8(bytes)
            .map_err(|_| ProtoError::InvalidUtf8)?
            .to_owned())
    }

    let count = u16::from_be_bytes(take::<2>(&mut buf)?) as usize;
    // Each node has 17 fixed bytes and three 2-byte string lengths.
    let mut out = Vec::with_capacity(count.min(buf.len() / 23));
    for _ in 0..count {
        let fixed = take::<17>(&mut buf)?;
        let bounds = [
            i32::from_be_bytes(fixed[1..5].try_into().unwrap()),
            i32::from_be_bytes(fixed[5..9].try_into().unwrap()),
            i32::from_be_bytes(fixed[9..13].try_into().unwrap()),
            i32::from_be_bytes(fixed[13..17].try_into().unwrap()),
        ];
        let id = read_str(&mut buf)?;
        let text = read_str(&mut buf)?;
        let desc = read_str(&mut buf)?;
        out.push(UiNodeBin {
            id,
            text,
            desc,
            clickable: fixed[0] != 0,
            bounds,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPacket {
    pub sample_rate: u32,
    pub channels: u8,
    pub pts_us: u64,
    pub payload: Vec<u8>,
}

impl AudioPacket {
    /// Encode as `AUDIO_MAGIC (4) | sample_rate (4) | channels (1) | pts_us (8) | len (4) | payload`.
    pub fn encode(&self) -> Result<Vec<u8>, ProtoError> {
        if self.payload.len() > MAX_FRAME_SIZE {
            return Err(ProtoError::Oversized(self.payload.len()));
        }
        let len = u32::try_from(self.payload.len())
            .map_err(|_| ProtoError::Oversized(self.payload.len()))?;
        let mut out = Vec::with_capacity(21 + self.payload.len());
        out.extend_from_slice(&AUDIO_MAGIC);
        out.extend_from_slice(&self.sample_rate.to_be_bytes());
        out.push(self.channels);
        out.extend_from_slice(&self.pts_us.to_be_bytes());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&self.payload);
        Ok(out)
    }

    pub fn decode_header(hdr: &[u8; 21]) -> Result<(u32, u8, u64, usize), ProtoError> {
        if hdr[0..4] != AUDIO_MAGIC {
            return Err(ProtoError::InvalidMagic);
        }
        let sample_rate = read_u32(&hdr[4..8])?;
        let channels = hdr[8];
        let pts_us = read_u64(&hdr[9..17])?;
        let len = read_u32(&hdr[17..21])? as usize;
        if len > MAX_FRAME_SIZE {
            return Err(ProtoError::Oversized(len));
        }
        Ok((sample_rate, channels, pts_us, len))
    }

    pub fn decode(frame: &[u8]) -> Result<Self, ProtoError> {
        let hdr: &[u8; 21] = frame.get(0..21).and_then(|s| s.try_into().ok()).ok_or(ProtoError::Truncated)?;
        let (sample_rate, channels, pts_us, len) = Self::decode_header(hdr)?;
        if frame.len() < 21 + len {
            return Err(ProtoError::Truncated);
        }
        Ok(Self {
            sample_rate,
            channels,
            pts_us,
            payload: frame[21..21 + len].to_vec(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPacket {
    pub width: u16,
    pub height: u16,
    pub pts_us: u64,
    pub is_config: bool,
    pub is_keyframe: bool,
    pub payload: Vec<u8>,
}

impl VideoPacket {
    /// Encode as `VIDEO_MAGIC (4) | width (2) | height (2) | pts_us (8) | flags (1) | len (4) | payload`.
    pub fn encode(&self) -> Result<Vec<u8>, ProtoError> {
        if self.payload.len() > MAX_FRAME_SIZE {
            return Err(ProtoError::Oversized(self.payload.len()));
        }
        let flags = u8::from(self.is_config) | (u8::from(self.is_keyframe) << 1);
        let len = u32::try_from(self.payload.len())
            .map_err(|_| ProtoError::Oversized(self.payload.len()))?;
        let mut out = Vec::with_capacity(21 + self.payload.len());
        out.extend_from_slice(&VIDEO_MAGIC);
        out.extend_from_slice(&self.width.to_be_bytes());
        out.extend_from_slice(&self.height.to_be_bytes());
        out.extend_from_slice(&self.pts_us.to_be_bytes());
        out.push(flags);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&self.payload);
        Ok(out)
    }

    pub fn decode_header(hdr: &[u8; 21]) -> Result<(u16, u16, u64, bool, bool, usize), ProtoError> {
        if hdr[0..4] != VIDEO_MAGIC {
            return Err(ProtoError::InvalidMagic);
        }
        let width = u16::from_be_bytes([hdr[4], hdr[5]]);
        let height = u16::from_be_bytes([hdr[6], hdr[7]]);
        let pts_us = read_u64(&hdr[8..16])?;
        let flags = hdr[16];
        let is_config = (flags & 0x01) != 0;
        let is_keyframe = (flags & 0x02) != 0;
        let len = read_u32(&hdr[17..21])? as usize;
        if len > MAX_FRAME_SIZE {
            return Err(ProtoError::Oversized(len));
        }
        Ok((width, height, pts_us, is_config, is_keyframe, len))
    }

    pub fn decode(frame: &[u8]) -> Result<Self, ProtoError> {
        let hdr: &[u8; 21] = frame.get(0..21).and_then(|s| s.try_into().ok()).ok_or(ProtoError::Truncated)?;
        let (width, height, pts_us, is_config, is_keyframe, len) = Self::decode_header(hdr)?;
        if frame.len() < 21 + len {
            return Err(ProtoError::Truncated);
        }
        Ok(Self {
            width,
            height,
            pts_us,
            is_config,
            is_keyframe,
            payload: frame[21..21 + len].to_vec(),
        })
    }
}
