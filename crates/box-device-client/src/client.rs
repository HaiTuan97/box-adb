//! TCP client speaking the box control protocol to the on-device agent.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use box_proto::{
    ControlMsg, DisplayPowerMode, FrameFormat, MAX_FRAME_SIZE, ProtoError, TouchAction, UiNodeBin,
    UiSnapshot, decode_ui_bin, decode_ui_snapshot,
};

use crate::error::RemoteError;

pub struct RemoteClient {
    stream: TcpStream,
    poisoned: bool,
}

impl RemoteClient {
    pub fn connect(addr: impl ToSocketAddrs) -> Result<Self, RemoteError> {
        Self::connect_with_timeout(addr, Duration::from_secs(5))
    }

    pub fn connect_with_timeout(
        addr: impl ToSocketAddrs,
        timeout: Duration,
    ) -> Result<Self, RemoteError> {
        let mut addrs: Vec<SocketAddr> = addr.to_socket_addrs()?.collect();
        addrs.sort_by_key(|a| if a.is_ipv4() { 0 } else { 1 });
        let resolved = addrs
            .into_iter()
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::AddrNotAvailable, "no address"))?;
        let stream = TcpStream::connect_timeout(&resolved, timeout)?;
        let _ = stream.set_nodelay(true);
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        Ok(Self {
            stream,
            poisoned: false,
        })
    }

    fn ensure_alive(&self) -> Result<(), RemoteError> {
        if self.poisoned {
            return Err(RemoteError::Io(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "control connection poisoned after I/O or protocol error",
            )));
        }
        Ok(())
    }

    pub fn send(&mut self, msg: &ControlMsg) -> Result<ControlMsg, RemoteError> {
        self.ensure_alive()?;
        let frame = msg.encode_frame()?;
        if let Err(e) = self.stream.write_all(&frame).and_then(|()| self.stream.flush()) {
            self.poisoned = true;
            return Err(e.into());
        }

        let mut hdr = [0u8; 8];
        if let Err(e) = self.stream.read_exact(&mut hdr) {
            self.poisoned = true;
            return Err(e.into());
        }
        if hdr[0..4] != box_proto::MAGIC {
            self.poisoned = true;
            return Err(RemoteError::Proto(ProtoError::InvalidMagic));
        }
        let body_len = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        if body_len == 0 {
            self.poisoned = true;
            return Err(RemoteError::Proto(ProtoError::Truncated));
        }
        if body_len > MAX_FRAME_SIZE {
            self.poisoned = true;
            return Err(RemoteError::Proto(ProtoError::Oversized(body_len)));
        }
        let mut full = vec![0u8; 8 + body_len];
        full[0..8].copy_from_slice(&hdr);
        if let Err(e) = self.stream.read_exact(&mut full[8..]) {
            self.poisoned = true;
            return Err(e.into());
        }
        match ControlMsg::decode_frame(&full) {
            Ok(ControlMsg::OperationError(error)) => Err(RemoteError::Operation(error)),
            Ok(reply) => Ok(reply),
            Err(e) => {
                self.poisoned = true;
                Err(e.into())
            }
        }
    }

    pub fn ping(&mut self, seq: u64) -> Result<u64, RemoteError> {
        match self.send(&ControlMsg::Ping(seq))? {
            ControlMsg::Pong(n) if n == seq => Ok(n),
            ControlMsg::Pong(_) => {
                self.poisoned = true;
                Err(RemoteError::Operation("mismatched Pong sequence number".into()))
            }
            _ => {
                self.poisoned = true;
                Err(RemoteError::Proto(ProtoError::UnknownTag(0)))
            }
        }
    }

    pub fn set_display_power(&mut self, mode: DisplayPowerMode) -> Result<(), RemoteError> {
        self.send(&ControlMsg::SetDisplayPower(mode))?;
        Ok(())
    }

    pub fn set_clipboard(&mut self, text: &str, paste: bool) -> Result<(), RemoteError> {
        self.send(&ControlMsg::SetClipboard {
            text: text.to_owned(),
            paste,
        })?;
        Ok(())
    }

    pub fn tap(&mut self, x: i32, y: i32) -> Result<(), RemoteError> {
        self.send(&ControlMsg::InjectTouch {
            action: TouchAction::Down,
            pointer_id: 1,
            x,
            y,
        })?;
        if let Err(err) = self.send(&ControlMsg::InjectTouch {
            action: TouchAction::Up,
            pointer_id: 1,
            x,
            y,
        }) {
            let _ = self.send_pipelined(&ControlMsg::InjectTouchFast {
                action: TouchAction::Up,
                pointer_id: 1,
                x,
                y,
            });
            return Err(err);
        }
        Ok(())
    }

    pub fn inject_key(&mut self, keycode: i32) -> Result<(), RemoteError> {
        self.send(&ControlMsg::InjectKey { keycode })?;
        Ok(())
    }

    /// Fire-and-forget pipelined write (no Pong wait); pair with `ping()` as a sync barrier.
    pub fn send_pipelined(&mut self, msg: &ControlMsg) -> Result<(), RemoteError> {
        self.ensure_alive()?;
        if !matches!(
            msg,
            ControlMsg::InjectTouchFast { .. }
                | ControlMsg::InjectKeyFast { .. }
                | ControlMsg::InjectScroll { .. }
                | ControlMsg::InjectKeyMeta { .. }
                | ControlMsg::InjectMouse { .. }
        ) {
            return Err(RemoteError::Operation(
                "send_pipelined only supports fire-and-forget input messages".into(),
            ));
        }
        let frame = msg.encode_frame()?;
        if let Err(e) = self.stream.write_all(&frame) {
            self.poisoned = true;
            return Err(e.into());
        }
        Ok(())
    }

    pub fn flush(&mut self) -> Result<(), RemoteError> {
        self.ensure_alive()?;
        if let Err(e) = self.stream.flush() {
            self.poisoned = true;
            return Err(e.into());
        }
        Ok(())
    }

    pub fn get_ui_tree(&mut self) -> Result<String, RemoteError> {
        match self.send(&ControlMsg::GetUiTree)? {
            ControlMsg::UiTreeData(json) => Ok(json),
            _ => Err(RemoteError::Proto(ProtoError::UnknownTag(0))),
        }
    }

    pub fn find_ui_node(&mut self, query: &str) -> Result<String, RemoteError> {
        match self.send(&ControlMsg::FindUiNode {
            query: query.to_owned(),
        })? {
            ControlMsg::UiTreeData(json) => Ok(json),
            _ => Err(RemoteError::Proto(ProtoError::UnknownTag(0))),
        }
    }

    pub fn tap_fast(&mut self, x: i32, y: i32) -> Result<(), RemoteError> {
        self.send_pipelined(&ControlMsg::InjectTouchFast {
            action: TouchAction::Down,
            pointer_id: 1,
            x,
            y,
        })?;
        self.send_pipelined(&ControlMsg::InjectTouchFast {
            action: TouchAction::Up,
            pointer_id: 1,
            x,
            y,
        })?;
        self.flush()?;
        let _ = self.ping(0)?;
        Ok(())
    }

    pub fn swipe_fast(
        &mut self,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        steps: usize,
    ) -> Result<(), RemoteError> {
        let steps = steps.max(2);
        self.send_pipelined(&ControlMsg::InjectTouchFast {
            action: TouchAction::Down,
            pointer_id: 1,
            x: x1,
            y: y1,
        })?;
        for i in 1..steps {
            let x = (i64::from(x1) + (i64::from(x2) - i64::from(x1)) * (i as i64) / (steps as i64)) as i32;
            let y = (i64::from(y1) + (i64::from(y2) - i64::from(y1)) * (i as i64) / (steps as i64)) as i32;
            self.send_pipelined(&ControlMsg::InjectTouchFast {
                action: TouchAction::Move,
                pointer_id: 1,
                x,
                y,
            })?;
        }
        self.send_pipelined(&ControlMsg::InjectTouchFast {
            action: TouchAction::Up,
            pointer_id: 1,
            x: x2,
            y: y2,
        })?;
        self.flush()?;
        let _ = self.ping(0)?;
        Ok(())
    }

    pub fn get_frame(
        &mut self,
        max_size: u16,
        format: FrameFormat,
        quality: u8,
    ) -> Result<(u16, u16, Vec<u8>), RemoteError> {
        match self.send(&ControlMsg::GetFrame {
            max_size,
            format,
            quality,
        })? {
            ControlMsg::FrameData {
                width,
                height,
                data,
                ..
            } => Ok((width, height, data)),
            _ => Err(RemoteError::Proto(ProtoError::UnknownTag(0))),
        }
    }

    /// Send touch events on one timeline, including the hold time for a long press.
    pub fn timed_swipe(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        duration: Duration,
    ) -> Result<(), RemoteError> {
        let steps = if from == to {
            1
        } else {
            (duration.as_millis() / 16).clamp(1, 120) as u32
        };
        let started = Instant::now();
        self.send(&ControlMsg::InjectTouch {
            action: TouchAction::Down,
            pointer_id: 1,
            x: from.0,
            y: from.1,
        })?;
        let mut last_pos = from;
        let result: Result<(), RemoteError> = (|| {
            for step in 1..=steps {
                let target_nanos = (duration.as_nanos() * u128::from(step)) / u128::from(steps);
                let target = Duration::from_nanos(u64::try_from(target_nanos).unwrap_or(u64::MAX));
                std::thread::sleep(target.saturating_sub(started.elapsed()));
                let interpolate = |start: i32, end: i32| {
                    let delta = i64::from(end) - i64::from(start);
                    (i64::from(start) + delta * i64::from(step) / i64::from(steps)) as i32
                };
                if step == steps {
                    self.send(&ControlMsg::InjectTouch {
                        action: TouchAction::Up,
                        pointer_id: 1,
                        x: to.0,
                        y: to.1,
                    })?;
                } else {
                    let nx = interpolate(from.0, to.0);
                    let ny = interpolate(from.1, to.1);
                    last_pos = (nx, ny);
                    self.send_pipelined(&ControlMsg::InjectTouchFast {
                        action: TouchAction::Move,
                        pointer_id: 1,
                        x: nx,
                        y: ny,
                    })?;
                    self.flush()?;
                }
            }
            Ok(())
        })();
        if result.is_err() && !self.poisoned {
            let _ = self.send_pipelined(&ControlMsg::InjectTouchFast {
                action: TouchAction::Up,
                pointer_id: 1,
                x: last_pos.0,
                y: last_pos.1,
            });
            let _ = self.flush();
        }
        result
    }

    pub fn exec_shell(&mut self, cmd: &str) -> Result<String, RemoteError> {
        match self.send(&ControlMsg::ExecShell {
            cmd: cmd.to_owned(),
        })? {
            ControlMsg::ShellOutput { output } => Ok(output),
            _ => Err(RemoteError::Proto(ProtoError::UnknownTag(0))),
        }
    }

    pub fn get_ui_tree_bin(&mut self) -> Result<Vec<UiNodeBin>, RemoteError> {
        match self.send(&ControlMsg::GetUiTreeBin)? {
            ControlMsg::UiTreeBin(bytes) => Ok(decode_ui_bin(&bytes)?),
            _ => Err(RemoteError::Proto(ProtoError::UnknownTag(0))),
        }
    }

    pub fn get_ui_snapshot(&mut self, refresh: bool) -> Result<UiSnapshot, RemoteError> {
        match self.send(&ControlMsg::GetUiSnapshot { refresh })? {
            ControlMsg::UiSnapshot(data) => Ok(decode_ui_snapshot(&data)?),
            _ => Err(RemoteError::Proto(ProtoError::UnknownTag(0))),
        }
    }

    pub fn get_clipboard(&mut self) -> Result<String, RemoteError> {
        match self.send(&ControlMsg::GetClipboard)? {
            ControlMsg::DeviceClipboard { text, .. } => Ok(text),
            _ => Err(RemoteError::Proto(ProtoError::UnknownTag(0))),
        }
    }

    pub fn shutdown(&mut self) -> Result<(), RemoteError> {
        self.send(&ControlMsg::Shutdown)?;
        Ok(())
    }
}
