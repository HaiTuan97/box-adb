//! Active recording session and the global recorder state.

use std::cell::RefCell;
use std::fmt::Display;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::record::state::{MAX_ERR_CHARS, record_path};
use crate::record::ui_target::UiTarget;

struct Active {
    path: PathBuf,
    target: Option<UiTarget>,
    adb_target: Option<(String, String)>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
}

pub fn is_active() -> bool {
    ACTIVE.with(|slot| slot.borrow().is_some())
}

/// Attach the UI element under the pointer to the step being recorded.
pub fn note_target(target: UiTarget) {
    ACTIVE.with(|slot| {
        if let Some(active) = slot.borrow_mut().as_mut() {
            active.target = Some(target);
        }
    });
}

/// Attach the endpoint and resolved physical serial of a mode switch.
pub(crate) fn note_adb_target(socket: String, serial: &str) {
    ACTIVE.with(|slot| {
        if let Some(active) = slot.borrow_mut().as_mut() {
            active.adb_target = Some((socket, serial.to_owned()));
        }
    });
}

/// Run `f` while recording one action step (if recording is enabled).
pub fn with_recording<T, E: Display>(
    argv: &[String],
    f: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    // Nested calls (replay inside a recorded command) belong to the outer step.
    if is_active() {
        return f();
    }
    let Some(path) = record_path() else {
        return f();
    };
    ACTIVE.with(|slot| {
        *slot.borrow_mut() = Some(Active {
            path,
            target: None,
            adb_target: None,
        })
    });
    let started = Instant::now();
    let result = f();
    let active = ACTIVE.with(|slot| slot.borrow_mut().take());
    if let Some(mut active) = active {
        active.append(
            argv,
            started.elapsed(),
            result.as_ref().map(|_| ()).map_err(ToString::to_string),
        );
    }
    result
}

/// Temporarily disable recording for the duration of `f`.
pub fn without_recording<T>(f: impl FnOnce() -> T) -> T {
    let saved = ACTIVE.with(|slot| slot.borrow_mut().take());
    let out = f();
    ACTIVE.with(|slot| *slot.borrow_mut() = saved);
    out
}

impl Active {
    fn append(&mut self, argv: &[String], elapsed: Duration, status: Result<(), String>) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let mut object = json!({
            "v": 1,
            "ts": ts,
            "ms": round2(elapsed.as_secs_f64() * 1000.0),
            "argv": argv,
        });
        if let Some(target) = self.target.take() {
            object["target"] = target.to_json();
        }
        if let Some((socket, serial)) = self.adb_target.take() {
            object["adb_server"] = Value::String(socket);
            object["adb_serial"] = Value::String(serial);
        }
        match status {
            Ok(()) => object["ok"] = Value::Bool(true),
            Err(err) => {
                object["ok"] = Value::Bool(false);
                object["err"] = Value::String(truncate_chars(&err, MAX_ERR_CHARS));
            }
        }
        let mut line = object.to_string().into_bytes();
        line.push(b'\n');
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.path) {
            // One write per line keeps concurrent daemon workers from interleaving.
            let _ = file.write_all(&line);
        }
    }
}

pub(crate) fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    text.chars().take(max).collect()
}
