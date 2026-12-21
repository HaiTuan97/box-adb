//! ADB error type.

use std::fmt;
use std::io;

#[derive(Debug)]
pub enum AdbError {
    Io(io::Error),
    InvalidHexLength([u8; 4]),
    PayloadTooLarge(usize),
    BadStatus(String),
    DeviceFail(String),
    Config(String),
    InvalidUtf8,
}

impl fmt::Display for AdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::InvalidHexLength(b) => write!(f, "invalid 4-byte hex length: {b:?}"),
            Self::PayloadTooLarge(n) => write!(f, "ADB payload too large: {n} bytes"),
            Self::BadStatus(s) => write!(f, "unexpected ADB status: {s}"),
            Self::DeviceFail(msg) => write!(f, "ADB error: {msg}"),
            Self::Config(msg) => write!(f, "configuration error: {msg}"),
            Self::InvalidUtf8 => write!(f, "invalid UTF-8 in ADB response"),
        }
    }
}

impl std::error::Error for AdbError {}

impl From<io::Error> for AdbError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}
