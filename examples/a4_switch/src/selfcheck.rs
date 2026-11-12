//! What the controller observes about its own instruments, for the diary's
//! selfcheck record: whether counters ever arrive, when the first trace
//! reply came back, and how much it rejected or refused.
use crate::diary::SelfCheck;
use switch_program_sdk::*;

/// Trace replies come back as a punt with this reason and protocol 254.
const TRACE_REPLY_REASON: u32 = 0xffff_fffe;
const TRACE_REPLY_PROTO: u8 = 254;

/// The program's linear memory, in 64 KiB pages. Compare with
/// `switch_program.memory_bytes` to see whether the memory upgrade is needed.
#[cfg(target_arch = "wasm32")]
fn memory_pages() -> u64 {
    core::arch::wasm32::memory_size(0) as u64
}

#[cfg(not(target_arch = "wasm32"))]
fn memory_pages() -> u64 {
    0
}

#[derive(Default)]
pub struct Tracker {
    observed: SelfCheck,
}

impl Tracker {
    pub fn on_timer(&mut self, ev: &TimerEvent) {
        self.observed.counters_seen |= !ev.counters.is_empty();
        self.observed.memory_pages = memory_pages();
    }

    pub fn on_punt(&mut self, ev: &PuntEvent) {
        if ev.reason == PuntReason::Custom(TRACE_REPLY_REASON) && ev.ip_proto == TRACE_REPLY_PROTO && self.observed.first_trace_ms == 0 {
            // 0 means none, so a reply in the first millisecond reads as 1.
            self.observed.first_trace_ms = (ev.now_ns / 1_000_000).max(1);
        }
    }

    /// Adds one period's rejected trace replies and refused injections.
    pub fn add_period(&mut self, rejected_replies: u32, inject_refusals: u32) {
        self.observed.rejected_replies += rejected_replies as u64;
        self.observed.inject_refusals += inject_refusals as u64;
    }

    pub fn snapshot(&self) -> SelfCheck {
        self.observed
    }
}
