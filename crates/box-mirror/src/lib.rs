//! Cross-platform native GUI mirror (`box-mirror`) using Apple VideoToolbox (macOS) or
//! static OpenH264 (Windows/Linux) + minifb + cpal + arboard + box-adb.

pub mod gpu;
mod keymap;

#[cfg(test)]
#[path = "../../../benchmarks/mirror.rs"]
mod microbench;

mod args;
mod audio;
mod clipboard;
mod decoder;
mod device;
mod entry;
mod event;
mod gui;
mod input;
mod legacy;
mod stream;
mod ui;

#[cfg(test)]
mod tests;

pub use audio::AudioRingBuffer;
pub use entry::{run, run_with_prog};
pub use input::pinch_points;
pub use legacy::run_legacy;
