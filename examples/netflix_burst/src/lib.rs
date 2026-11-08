//! # netflix_burst — a customer sends TCP in repeated 1-4 s bursts
//!
//! Hint from a team that won it: "another netflix egg, where the host
//! repeatedly sends TCP packets to a peer with burst timing". Truth run 2
//! (`submissions/egg-hunt-nov6/CANDIDATES.md` #5): Netflix live,
//! 10.17.72.200/32 inside Netflix's 10.17.72.0/24 at S3, sends 1000 B TCP
//! to its viewers 2 s on, 2 s off, from 0 s, fully acked. The kit's
//! `amazon` preset is exactly this on/off sender; it stays silent while
//! off, even for retransmits.
//!
//! **What is measured** (`program.rs`, `switch.rs`). S3 counts TCP data
//! packets (kind 0, ip_proto 6) that come in from its host ports, per
//! source IP, in a 320-key table, and its controller turns the counters
//! into exact 100 ms bins over [0, 39) s [claude: S3 because placement is
//! fixed across runs; per source because Netflix live is a /32 that may
//! share a host port]. Acks (kind 4) are left out, so a bursty sender's
//! receiver never looks bursty.
//!
//! **The rule** (`rule.rs`). A bin is on when it holds at least a quarter
//! of the source's level (the median nonzero bin, at least 5). A burst is
//! a run of 9-41 on bins with an off bin on each side; a gap is a run of
//! 9-41 off bins [user: any 1-4 s, not just the truth runs' 2 s, because
//! all three truth runs share one deal and a hidden run may deal the
//! timing afresh; claude: a burst off the bin grid reads one bin long and
//! a gap one bin short, so 9-41 holds every 1-4 s timing at any phase,
//! and Amazon's 8 s and sub-second flicker stay out]. The egg is 3 bursts
//! in a row with a gap between each [claude: 3 lets 2/2 bursts start as
//! late as ~29 s and still rejects a sender that bursts only twice].
//!
//! **Log** (`record.rs`). Only sources that pass are logged, at most 16,
//! each as its full 390-bin profile, so the detector reruns the rule on
//! the counts themselves. An inconsistent capture logs an invalid marker.
//!
//! Real-network analogue: per-flow interval counters at the customer edge,
//! as NetFlow/IPFIX exporters keep, read against the ON-OFF chunk-fetch
//! pattern that traffic classifiers use to spot adaptive video streaming.

pub mod detect;
pub mod record;
pub mod rule;

#[cfg(feature = "switch")]
pub mod program;
#[cfg(feature = "switch")]
pub mod switch;
#[cfg(all(test, feature = "switch"))]
mod wire_to_vm;

pub use detect::detect;

#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect::detect);

pub const TICK_NS: u64 = 100_000_000;
pub const BINS: usize = 390;
/// A bin whose count is not known (a callback was missed).
pub const UNKNOWN: u32 = u32::MAX;
