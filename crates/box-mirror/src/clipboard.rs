//! Host clipboard access and echo-loop protection.

pub(crate) fn host_clipboard_get() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

pub(crate) fn host_clipboard_set(text: &str) {
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(text.to_owned());
    }
}

#[allow(dead_code)]
#[derive(Default)]
pub(crate) struct ClipboardLoopGuard {
    last_seq: u64,
    last_text: String,
}

#[allow(dead_code)]
impl ClipboardLoopGuard {
    pub(crate) fn should_apply(&mut self, seq: u64, text: &str) -> bool {
        if seq == self.last_seq && text == self.last_text {
            return false;
        }
        self.last_seq = seq;
        self.last_text = text.to_owned();
        true
    }
}
