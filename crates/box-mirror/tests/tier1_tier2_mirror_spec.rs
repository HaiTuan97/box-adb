//! Executable specification & contract test suite for cross-platform `box-mirror`:
//! - **Tier 1**: Cross-platform Windows + Linux + macOS mirror (`FrameDecoder` trait,
//!   `openh264` YUV420->RGB32 packing, OS-aware modifier routing, `arboard` clipboard loop guard,
//!   OS-independent CLI flag parsing).
//! - **Tier 2**: High-speed Zero-Copy GPU pipeline (`wgpu` + `gpu-video` Vulkan Video /
//!   VideoToolbox Metal / Media Foundation fallback chain, 1-slot latest-frame mailbox,
//!   warm re-attach <30ms first-frame budget, 12-device concurrent stream isolation).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

// ============================================================================
// Shared Contract Types (Target Architecture for Tier 1 & Tier 2)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostOs {
    MacOs,
    Windows,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecoderBackend {
    VideoToolboxZeroCopy,
    VideoToolboxCpu,
    VulkanVideoZeroCopy,
    WindowsMediaFoundation,
    LinuxVaApi,
    OpenH264Cpu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FrameSurface {
    /// Tier 1 path: CPU ARGB buffer (`0x00RRGGBB`) compatible with `minifb`.
    CpuArgb {
        width: usize,
        height: usize,
        pixels: Vec<u32>,
    },
    /// Tier 2 path: Zero-copy GPU texture handle (`CVMetalTexture` / `VkImage` / `ID3D11Texture2D`)
    /// handed straight to `wgpu` without touching CPU RAM.
    GpuTexture {
        width: usize,
        height: usize,
        texture_id: u64,
    },
}

trait FrameDecoder: Send {
    fn backend(&self) -> DecoderBackend;
    fn configure(&mut self, sps_pps: &[u8]) -> Result<(), String>;
    fn decode(&mut self, annexb: &[u8]) -> Result<Option<FrameSurface>, String>;
}

/// Convert packed RGB888 (e.g., `openh264::DecodedYUV::write_rgb8`) to `minifb` `0x00RRGGBB`.
fn rgb8_to_argb32(rgb: &[u8]) -> Vec<u32> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .map(|px| ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | (px[2] as u32))
        .collect()
}

/// Convert BT.601 limited/full YUV420p plane data into `0x00RRGGBB` `Vec<u32>`.
fn yuv420p_to_argb32(y: &[u8], u: &[u8], v: &[u8], w: usize, h: usize) -> Vec<u32> {
    let mut out = vec![0u32; w * h];
    let uv_w = w.div_ceil(2);
    for row in 0..h {
        for col in 0..w {
            let yv = y[row * w + col] as f32;
            let uv_idx = (row / 2) * uv_w + (col / 2);
            let uv = u[uv_idx] as f32 - 128.0;
            let vv = v[uv_idx] as f32 - 128.0;
            let r = (yv + 1.402 * vv).round().clamp(0.0, 255.0) as u32;
            let g = (yv - 0.344136 * uv - 0.714136 * vv)
                .round()
                .clamp(0.0, 255.0) as u32;
            let b = (yv + 1.772 * uv).round().clamp(0.0, 255.0) as u32;
            out[row * w + col] = (r << 16) | (g << 8) | b;
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModifierRole {
    DeviceShortcut,
    AppClipboardOrCtrl,
    WindowClose,
    None,
}

fn classify_shortcut_role(
    os: HostOs,
    alt_held: bool,
    cmd_held: bool,
    ctrl_held: bool,
    key: &str,
) -> ModifierRole {
    match os {
        HostOs::MacOs => {
            if cmd_held && matches!(key, "q" | "w") {
                ModifierRole::WindowClose
            } else if cmd_held || ctrl_held {
                ModifierRole::AppClipboardOrCtrl
            } else if alt_held {
                ModifierRole::DeviceShortcut
            } else {
                ModifierRole::None
            }
        }
        HostOs::Windows | HostOs::Linux => {
            if alt_held && key == "f4" {
                ModifierRole::WindowClose
            } else if ctrl_held {
                ModifierRole::AppClipboardOrCtrl
            } else if alt_held {
                ModifierRole::DeviceShortcut
            } else {
                ModifierRole::None
            }
        }
    }
}

fn decoder_priority_for(os: HostOs) -> &'static [DecoderBackend] {
    match os {
        HostOs::MacOs => &[
            DecoderBackend::VideoToolboxZeroCopy,
            DecoderBackend::VideoToolboxCpu,
            DecoderBackend::OpenH264Cpu,
        ],
        HostOs::Windows => &[
            DecoderBackend::VulkanVideoZeroCopy,
            DecoderBackend::WindowsMediaFoundation,
            DecoderBackend::OpenH264Cpu,
        ],
        HostOs::Linux => &[
            DecoderBackend::VulkanVideoZeroCopy,
            DecoderBackend::LinuxVaApi,
            DecoderBackend::OpenH264Cpu,
        ],
    }
}

fn select_decoder_backend<F>(os: HostOs, mut try_init: F) -> Result<DecoderBackend, String>
where
    F: FnMut(DecoderBackend) -> Result<(), String>,
{
    let mut last_err = String::from("no decoder backends configured");
    for &backend in decoder_priority_for(os) {
        match try_init(backend) {
            Ok(()) => return Ok(backend),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

/// 1-slot latest-frame mailbox (Tier 2): overwrites stale frames so latency never queues up.
struct LatestFrameMailbox {
    slot: Mutex<Option<FrameSurface>>,
    generation: AtomicU64,
    dropped: AtomicUsize,
}

impl LatestFrameMailbox {
    fn new() -> Self {
        Self {
            slot: Mutex::new(None),
            generation: AtomicU64::new(0),
            dropped: AtomicUsize::new(0),
        }
    }

    fn publish(&self, frame: FrameSurface) {
        if let Ok(mut guard) = self.slot.lock() {
            if guard.is_some() {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
            *guard = Some(frame);
            self.generation.fetch_add(1, Ordering::Release);
        }
    }

    fn take_latest(&self) -> Option<(u64, FrameSurface)> {
        let mut guard = self.slot.lock().ok()?;
        let frame = guard.take()?;
        Some((self.generation.load(Ordering::Acquire), frame))
    }
}

struct MockSwDecoder {
    configured: bool,
    width: usize,
    height: usize,
}

impl FrameDecoder for MockSwDecoder {
    fn backend(&self) -> DecoderBackend {
        DecoderBackend::OpenH264Cpu
    }

    fn configure(&mut self, sps_pps: &[u8]) -> Result<(), String> {
        if sps_pps.len() < 4 || &sps_pps[0..4] != b"\x00\x00\x00\x01" {
            return Err("invalid Annex-B SPS/PPS start code".to_owned());
        }
        self.configured = true;
        Ok(())
    }

    fn decode(&mut self, annexb: &[u8]) -> Result<Option<FrameSurface>, String> {
        if !self.configured {
            return Err("decoder not configured with SPS/PPS".to_owned());
        }
        if annexb.is_empty() {
            return Ok(None);
        }
        let pixels = vec![0x0011_2233u32; self.width * self.height];
        Ok(Some(FrameSurface::CpuArgb {
            width: self.width,
            height: self.height,
            pixels,
        }))
    }
}

// ============================================================================
// TIER 1 TESTS: Cross-Platform Windows + Linux + macOS Mirror
// ============================================================================


#[path = "tier1_tier2_mirror_spec/tier2.rs"]
mod tier2;
#[path = "tier1_tier2_mirror_spec/tier1.rs"]
mod tier1;
