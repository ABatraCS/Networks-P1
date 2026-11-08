//! # instep — two cameras burst in step on S6 -> S7
//!
//! Truth runs 2 and 3: Cam-A (S6) and Cam-B (S6) each send a frame as one
//! ~155-165 packet line-rate burst about once a second (starts ~0.95 and
//! ~1.05 s apart in run 3), both in the same 100 ms bins, and S6's port
//! toward S7 refuses packets in those bins (84 / 114 / 125 a second at
//! loads 1.0 / 1.25 / 1.5). Which camera loses differs by run (Cam-B in
//! run 1, Cam-A in run 2, alternating per burst in run 3), so the claim
//! reads the bursts, not either camera's loss share.
//!
//! **What is measured** (`program.rs`, `switch.rs`, `recorder.rs`). S6
//! learns its port toward S7 from S7's keepalive and counts every source's
//! data packets whose harness egress is that port, and the port's drops,
//! every 100 ms. Each second it logs ten bins of drops and of each of the
//! 16 busiest sources' packets (`record.rs`).
//!
//! **The rule** (`rule.rs`). Yes when some pair of sources, over at least
//! 20 valid seconds from the pair's first packet to its last:
//! - has shared bursts: maximal runs of bins where either source sends at
//!   least 10 packets, each source 105-195 packets in the run, and the port
//!   refusing at least a tenth of both sources' packets in the run's bins
//!   and the next one;
//! - sends at least 4/5 of each source's packets in shared bursts;
//! - has 3/4 to 5/4 shared bursts per valid second;
//! - holds at least 4/5 of the port's drops in shared bursts.
//!
//! The pair is any pair: no address or switch of a camera is assumed.
//! Invalid or missing seconds split bursts; a malformed log is a no.
//!
//! Real-network analogue: synchronized I-frame microbursts from two
//! cameras overflowing a shared egress buffer, the case per-100 ms
//! source counters (sFlow-style sampling, or INT queue telemetry) catch
//! while 1 s utilisation looks idle.

pub mod record;
pub mod recorder;
pub mod rule;

#[cfg(feature = "switch")]
pub mod program;
#[cfg(feature = "switch")]
pub mod switch;

#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(rule::detect);
