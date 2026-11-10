//! # echo — a customer sends every data packet twice
//!
//! Truth runs 1-2: Vault (S3, 500 B TCP) sends each numbered packet twice,
//! back to back, with the same `seq` and size and a new packet id. Every
//! second's count is even (0 odd seconds of 39 in both runs), and seq 0
//! shows two data packets. The kit's `echo` switch does exactly this:
//! `flow_tick` builds the numbered packet twice, and a retransmit is
//! echoed too (`submissions/egg-hunt-nov6/CANDIDATES.md` #2).
//!
//! **What is measured** (`program.rs`). Every switch watches the data
//! packets (kind 0, seq not 0) that come in from its host ports 100-131
//! [claude: anywhere, keyed on behaviour, not on Vault's address or S3;
//! user accepted]. A *run* is a maximal stretch of consecutive packets
//! from one port with the same seq and size, with no ack (kind 4) going
//! out that port in between. When a run closes, the switch counts it,
//! and counts it as odd if its length is odd. A customer port carries
//! one app's one flow, so consecutive data packets on it come from one
//! sequence counter.
//!
//! Why parity: echo makes every run even (a pair, or two pairs when a
//! retransmit is echoed too), whatever the loss or delay downstream,
//! because the count is taken before the first link. A plain sender's
//! runs have length 1; a retransmit lands after other seqs and is a run
//! of 1 again. Even a sender retransmitting one seq back to back with
//! geometric loss p has odd runs with share 1/(1+p) >= 1/2.
//!
//! Why the ack split: a TCP-like flow whose RTT sits between 1x and 1.5x
//! its pacing interval settles into a spurious-retransmit cycle (RTO =
//! 2 srtt with srtt pulled down to RTT - interval) and sends s, s, s+1,
//! s+1 — all runs even, a false egg. It was found on a slow flow after a
//! failover and restore of its path. In that cycle an ack always crosses
//! the sender's switch between the two sends of s, while echo's copies
//! are ~4 us apart. Same test as spurious-retransmission detection
//! (Eifel, D-SACK): a duplicate with no ack between is a duplicate, not
//! a resend.
//!
//! **Reports** (`switch.rs`). Every 4 s, each switch reports its
//! cumulative (runs, odd) for every port with a closed run, at its own
//! quarter-second slot [claude]. S3, Vault's switch, logs [claude]; the
//! others flood their reports over switch links (the `broken_link`
//! flood), deduplicated by (origin, seq).
//!
//! **The rule** (`detect.rs`). An interval between two of a port's
//! reports (the first counted from zero) passes with at least
//! `MIN_RUNS` = 40 closed runs and at most one in `ODD_SHARE_DENOMINATOR`
//! = 5 odd. The egg is `MIN_INTERVALS` = 3 passing intervals at one
//! (switch, port) [claude].
//! - 40 runs per 4 s is 10 pairs a second; Vault sends 52.5 at load 1.0,
//!   so this judges only ports with enough packets to tell parity from
//!   chance.
//! - A fifth: echo gives no odd runs at all; a plain sender, at least
//!   half. Echo combined with impairment still counts [user].
//! - 3 intervals (12 s): one or two flukes are not a habit.
//!
//! **Log.** One record per report:
//! `[0xec, switch, at_ds u16 LE, n, n x (port - 100, runs u32 LE, odd u32 LE)]`.
//!
//! Real-network analogue: a per-port duplicate-packet counter at the
//! customer edge, like the duplicate-detection in IPFIX/NetFlow exporters
//! or a TAP's dedup statistic, polled every few seconds the way SNMP
//! interface counters are.

pub mod detect;
pub mod record;

#[cfg(feature = "switch")]
pub mod program;
#[cfg(feature = "switch")]
pub mod switch;
#[cfg(all(test, feature = "switch"))]
mod wire_to_vm;

pub use detect::detect;
pub use record::{PortRuns, Report, decode, encode};

#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect::detect);
