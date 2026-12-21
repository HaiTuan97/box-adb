//! Device-side Rust core compiled to `libremote_server.so` (`aarch64-linux-android`).

use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use box_proto::{
    ControlMsg, DisplayPowerMode, FrameFormat, MAX_FRAME_SIZE, MouseAction, ProtoError, TouchAction,
};

pub trait ControlHandler {
    fn set_display_power(&mut self, mode: DisplayPowerMode) -> Result<(), String>;
    fn set_clipboard(&mut self, text: &str, paste: bool) -> Result<(), String>;
    fn get_clipboard(&mut self) -> Result<String, String>;
    fn inject_touch(&mut self, action: TouchAction, pointer_id: u64, x: i32, y: i32) -> Result<(), String>;
    fn inject_key(&mut self, keycode: i32) -> Result<(), String>;
    fn inject_key_meta(&mut self, keycode: i32, metastate: i32) -> Result<(), String>;
    fn inject_scroll(&mut self, x: i32, y: i32, hscroll: i32, vscroll: i32) -> Result<(), String>;
    fn inject_mouse(&mut self, action: MouseAction, buttons: u32, x: i32, y: i32) -> Result<(), String>;
    fn get_ui_tree(&mut self) -> Result<String, String>;
    fn get_ui_tree_bin(&mut self) -> Result<Vec<u8>, String>;
    fn get_ui_snapshot(&mut self, _refresh: bool) -> Result<Vec<u8>, String> {
        let mut result = vec![0, 0];
        result.extend(self.get_ui_tree_bin()?);
        Ok(result)
    }
    fn exec_shell(&mut self, cmd: &str) -> Result<String, String>;
    fn find_ui_node(&mut self, query: &str) -> Result<String, String>;
    fn get_frame(&mut self, max_size: u16, format: FrameFormat, quality: u8) -> Result<(u16, u16, Vec<u8>), String>;
}

/// Read a single `P5RM` length-prefixed frame from a stream.
pub fn read_frame(stream: &mut impl Read) -> Result<ControlMsg, ProtoError> {
    let mut hdr = [0u8; 8];
    stream.read_exact(&mut hdr).map_err(|_| ProtoError::Truncated)?;
    if hdr[0..4] != box_proto::MAGIC {
        return Err(ProtoError::InvalidMagic);
    }
    let body_len = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if body_len == 0 {
        return Err(ProtoError::Truncated);
    }
    if body_len > MAX_FRAME_SIZE {
        return Err(ProtoError::Oversized(body_len));
    }
    let mut frame = Vec::with_capacity(8 + body_len);
    frame.extend_from_slice(&hdr);
    let mut body = vec![0u8; body_len];
    stream.read_exact(&mut body).map_err(|_| ProtoError::Truncated)?;
    frame.extend_from_slice(&body);
    ControlMsg::decode_frame(&frame)
}

/// Write a `ControlMsg` frame to a stream.
pub fn write_frame(stream: &mut impl Write, msg: &ControlMsg) -> io::Result<()> {
    let frame = msg
        .encode_frame()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    stream.write_all(&frame)?;
    stream.flush()
}

/// Dispatch a single `ControlMsg` against `handler`.
/// Returns `(optional_reply, should_shutdown)`.
pub fn dispatch_control_msg(
    msg: ControlMsg,
    handler: &mut impl ControlHandler,
) -> Result<(Option<ControlMsg>, bool), String> {
    match msg {
        ControlMsg::Ping(seq) => Ok((Some(ControlMsg::Pong(seq)), false)),
        ControlMsg::Pong(_) => Ok((None, false)),
        ControlMsg::SetDisplayPower(mode) => {
            handler.set_display_power(mode)?;
            Ok((Some(ControlMsg::Pong(0)), false))
        }
        ControlMsg::SetClipboard { text, paste } => {
            handler.set_clipboard(&text, paste)?;
            Ok((Some(ControlMsg::Pong(0)), false))
        }
        ControlMsg::InjectTouch {
            action,
            pointer_id,
            x,
            y,
        } => {
            handler.inject_touch(action, pointer_id, x, y)?;
            Ok((Some(ControlMsg::Pong(0)), false))
        }
        ControlMsg::InjectKey { keycode } => {
            handler.inject_key(keycode)?;
            Ok((Some(ControlMsg::Pong(0)), false))
        }
        ControlMsg::GetUiTree => {
            let json = handler.get_ui_tree()?;
            Ok((Some(ControlMsg::UiTreeData(json)), false))
        }
        ControlMsg::GetUiTreeBin => {
            let bytes = handler.get_ui_tree_bin()?;
            Ok((Some(ControlMsg::UiTreeBin(bytes)), false))
        }
        ControlMsg::GetUiSnapshot { refresh } => {
            let bytes = handler.get_ui_snapshot(refresh)?;
            Ok((Some(ControlMsg::UiSnapshot(bytes)), false))
        }
        ControlMsg::GetClipboard => {
            let text = handler.get_clipboard()?;
            Ok((Some(ControlMsg::DeviceClipboard { seq: 0, text }), false))
        }
        ControlMsg::ExecShell { cmd } => {
            let output = handler.exec_shell(&cmd)?;
            Ok((Some(ControlMsg::ShellOutput { output }), false))
        }
        ControlMsg::FindUiNode { query } => {
            let json = handler.find_ui_node(&query)?;
            Ok((Some(ControlMsg::UiTreeData(json)), false))
        }
        ControlMsg::InjectTouchFast {
            action,
            pointer_id,
            x,
            y,
        } => {
            let _ = handler.inject_touch(action, pointer_id, x, y);
            Ok((None, false))
        }
        ControlMsg::InjectKeyFast { keycode } => {
            let _ = handler.inject_key(keycode);
            Ok((None, false))
        }
        ControlMsg::InjectScroll {
            x,
            y,
            hscroll,
            vscroll,
        } => {
            let _ = handler.inject_scroll(x, y, hscroll, vscroll);
            Ok((None, false))
        }
        ControlMsg::InjectKeyMeta { keycode, metastate } => {
            let _ = handler.inject_key_meta(keycode, metastate);
            Ok((None, false))
        }
        ControlMsg::GetFrame {
            max_size,
            format,
            quality,
        } => {
            let (width, height, data) = handler.get_frame(max_size, format, quality)?;
            Ok((
                Some(ControlMsg::FrameData {
                    width,
                    height,
                    format,
                    data,
                }),
                false,
            ))
        }
        ControlMsg::InjectMouse {
            action,
            buttons,
            x,
            y,
        } => {
            let _ = handler.inject_mouse(action, buttons, x, y);
            Ok((None, false))
        }
        ControlMsg::UiTreeData(_)
        | ControlMsg::UiTreeBin(_)
        | ControlMsg::UiSnapshot(_)
        | ControlMsg::OperationError(_)
        | ControlMsg::ShellOutput { .. }
        | ControlMsg::FrameData { .. }
        | ControlMsg::AudioConfig { .. }
        | ControlMsg::DeviceClipboard { .. } => Ok((None, false)),
        ControlMsg::Shutdown => Ok((Some(ControlMsg::Pong(u64::MAX)), true)),
    }
}

/// Process a single control client stream until `Shutdown` or EOF.
/// Returns `true` if `Shutdown` was requested.
pub fn serve_client(
    stream: &mut (impl Read + Write),
    handler: &mut impl ControlHandler,
) -> io::Result<bool> {
    loop {
        let msg = match read_frame(stream) {
            Ok(m) => m,
            Err(ProtoError::Truncated) => return Ok(false),
            Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, e.to_string())),
        };
        let should_reply = needs_reply(&msg);
        let (reply, shutdown) = match dispatch_control_msg(msg, handler) {
            Ok(result) => result,
            Err(error) if should_reply => (Some(ControlMsg::OperationError(error)), false),
            Err(_) => (None, false),
        };
        if let Some(r) = reply {
            write_frame(stream, &r)?;
        }
        if shutdown {
            return Ok(true);
        }
    }
}

fn needs_reply(msg: &ControlMsg) -> bool {
    !matches!(
        msg,
        ControlMsg::Pong(_)
            | ControlMsg::InjectTouchFast { .. }
            | ControlMsg::InjectKeyFast { .. }
            | ControlMsg::InjectScroll { .. }
            | ControlMsg::InjectKeyMeta { .. }
            | ControlMsg::InjectMouse { .. }
            | ControlMsg::UiTreeData(_)
            | ControlMsg::UiTreeBin(_)
            | ControlMsg::UiSnapshot(_)
            | ControlMsg::OperationError(_)
            | ControlMsg::ShellOutput { .. }
            | ControlMsg::FrameData { .. }
            | ControlMsg::AudioConfig { .. }
            | ControlMsg::DeviceClipboard { .. }
    )
}

/// Serve multiple concurrent control clients while running `handler` exclusively on the caller's thread (JNI-safe).
pub fn serve_incoming_multiplexed<S, I>(incoming: I, handler: &mut impl ControlHandler)
where
    S: Read + Write + Send + 'static,
    I: Iterator<Item = io::Result<S>> + Send + 'static,
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    type Req = (ControlMsg, Option<mpsc::SyncSender<Result<ControlMsg, String>>>);
    let (tx, rx) = mpsc::sync_channel::<Req>(256);
    let active_clients = std::sync::Arc::new(AtomicUsize::new(0));

    let _ = thread::Builder::new().name("box-accept".into()).spawn(move || {
        for item in incoming {
            let Ok(mut sock) = item else {
                continue;
            };
            if active_clients.load(Ordering::Acquire) >= 32 {
                continue;
            }
            active_clients.fetch_add(1, Ordering::AcqRel);
            let active_bg = std::sync::Arc::clone(&active_clients);
            let tx_client = tx.clone();
            if thread::Builder::new()
                .name("box-client".into())
                .spawn(move || {
                    struct ClientGuard(std::sync::Arc<AtomicUsize>);
                    impl Drop for ClientGuard {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, Ordering::AcqRel);
                        }
                    }
                    let _guard = ClientGuard(active_bg);
                    while let Ok(msg) = read_frame(&mut sock) {
                        if needs_reply(&msg) {
                            let (rtx, rrx) = mpsc::sync_channel(1);
                            if tx_client.send((msg, Some(rtx))).is_err() {
                                break;
                            }
                            match rrx.recv() {
                                Ok(Ok(reply)) => {
                                    if write_frame(&mut sock, &reply).is_err() {
                                        break;
                                    }
                                    if matches!(reply, ControlMsg::Pong(u64::MAX)) {
                                        break;
                                    }
                                }
                                _ => break,
                            }
                        } else if tx_client.try_send((msg, None)).is_err() {
                            // Drop fire-and-forget input if handler queue is saturated.
                        }
                    }
                })
                .is_err()
            {
                active_clients.fetch_sub(1, Ordering::AcqRel);
            }
        }
    });

    while let Ok((msg, reply_tx)) = rx.recv() {
        let res = dispatch_control_msg(msg, handler);
        match res {
            Ok((reply, shutdown)) => {
                if let Some(rtx) = reply_tx {
                    let _ = rtx.send(reply.ok_or_else(|| "missing reply".to_owned()));
                }
                if shutdown {
                    break;
                }
            }
            Err(e) => {
                if let Some(rtx) = reply_tx {
                    let _ = rtx.send(Ok(ControlMsg::OperationError(e)));
                }
            }
        }
    }
}

pub fn serve_tcp_once(addr: &str, handler: &mut impl ControlHandler) -> io::Result<bool> {
    let listener = TcpListener::bind(addr)?;
    let (mut sock, _) = listener.accept()?;
    serve_client(&mut sock, handler)
}

#[cfg(target_os = "android")]
mod android_bridge {
    use super::*;
    use jni::JNIEnv;
    use jni::objects::{JByteArray, JClass, JStaticMethodID, JString, JValue};
    use jni::signature::{Primitive, ReturnType};
    use jni::sys::{jboolean, jint, jlong};
    use box_proto::{AudioPacket, VideoPacket};
    use std::os::android::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
    use std::sync::Mutex;

    static VIDEO_STREAM: Mutex<Option<UnixStream>> = Mutex::new(None);
    static AUDIO_STREAM: Mutex<Option<UnixStream>> = Mutex::new(None);

    struct JniHandler<'local> {
        env: JNIEnv<'local>,
        class: JClass<'local>,
        m_power: JStaticMethodID,
        m_clip: JStaticMethodID,
        m_touch: JStaticMethodID,
        m_key: JStaticMethodID,
        m_key_meta: JStaticMethodID,
        m_scroll: JStaticMethodID,
        m_mouse: JStaticMethodID,
        m_ui: JStaticMethodID,
        m_ui_bin: JStaticMethodID,
        m_ui_snapshot: JStaticMethodID,
        m_get_clip: JStaticMethodID,
        m_exec_shell: JStaticMethodID,
        m_find_ui: JStaticMethodID,
        m_get_frame: JStaticMethodID,
    }

    impl<'local> JniHandler<'local> {
        fn new(mut env: JNIEnv<'local>, class: JClass<'local>) -> Result<Self, String> {
            let m_power = env.get_static_method_id(&class, "setDisplayPower", "(I)Z").map_err(|e| e.to_string())?;
            let m_clip = env.get_static_method_id(&class, "setClipboard", "(Ljava/lang/String;Z)Z").map_err(|e| e.to_string())?;
            let m_touch = env.get_static_method_id(&class, "injectTouch", "(IJII)Z").map_err(|e| e.to_string())?;
            let m_key = env.get_static_method_id(&class, "injectKey", "(I)Z").map_err(|e| e.to_string())?;
            let m_key_meta = env.get_static_method_id(&class, "injectKeyMeta", "(II)Z").map_err(|e| e.to_string())?;
            let m_scroll = env.get_static_method_id(&class, "injectScroll", "(IIII)Z").map_err(|e| e.to_string())?;
            let m_mouse = env.get_static_method_id(&class, "injectMouse", "(IIII)Z").map_err(|e| e.to_string())?;
            let m_ui = env.get_static_method_id(&class, "getUiTreeJson", "()Ljava/lang/String;").map_err(|e| e.to_string())?;
            let m_ui_bin = env.get_static_method_id(&class, "getUiTreeBin", "()[B").map_err(|e| e.to_string())?;
            let m_ui_snapshot = env.get_static_method_id(&class, "getUiSnapshot", "(Z)[B").map_err(|e| e.to_string())?;
            let m_get_clip = env.get_static_method_id(&class, "getClipboard", "()Ljava/lang/String;").map_err(|e| e.to_string())?;
            let m_exec_shell = env.get_static_method_id(&class, "execShell", "(Ljava/lang/String;)Ljava/lang/String;").map_err(|e| e.to_string())?;
            let m_find_ui = env.get_static_method_id(&class, "findUiNodeJson", "(Ljava/lang/String;)Ljava/lang/String;").map_err(|e| e.to_string())?;
            let m_get_frame = env.get_static_method_id(&class, "getFrame", "(III)[B").map_err(|e| e.to_string())?;
            Ok(Self { env, class, m_power, m_clip, m_touch, m_key, m_key_meta, m_scroll, m_mouse, m_ui, m_ui_bin, m_ui_snapshot, m_get_clip, m_exec_shell, m_find_ui, m_get_frame })
        }

        fn in_frame<T>(&mut self, f: impl FnOnce(&mut JNIEnv<'_>, &JClass<'local>) -> Result<T, String>) -> Result<T, String> {
            let class = &self.class;
            let res = self.env.with_local_frame(16, |env| -> Result<Result<T, String>, jni::errors::Error> {
                Ok(f(env, class))
            });
            match res {
                Ok(inner) => {
                    if inner.is_err() && self.env.exception_check().unwrap_or(false) {
                        let _ = self.env.exception_clear();
                    }
                    inner
                }
                Err(e) => {
                    if self.env.exception_check().unwrap_or(false) {
                        let _ = self.env.exception_clear();
                    }
                    Err(e.to_string())
                }
            }
        }
    }

    impl<'local> ControlHandler for JniHandler<'local> {
        fn set_display_power(&mut self, mode: DisplayPowerMode) -> Result<(), String> {
            let res = unsafe {
                self.env.call_static_method_unchecked(
                    &self.class,
                    self.m_power,
                    ReturnType::Primitive(Primitive::Boolean),
                    &[JValue::Int(mode as i32).as_jni()],
                )
            }
            .map_err(|e| e.to_string())?;
            if res.z().unwrap_or(false) { Ok(()) } else { Err("setDisplayPower false".to_owned()) }
        }

        fn set_clipboard(&mut self, text: &str, paste: bool) -> Result<(), String> {
            let m = self.m_clip;
            self.in_frame(|env, class| {
                let jtext = env.new_string(text).map_err(|e| e.to_string())?;
                let res = unsafe {
                    env.call_static_method_unchecked(
                        class,
                        m,
                        ReturnType::Primitive(Primitive::Boolean),
                        &[JValue::Object(&jtext).as_jni(), JValue::Bool(u8::from(paste)).as_jni()],
                    )
                }
                .map_err(|e| e.to_string())?;
                if res.z().unwrap_or(false) { Ok(()) } else { Err("setClipboard false".to_owned()) }
            })
        }

        fn inject_touch(
            &mut self,
            action: TouchAction,
            pointer_id: u64,
            x: i32,
            y: i32,
        ) -> Result<(), String> {
            let res = unsafe {
                self.env.call_static_method_unchecked(
                    &self.class,
                    self.m_touch,
                    ReturnType::Primitive(Primitive::Boolean),
                    &[
                        JValue::Int(action as i32).as_jni(),
                        JValue::Long(pointer_id as i64).as_jni(),
                        JValue::Int(x).as_jni(),
                        JValue::Int(y).as_jni(),
                    ],
                )
            }
            .map_err(|e| e.to_string())?;
            if res.z().unwrap_or(false) { Ok(()) } else { Err("injectTouch false".to_owned()) }
        }

        fn inject_key(&mut self, keycode: i32) -> Result<(), String> {
            let res = unsafe {
                self.env.call_static_method_unchecked(
                    &self.class,
                    self.m_key,
                    ReturnType::Primitive(Primitive::Boolean),
                    &[JValue::Int(keycode).as_jni()],
                )
            }
            .map_err(|e| e.to_string())?;
            if res.z().unwrap_or(false) { Ok(()) } else { Err("injectKey false".to_owned()) }
        }

        fn inject_key_meta(&mut self, keycode: i32, metastate: i32) -> Result<(), String> {
            let res = unsafe {
                self.env.call_static_method_unchecked(
                    &self.class,
                    self.m_key_meta,
                    ReturnType::Primitive(Primitive::Boolean),
                    &[JValue::Int(keycode).as_jni(), JValue::Int(metastate).as_jni()],
                )
            }
            .map_err(|e| e.to_string())?;
            if res.z().unwrap_or(false) { Ok(()) } else { Err("injectKeyMeta false".to_owned()) }
        }

        fn inject_scroll(&mut self, x: i32, y: i32, hscroll: i32, vscroll: i32) -> Result<(), String> {
            let res = unsafe {
                self.env.call_static_method_unchecked(
                    &self.class,
                    self.m_scroll,
                    ReturnType::Primitive(Primitive::Boolean),
                    &[
                        JValue::Int(x).as_jni(),
                        JValue::Int(y).as_jni(),
                        JValue::Int(hscroll).as_jni(),
                        JValue::Int(vscroll).as_jni(),
                    ],
                )
            }
            .map_err(|e| e.to_string())?;
            if res.z().unwrap_or(false) { Ok(()) } else { Err("injectScroll false".to_owned()) }
        }

        fn get_ui_tree(&mut self) -> Result<String, String> {
            let m = self.m_ui;
            self.in_frame(|env, class| {
                let res = unsafe {
                    env.call_static_method_unchecked(class, m, ReturnType::Object, &[])
                }
                .map_err(|e| e.to_string())?;
                let obj = res.l().map_err(|e| e.to_string())?;
                let jstr = JString::from(obj);
                let s: String = env.get_string(&jstr).map_err(|e| e.to_string())?.into();
                Ok(s)
            })
        }

        fn get_ui_tree_bin(&mut self) -> Result<Vec<u8>, String> {
            let m = self.m_ui_bin;
            self.in_frame(|env, class| {
                let res = unsafe {
                    env.call_static_method_unchecked(class, m, ReturnType::Object, &[])
                }
                .map_err(|e| e.to_string())?;
                let obj = res.l().map_err(|e| e.to_string())?;
                let arr = JByteArray::from(obj);
                env.convert_byte_array(arr).map_err(|e| e.to_string())
            })
        }

        fn get_ui_snapshot(&mut self, refresh: bool) -> Result<Vec<u8>, String> {
            let m = self.m_ui_snapshot;
            self.in_frame(|env, class| {
                let result = unsafe {
                    env.call_static_method_unchecked(
                        class,
                        m,
                        ReturnType::Object,
                        &[JValue::Bool(u8::from(refresh)).as_jni()],
                    )
                }
                .map_err(|e| e.to_string())?;
                let data = JByteArray::from(result.l().map_err(|e| e.to_string())?);
                if data.is_null() {
                    return Err("Android could not snapshot the active window".to_owned());
                }
                env.convert_byte_array(data).map_err(|e| e.to_string())
            })
        }

        fn get_clipboard(&mut self) -> Result<String, String> {
            let m = self.m_get_clip;
            self.in_frame(|env, class| {
                let res = unsafe {
                    env.call_static_method_unchecked(class, m, ReturnType::Object, &[])
                }
                .map_err(|e| e.to_string())?;
                let obj = res.l().map_err(|e| e.to_string())?;
                if obj.is_null() {
                    return Err("Android clipboard read unavailable".to_owned());
                }
                let jstr = JString::from(obj);
                let s: String = env.get_string(&jstr).map_err(|e| e.to_string())?.into();
                Ok(s)
            })
        }

        fn exec_shell(&mut self, cmd: &str) -> Result<String, String> {
            let m = self.m_exec_shell;
            self.in_frame(|env, class| {
                let jcmd = env.new_string(cmd).map_err(|e| e.to_string())?;
                let res = unsafe {
                    env.call_static_method_unchecked(
                        class,
                        m,
                        ReturnType::Object,
                        &[JValue::Object(&jcmd).as_jni()],
                    )
                }
                .map_err(|e| e.to_string())?;
                let obj = res.l().map_err(|e| e.to_string())?;
                let jstr = JString::from(obj);
                let s: String = env.get_string(&jstr).map_err(|e| e.to_string())?.into();
                Ok(s)
            })
        }

        fn inject_mouse(&mut self, action: MouseAction, buttons: u32, x: i32, y: i32) -> Result<(), String> {
            let res = unsafe {
                self.env.call_static_method_unchecked(
                    &self.class,
                    self.m_mouse,
                    ReturnType::Primitive(Primitive::Boolean),
                    &[
                        JValue::Int(action as i32).as_jni(),
                        JValue::Int(buttons as i32).as_jni(),
                        JValue::Int(x).as_jni(),
                        JValue::Int(y).as_jni(),
                    ],
                )
            }
            .map_err(|e| e.to_string())?;
            if res.z().unwrap_or(false) { Ok(()) } else { Err("injectMouse false".to_owned()) }
        }

        fn find_ui_node(&mut self, query: &str) -> Result<String, String> {
            let m = self.m_find_ui;
            self.in_frame(|env, class| {
                let jq = env.new_string(query).map_err(|e| e.to_string())?;
                let res = unsafe {
                    env.call_static_method_unchecked(
                        class,
                        m,
                        ReturnType::Object,
                        &[JValue::Object(&jq).as_jni()],
                    )
                }
                .map_err(|e| e.to_string())?;
                let obj = res.l().map_err(|e| e.to_string())?;
                let jstr = JString::from(obj);
                let s: String = env.get_string(&jstr).map_err(|e| e.to_string())?.into();
                Ok(s)
            })
        }

        fn get_frame(&mut self, max_size: u16, format: FrameFormat, quality: u8) -> Result<(u16, u16, Vec<u8>), String> {
            let m = self.m_get_frame;
            self.in_frame(|env, class| {
                let res = unsafe {
                    env.call_static_method_unchecked(
                        class,
                        m,
                        ReturnType::Object,
                        &[
                            JValue::Int(i32::from(max_size)).as_jni(),
                            JValue::Int(format as i32).as_jni(),
                            JValue::Int(i32::from(quality)).as_jni(),
                        ],
                    )
                }
                .map_err(|e| e.to_string())?;
                let obj = res.l().map_err(|e| e.to_string())?;
                let arr = JByteArray::from(obj);
                let bytes = env.convert_byte_array(arr).map_err(|e| e.to_string())?;
                if bytes.len() < 4 {
                    return Err("getFrame returned empty".to_owned());
                }
                let w = u16::from_be_bytes([bytes[0], bytes[1]]);
                let h = u16::from_be_bytes([bytes[2], bytes[3]]);
                Ok((w, h, bytes[4..].to_vec()))
            })
        }
    }

    fn bind_abstract(name: &str) -> io::Result<UnixListener> {
        let addr = SocketAddr::from_abstract_name(name.as_bytes())?;
        UnixListener::bind_addr(&addr)
    }

    fn verify_shell_peer(stream: &UnixStream) -> bool {
        use std::os::unix::io::AsRawFd;
        #[repr(C)]
        struct Ucred {
            pid: i32,
            uid: u32,
            gid: u32,
        }
        unsafe extern "C" {
            fn getsockopt(
                sockfd: i32,
                level: i32,
                optname: i32,
                optval: *mut core::ffi::c_void,
                optlen: *mut u32,
            ) -> i32;
        }
        const SOL_SOCKET: i32 = 1;
        const SO_PEERCRED: i32 = 17;
        let mut cred = Ucred { pid: 0, uid: u32::MAX, gid: u32::MAX };
        let mut len = core::mem::size_of::<Ucred>() as u32;
        let rc = unsafe {
            getsockopt(
                stream.as_raw_fd(),
                SOL_SOCKET,
                SO_PEERCRED,
                (&mut cred as *mut Ucred).cast(),
                &mut len,
            )
        };
        rc == 0 && (cred.uid == 0 || cred.uid == 2000)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_bizbox_boxagent_Server_nativeStartServer<'local>(
        mut env: JNIEnv<'local>,
        class: JClass<'local>,
        ctrl_socket: JString<'local>,
    ) -> jint {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let Ok(name_jstr) = env.get_string(&ctrl_socket) else {
                return -1;
            };
            let name: String = name_jstr.into();
            let Ok(mut handler) = JniHandler::new(env, class) else {
                return -4;
            };

            if let Some(port_str) = name.strip_prefix("tcp:") {
                let Ok(listener) = TcpListener::bind(format!("127.0.0.1:{port_str}")) else {
                    return -2;
                };
                serve_incoming_multiplexed(
                    std::iter::from_fn(move || {
                        Some(listener.accept().map(|(s, _)| {
                            let _ = s.set_nodelay(true);
                            s
                        }))
                    }),
                    &mut handler,
                );
                return 0;
            }

            let Ok(listener) = bind_abstract(&name) else {
                return -2;
            };

            serve_incoming_multiplexed(
                std::iter::from_fn(move || loop {
                    match listener.accept() {
                        Ok((s, _)) if verify_shell_peer(&s) => return Some(Ok(s)),
                        Ok(_) => continue,
                        Err(e) => return Some(Err(e)),
                    }
                }),
                &mut handler,
            );
            0
        }))
        .unwrap_or(-99)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_bizbox_boxagent_Server_nativeAcceptVideoClient<'local>(
        mut env: JNIEnv<'local>,
        _class: JClass<'local>,
        vid_socket: JString<'local>,
    ) -> jint {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let Ok(name_jstr) = env.get_string(&vid_socket) else {
                return -1;
            };
            let name: String = name_jstr.into();
            let Ok(listener) = bind_abstract(&name) else {
                return -2;
            };
            let stream = loop {
                match listener.accept() {
                    Ok((s, _)) if verify_shell_peer(&s) => break s,
                    Ok(_) => continue,
                    Err(_) => return -3,
                }
            };
            let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(5)));
            if let Ok(mut guard) = VIDEO_STREAM.lock() {
                *guard = Some(stream);
            }
            0
        }))
        .unwrap_or(-99)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_bizbox_boxagent_Server_nativeSendVideoFrame<'local>(
        env: JNIEnv<'local>,
        _class: JClass<'local>,
        width: jint,
        height: jint,
        pts_us: jlong,
        is_config: jboolean,
        is_keyframe: jboolean,
        data: JByteArray<'local>,
    ) -> jint {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let Ok(payload) = env.convert_byte_array(data) else {
                return -1;
            };
            let pkt = VideoPacket {
                width: width as u16,
                height: height as u16,
                pts_us: pts_us as u64,
                is_config: is_config != 0,
                is_keyframe: is_keyframe != 0,
                payload,
            };
            let Ok(encoded) = pkt.encode() else {
                return -2;
            };
            match VIDEO_STREAM.lock() {
                Ok(mut guard) => {
                    if let Some(stream) = guard.as_mut()
                        && stream.write_all(&encoded).is_ok()
                    {
                        0
                    } else {
                        *guard = None;
                        -3
                    }
                }
                Err(_) => -3,
            }
        }))
        .unwrap_or(-99)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_bizbox_boxagent_Server_nativeAcceptAudioClient<'local>(
        mut env: JNIEnv<'local>,
        _class: JClass<'local>,
        aud_socket: JString<'local>,
    ) -> jint {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let Ok(name_jstr) = env.get_string(&aud_socket) else {
                return -1;
            };
            let name: String = name_jstr.into();
            let Ok(listener) = bind_abstract(&name) else {
                return -2;
            };
            let stream = loop {
                match listener.accept() {
                    Ok((s, _)) if verify_shell_peer(&s) => break s,
                    Ok(_) => continue,
                    Err(_) => return -3,
                }
            };
            let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(5)));
            if let Ok(mut guard) = AUDIO_STREAM.lock() {
                *guard = Some(stream);
            }
            0
        }))
        .unwrap_or(-99)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_bizbox_boxagent_Server_nativeSendAudioFrame<'local>(
        env: JNIEnv<'local>,
        _class: JClass<'local>,
        sample_rate: jint,
        channels: jint,
        pts_us: jlong,
        data: JByteArray<'local>,
    ) -> jint {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let Ok(payload) = env.convert_byte_array(data) else {
                return -1;
            };
            let pkt = AudioPacket {
                sample_rate: sample_rate as u32,
                channels: channels as u8,
                pts_us: pts_us as u64,
                payload,
            };
            let Ok(encoded) = pkt.encode() else {
                return -2;
            };
            match AUDIO_STREAM.lock() {
                Ok(mut guard) => {
                    if let Some(stream) = guard.as_mut()
                        && stream.write_all(&encoded).is_ok()
                    {
                        0
                    } else {
                        *guard = None;
                        -3
                    }
                }
                Err(_) => -3,
            }
        }))
        .unwrap_or(-99)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;
    use std::thread;

    #[derive(Default)]
    struct MockHandler {
        power_events: Vec<DisplayPowerMode>,
        clipboard_events: Vec<(String, bool)>,
        touch_events: Vec<(TouchAction, u64, i32, i32)>,
        key_events: Vec<i32>,
    }

    impl ControlHandler for MockHandler {
        fn set_display_power(&mut self, mode: DisplayPowerMode) -> Result<(), String> {
            self.power_events.push(mode);
            Ok(())
        }
        fn set_clipboard(&mut self, text: &str, paste: bool) -> Result<(), String> {
            self.clipboard_events.push((text.to_owned(), paste));
            Ok(())
        }
        fn get_clipboard(&mut self) -> Result<String, String> {
            Ok(self
                .clipboard_events
                .last()
                .map(|(t, _)| t.clone())
                .unwrap_or_default())
        }
        fn inject_touch(&mut self, action: TouchAction, pointer_id: u64, x: i32, y: i32) -> Result<(), String> {
            self.touch_events.push((action, pointer_id, x, y));
            Ok(())
        }
        fn inject_key(&mut self, keycode: i32) -> Result<(), String> {
            self.key_events.push(keycode);
            Ok(())
        }
        fn inject_key_meta(&mut self, keycode: i32, _metastate: i32) -> Result<(), String> {
            self.key_events.push(keycode);
            Ok(())
        }
        fn inject_scroll(&mut self, _x: i32, _y: i32, _hscroll: i32, _vscroll: i32) -> Result<(), String> {
            Ok(())
        }
        fn inject_mouse(&mut self, _action: MouseAction, _buttons: u32, _x: i32, _y: i32) -> Result<(), String> {
            Ok(())
        }
        fn get_ui_tree(&mut self) -> Result<String, String> {
            Ok("[{\"text\":\"ok\"}]".to_owned())
        }
        fn get_ui_tree_bin(&mut self) -> Result<Vec<u8>, String> {
            Ok(vec![0, 0])
        }
        fn exec_shell(&mut self, cmd: &str) -> Result<String, String> {
            Ok(format!("mock:{cmd}"))
        }
        fn find_ui_node(&mut self, query: &str) -> Result<String, String> {
            Ok(format!("[{{\"text\":\"{query}\"}}]"))
        }
        fn get_frame(&mut self, _max_size: u16, _format: FrameFormat, _quality: u8) -> Result<(u16, u16, Vec<u8>), String> {
            Ok((720, 1560, vec![0xFF, 0xD8, 0xFF]))
        }
    }

    #[test]
    fn control_loop_handles_ping_power_clipboard_touch_key_and_shutdown() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let srv = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut handler = MockHandler::default();
            let shutdown = serve_client(&mut sock, &mut handler).unwrap();
            assert!(shutdown);
            handler
        });

        let mut client = TcpStream::connect(addr).unwrap();
        write_frame(&mut client, &ControlMsg::Ping(7)).unwrap();
        assert_eq!(read_frame(&mut client).unwrap(), ControlMsg::Pong(7));

        write_frame(&mut client, &ControlMsg::SetDisplayPower(DisplayPowerMode::Off)).unwrap();
        assert_eq!(read_frame(&mut client).unwrap(), ControlMsg::Pong(0));

        write_frame(
            &mut client,
            &ControlMsg::SetClipboard {
                text: "Mới bắt đầu Creator Studio Bizbox!".to_owned(),
                paste: true,
            },
        )
        .unwrap();
        assert_eq!(read_frame(&mut client).unwrap(), ControlMsg::Pong(0));

        write_frame(
            &mut client,
            &ControlMsg::InjectTouch {
                action: TouchAction::Down,
                pointer_id: 1,
                x: 540,
                y: 1200,
            },
        )
        .unwrap();
        assert_eq!(read_frame(&mut client).unwrap(), ControlMsg::Pong(0));

        write_frame(&mut client, &ControlMsg::InjectKey { keycode: 4 }).unwrap();
        assert_eq!(read_frame(&mut client).unwrap(), ControlMsg::Pong(0));

        write_frame(&mut client, &ControlMsg::Shutdown).unwrap();
        assert_eq!(read_frame(&mut client).unwrap(), ControlMsg::Pong(u64::MAX));

        let handler = srv.join().unwrap();
        assert_eq!(handler.power_events, vec![DisplayPowerMode::Off]);
        assert_eq!(
            handler.clipboard_events,
            vec![("Mới bắt đầu Creator Studio Bizbox!".to_owned(), true)]
        );
        assert_eq!(handler.touch_events, vec![(TouchAction::Down, 1, 540, 1200)]);
        assert_eq!(handler.key_events, vec![4]);
    }

    #[test]
    fn multiplexed_clients_do_not_block_each_other() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = std::thread::spawn(move || {
            let mut handler = MockHandler::default();
            serve_incoming_multiplexed(
                std::iter::from_fn(move || Some(listener.accept().map(|(s, _)| s))),
                &mut handler,
            );
            handler
        });

        // Client 1 stays open idle (simulating box-mirror)
        let mut c1 = TcpStream::connect(addr).unwrap();
        write_frame(&mut c1, &ControlMsg::Ping(1)).unwrap();
        assert_eq!(read_frame(&mut c1).unwrap(), ControlMsg::Pong(1));

        // Client 2 connects concurrently (simulating box-device-mcp / cli)
        let mut c2 = TcpStream::connect(addr).unwrap();
        write_frame(&mut c2, &ControlMsg::Ping(42)).unwrap();
        assert_eq!(read_frame(&mut c2).unwrap(), ControlMsg::Pong(42));
        write_frame(&mut c2, &ControlMsg::InjectKeyFast { keycode: 3 }).unwrap();
        write_frame(&mut c2, &ControlMsg::Ping(43)).unwrap();
        assert_eq!(read_frame(&mut c2).unwrap(), ControlMsg::Pong(43));

        // Client 1 still works and shuts down server
        write_frame(&mut c1, &ControlMsg::Shutdown).unwrap();
        assert_eq!(read_frame(&mut c1).unwrap(), ControlMsg::Pong(u64::MAX));

        let handler = srv.join().unwrap();
        assert_eq!(handler.key_events, vec![3]);
    }
}
