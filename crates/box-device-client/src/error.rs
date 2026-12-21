//! Error type for the remote control client.

use std::fmt;
use std::io;

use box_proto::ProtoError;

#[derive(Debug)]
pub enum RemoteError {
    Io(io::Error),
    Proto(ProtoError),
    Operation(String),
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Proto(e) => write!(f, "protocol error: {e}"),
            Self::Operation(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for RemoteError {}

impl From<io::Error> for RemoteError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<ProtoError> for RemoteError {
    fn from(e: ProtoError) -> Self {
        Self::Proto(e)
    }
}
