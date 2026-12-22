//! Action-step recorder and replayer for device commands.
//!
//! When recording is enabled (`box-adb record start`, or `BOX_ADB_RECORD=1`),
//! every executed `box-adb device` command is appended to a JSONL file as one
//! object per line: argv, duration, result, and (for pointer actions) the UI
//! element that was under the finger. `box-adb replay` later re-runs those
//! steps, optionally re-resolving recorded tap targets by UI identity instead
//! of raw coordinates.
//!
//! Recording is opt-in and costs one small file append per command.

mod active;
mod guard;
mod replay;
mod state;
mod step;
mod summary;
mod targeting;
mod ui_target;

#[cfg(test)]
mod test;

pub(crate) use active::note_adb_target;
pub use active::{is_active, note_target, with_recording, without_recording};
pub use guard::{DEFAULT_POLL_MS, DEFAULT_SETTLE_MS, DEFAULT_TIMEOUT_MS, Selector, StepFailure, StepOutcome, UiCondition, run_step_guarded};
pub use replay::{ReplayOptions, parse_replay_options};
pub use state::{
    DEFAULT_FILE, RECORD_ENV, STATE_FILE, clear, default_record_path, record_path, start,
    state_dir, state_path, status, stop,
};
pub use step::{ActionStep, load_steps};
pub use summary::ReplaySummary;
pub use targeting::{explicit_target, find_target, rewrite_pointer, target_at};
pub use ui_target::UiTarget;
