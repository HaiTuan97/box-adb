//! Replay summary counters and formatting.

use serde_json::{Value, json};

use crate::record::active::round2;

#[derive(Debug, Default)]
pub struct ReplaySummary {
    pub total: usize,
    pub executed: usize,
    pub ok: usize,
    pub failed: usize,
    pub skipped: usize,
    pub semantic_hits: usize,
    pub semantic_fallbacks: usize,
    pub elapsed_ms: f64,
    pub polls: usize,
    pub wait_ms: f64,
    pub waits_ok: usize,
    pub wait_timeouts: usize,
    pub expects_ok: usize,
    pub expect_failures: usize,
}

impl ReplaySummary {
    pub fn human(&self) -> String {
        format!(
            "replay: {}/{} ok, {} failed, {} skipped, {} semantic hit(s), {} coordinate fallback(s), {:.0} ms \
             [guards: {} wait(s) ok, {} wait timeout(s), {} expect(s) ok, {} expect failure(s), {} poll(s), {:.0} ms waiting]",
            self.ok,
            self.executed,
            self.failed,
            self.skipped,
            self.semantic_hits,
            self.semantic_fallbacks,
            self.elapsed_ms,
            self.waits_ok,
            self.wait_timeouts,
            self.expects_ok,
            self.expect_failures,
            self.polls,
            self.wait_ms
        )
    }

    pub fn to_json(&self) -> Value {
        json!({
            "total": self.total,
            "executed": self.executed,
            "ok": self.ok,
            "failed": self.failed,
            "skipped": self.skipped,
            "semantic_hits": self.semantic_hits,
            "semantic_fallbacks": self.semantic_fallbacks,
            "elapsed_ms": round2(self.elapsed_ms),
            "polls": self.polls,
            "wait_ms": round2(self.wait_ms),
            "waits_ok": self.waits_ok,
            "wait_timeouts": self.wait_timeouts,
            "expects_ok": self.expects_ok,
            "expect_failures": self.expect_failures,
        })
    }
}
