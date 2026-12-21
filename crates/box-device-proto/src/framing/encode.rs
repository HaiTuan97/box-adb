//! Frame encoding for control messages.

use crate::consts::{MAGIC, MAX_FRAME_SIZE};
use crate::msg::ControlMsg;
use crate::ProtoError;

impl ControlMsg {
    /// Encode as a length-prefixed frame: `MAGIC (4) | len_be (4) | tag (1) | payload`.
    pub fn encode_frame(&self) -> Result<Vec<u8>, ProtoError> {
        let mut frame = Vec::with_capacity(64);
        frame.extend_from_slice(&MAGIC);
        frame.extend_from_slice(&[0u8; 4]);
        let body = &mut frame;
        match self {
            Self::Ping(seq) => {
                body.push(0x01);
                body.extend_from_slice(&seq.to_be_bytes());
            }
            Self::Pong(seq) => {
                body.push(0x02);
                body.extend_from_slice(&seq.to_be_bytes());
            }
            Self::SetDisplayPower(mode) => {
                body.push(0x03);
                body.push(*mode as u8);
            }
            Self::SetClipboard { text, paste } => {
                body.push(0x04);
                body.push(u8::from(*paste));
                let bytes = text.as_bytes();
                let len = u32::try_from(bytes.len()).map_err(|_| ProtoError::Oversized(bytes.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(bytes);
            }
            Self::InjectTouch {
                action,
                pointer_id,
                x,
                y,
            } => {
                body.push(0x05);
                body.push(*action as u8);
                body.extend_from_slice(&pointer_id.to_be_bytes());
                body.extend_from_slice(&x.to_be_bytes());
                body.extend_from_slice(&y.to_be_bytes());
            }
            Self::InjectKey { keycode } => {
                body.push(0x06);
                body.extend_from_slice(&keycode.to_be_bytes());
            }
            Self::GetUiTree => {
                body.push(0x07);
            }
            Self::InjectTouchFast {
                action,
                pointer_id,
                x,
                y,
            } => {
                body.push(0x08);
                body.push(*action as u8);
                body.extend_from_slice(&pointer_id.to_be_bytes());
                body.extend_from_slice(&x.to_be_bytes());
                body.extend_from_slice(&y.to_be_bytes());
            }
            Self::InjectKeyFast { keycode } => {
                body.push(0x09);
                body.extend_from_slice(&keycode.to_be_bytes());
            }
            Self::UiTreeData(json) => {
                body.push(0x0A);
                let bytes = json.as_bytes();
                let len = u32::try_from(bytes.len()).map_err(|_| ProtoError::Oversized(bytes.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(bytes);
            }
            Self::InjectScroll {
                x,
                y,
                hscroll,
                vscroll,
            } => {
                body.push(0x0B);
                body.extend_from_slice(&x.to_be_bytes());
                body.extend_from_slice(&y.to_be_bytes());
                body.extend_from_slice(&hscroll.to_be_bytes());
                body.extend_from_slice(&vscroll.to_be_bytes());
            }
            Self::InjectKeyMeta { keycode, metastate } => {
                body.push(0x0C);
                body.extend_from_slice(&keycode.to_be_bytes());
                body.extend_from_slice(&metastate.to_be_bytes());
            }
            Self::DeviceClipboard { seq, text } => {
                body.push(0x0D);
                body.extend_from_slice(&seq.to_be_bytes());
                let bytes = text.as_bytes();
                let len = u32::try_from(bytes.len()).map_err(|_| ProtoError::Oversized(bytes.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(bytes);
            }
            Self::FindUiNode { query } => {
                body.push(0x0E);
                let bytes = query.as_bytes();
                let len = u32::try_from(bytes.len()).map_err(|_| ProtoError::Oversized(bytes.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(bytes);
            }
            Self::GetFrame {
                max_size,
                format,
                quality,
            } => {
                body.push(0x0F);
                body.extend_from_slice(&max_size.to_be_bytes());
                body.push(*format as u8);
                body.push(*quality);
            }
            Self::FrameData {
                width,
                height,
                format,
                data,
            } => {
                body.push(0x10);
                body.extend_from_slice(&width.to_be_bytes());
                body.extend_from_slice(&height.to_be_bytes());
                body.push(*format as u8);
                let len = u32::try_from(data.len()).map_err(|_| ProtoError::Oversized(data.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(data);
            }
            Self::AudioConfig {
                direction,
                codec,
                sample_rate,
                channels,
            } => {
                body.push(0x11);
                body.push(*direction as u8);
                body.push(*codec as u8);
                body.extend_from_slice(&sample_rate.to_be_bytes());
                body.push(*channels);
            }
            Self::InjectMouse {
                action,
                buttons,
                x,
                y,
            } => {
                body.push(0x12);
                body.push(*action as u8);
                body.extend_from_slice(&buttons.to_be_bytes());
                body.extend_from_slice(&x.to_be_bytes());
                body.extend_from_slice(&y.to_be_bytes());
            }
            Self::ExecShell { cmd } => {
                body.push(0x13);
                let bytes = cmd.as_bytes();
                let len = u32::try_from(bytes.len()).map_err(|_| ProtoError::Oversized(bytes.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(bytes);
            }
            Self::ShellOutput { output } => {
                body.push(0x14);
                let bytes = output.as_bytes();
                let len = u32::try_from(bytes.len()).map_err(|_| ProtoError::Oversized(bytes.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(bytes);
            }
            Self::GetUiTreeBin => {
                body.push(0x15);
            }
            Self::UiTreeBin(data) => {
                body.push(0x16);
                let len = u32::try_from(data.len()).map_err(|_| ProtoError::Oversized(data.len()))?;
                body.extend_from_slice(&len.to_be_bytes());
                body.extend_from_slice(data);
            }
            Self::GetClipboard => {
                body.push(0x17);
            }
            Self::GetUiSnapshot { refresh } => {
                body.extend_from_slice(&[0x18, u8::from(*refresh)]);
            }
            Self::UiSnapshot(data) => {
                if data.len() + 1 > MAX_FRAME_SIZE {
                    return Err(ProtoError::Oversized(data.len() + 1));
                }
                body.push(0x19);
                body.extend_from_slice(data);
            }
            Self::OperationError(message) => {
                let bytes = message.as_bytes();
                if bytes.len() + 1 > MAX_FRAME_SIZE {
                    return Err(ProtoError::Oversized(bytes.len() + 1));
                }
                body.push(0x1A);
                body.extend_from_slice(bytes);
            }
            Self::Shutdown => {
                body.push(0xFF);
            }
        }

        let body_len = frame.len() - 8;
        if body_len > MAX_FRAME_SIZE {
            return Err(ProtoError::Oversized(body_len));
        }
        frame[4..8].copy_from_slice(&(body_len as u32).to_be_bytes());
        Ok(frame)
    }
}
