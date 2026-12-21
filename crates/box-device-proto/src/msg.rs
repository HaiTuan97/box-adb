//! Message and enum definitions for the control channel.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DisplayPowerMode {
    Off = 0,
    On = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchAction {
    Down = 0,
    Up = 1,
    Move = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameFormat {
    Jpeg = 0,
    Png = 1,
    Rgba = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioDirection {
    Downlink = 0,
    Uplink = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioCodec {
    Pcm16 = 0,
    Opus = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MouseAction {
    HoverMove = 0,
    Down = 1,
    Up = 2,
    Move = 3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlMsg {
    Ping(u64),
    Pong(u64),
    SetDisplayPower(DisplayPowerMode),
    SetClipboard { text: String, paste: bool },
    InjectTouch {
        action: TouchAction,
        pointer_id: u64,
        x: i32,
        y: i32,
    },
    InjectKey { keycode: i32 },
    GetUiTree,
    InjectTouchFast {
        action: TouchAction,
        pointer_id: u64,
        x: i32,
        y: i32,
    },
    InjectKeyFast { keycode: i32 },
    UiTreeData(String),
    InjectScroll {
        x: i32,
        y: i32,
        hscroll: i32,
        vscroll: i32,
    },
    InjectKeyMeta { keycode: i32, metastate: i32 },
    DeviceClipboard { seq: u64, text: String },
    FindUiNode { query: String },
    GetFrame {
        max_size: u16,
        format: FrameFormat,
        quality: u8,
    },
    FrameData {
        width: u16,
        height: u16,
        format: FrameFormat,
        data: Vec<u8>,
    },
    AudioConfig {
        direction: AudioDirection,
        codec: AudioCodec,
        sample_rate: u32,
        channels: u8,
    },
    InjectMouse {
        action: MouseAction,
        buttons: u32,
        x: i32,
        y: i32,
    },
    ExecShell { cmd: String },
    ShellOutput { output: String },
    GetUiTreeBin,
    UiTreeBin(Vec<u8>),
    GetClipboard,
    GetUiSnapshot { refresh: bool },
    UiSnapshot(Vec<u8>),
    OperationError(String),
    Shutdown,
}
