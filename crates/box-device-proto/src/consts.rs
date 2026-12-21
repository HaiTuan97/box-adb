//! Wire constants shared by the host and Android sides.

pub const MAGIC: [u8; 4] = *b"P5RM";
pub const VIDEO_MAGIC: [u8; 4] = *b"P5VD";
pub const AUDIO_MAGIC: [u8; 4] = *b"P5AU";
pub const MAX_FRAME_SIZE: usize = 16 * 1024 * 1024;
