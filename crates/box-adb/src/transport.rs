//! ADB wire framing and status helpers.

use std::io::{Read, Write};

use crate::error::AdbError;

/// Encode an ADB command frame: 4-byte uppercase ASCII hex length + payload.
pub fn encode_frame(payload: &str) -> Result<Vec<u8>, AdbError> {
    let bytes = payload.as_bytes();
    if bytes.len() > 0xFFFF {
        return Err(AdbError::PayloadTooLarge(bytes.len()));
    }
    let mut out = Vec::with_capacity(4 + bytes.len());
    write!(out, "{:04X}", bytes.len())?;
    out.extend_from_slice(bytes);
    Ok(out)
}

/// Decode a 4-byte ASCII hex length header.
pub fn parse_hex_len(hdr: [u8; 4]) -> Result<usize, AdbError> {
    if !hdr.iter().all(u8::is_ascii_hexdigit) {
        return Err(AdbError::InvalidHexLength(hdr));
    }
    let s = std::str::from_utf8(&hdr).map_err(|_| AdbError::InvalidHexLength(hdr))?;
    usize::from_str_radix(s, 16).map_err(|_| AdbError::InvalidHexLength(hdr))
}

/// Read an `OKAY` / `FAIL` status from an ADB socket.
pub fn read_status(stream: &mut impl Read) -> Result<(), AdbError> {
    let mut status = [0u8; 4];
    stream.read_exact(&mut status)?;
    match &status {
        b"OKAY" => Ok(()),
        b"FAIL" => {
            let msg = read_len_string(stream)?;
            Err(AdbError::DeviceFail(msg))
        }
        _ => Err(AdbError::BadStatus(
            String::from_utf8_lossy(&status).into_owned(),
        )),
    }
}

/// Read a 4-byte-hex-length-prefixed UTF-8 string.
pub fn read_len_string(stream: &mut impl Read) -> Result<String, AdbError> {
    let mut hdr = [0u8; 4];
    stream.read_exact(&mut hdr)?;
    let len = parse_hex_len(hdr)?;
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|_| AdbError::InvalidUtf8)
}
