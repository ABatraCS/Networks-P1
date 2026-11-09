//! # netflix_burst — Netflix live sends TCP in repeated ~2 s bursts
//!
//! Hint from a team that won it: "another netflix egg, where the host
//! repeatedly sends TCP packets to a peer with burst timing". Truth run 2
//! (`submissions/egg-hunt-nov6/CANDIDATES.md` #5): Netflix live,
//! 10.17.72.200/32 inside Netflix's 10.17.72.0/24 at S3, sends 1000 B TCP
//! to its viewers 2 s on, 2 s off, from 0 s, fully acked. C19 and C20
//! (any S3 source, 3 bursts) lost; `PLAN.md` gives the likely reasons and
//! the gate for this third version.
//!
//! **What is measured** (`program.rs`, `switch.rs`). S3 counts TCP data
//! packets (kind 0, ip_proto 6) that come in from its host ports, and
//! their bytes, per source IP, in a 320-key table. Its controller turns
//! the counters into exact 100 ms bins over [0, 39) s and totals as of
//! 39 s [claude: S3 because placement is fixed across runs; per source
//! because Netflix live is a /32 that may share a host port]. Acks (kind
//! 4) are left out, so a bursty sender's receiver never looks bursty.
//!
//! **The rule** (`rule.rs`). A bin is on when it holds at least a quarter
//! of the source's level (the median nonzero bin, at least 5). A burst is
//! a run of 15-25 on bins (1.5-2.5 s) with an off bin on each side; a gap
//! is a run of 15-25 off bins. A burster shows 7 bursts in a row with a
//! gap between each [claude: about 26 s of bursting; from 0 s there are
//! 9, and bursts that start after about 13 s read NO].
//!
//! **The anchor** (`anchor.rs`, `detect.rs`). The egg is a burster beside
//! a steady Netflix-like source in its /24: one that fails the rule and
//! sends at least 390 packets averaging at least 750 B (Netflix 988 B,
//! Vault 500 B) [claude: a carve-out stays inside its parent's /24, as
//! C16's did].
//!
//! **Log** (`record.rs`). Every burster and every other source in its /24,
//! at most 16, each as its totals and full 390-bin profile, so the
//! detector reruns the rule and the anchor on the counts themselves. An
//! inconsistent capture logs an invalid marker.
//!
//! Real-network analogue: per-flow interval counters at the customer edge,
//! as NetFlow/IPFIX exporters keep, read against the ON-OFF chunk-fetch
//! pattern that traffic classifiers use to spot adaptive video streaming.

pub mod anchor;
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
