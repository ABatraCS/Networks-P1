//! # our_logger — the wide logger for truth runs
//!
//! Started from `broken_link` and kept its chain: a switch notices, makes a
//! record, and the record is written by the logging switch or flooded to it
//! as a report. What it notices is wider, because a truth run is for
//! looking around before we know what the eggs are.
//!
//! **Traffic, per range, TCP / UDP / other / ACK.** Truth builds count actual
//! source endpoints at host ingress and destination endpoints before host
//! egress queues. ACKs belong to their actual local sender/receiver. Receive
//! counts are offered traffic, not proof of delivery. Known endpoints use the
//! startup LPM contract; unknown endpoints use bounded exact /32 keys, with
//! collisions explicitly included in the unresolved bucket.
//!
//! One-second counts retain the change/repeat/10-second-refresh policy.
//! Reports carry full IPv4 addresses and prefix lengths; the log introduces
//! dictionary entries before compact byte IDs. Older tags keep their original
//! sender-based meanings. See ADDRESS_FORMAT.md for layout and limits.
//!
//! **New connections, per customer, per second.** A data packet from a host
//! whose (source, destination) pair this switch has never seen is a new
//! connection. A register of 4096 slots, indexed by a mix of the two
//! addresses, remembers the pairs seen; a new one bumps a counter for its
//! customer and is punted, so the controller learns both addresses. It
//! costs one punt per connection, never one per packet. A scanner opens
//! one per address it reaches; a stream to its peer, one in all.
//!
//! **Latency, per port, per second.** Every keepalive punted to the controller
//! gives `arrived_ns - sent_ns`, the link's one-way delay toward us. Each
//! window the switch reports how many it heard on each port, and the 1st,
//! 50th and 99th percentile of their delay. A saturated link loses
//! keepalives, so the count says how much of the window the percentiles
//! saw.
//!
//! **Silence.** As in `broken_link`: a port quiet for `QUIET` keepalive
//! periods makes a `SILENT` record, and one that speaks again a `HEARD`.
//!
//! **Capacity.** Each switch reports the link speed of every port it was
//! told about at start, once, generated on its third timer and sent at
//! the next staggered report slot. By then the logging switch holds the log
//! and has written CUSTOMERS. Join it to LATENCY on
//! (switch, port) to learn which neighbour a port faces.
//!
//! Locally generated records share reports every two seconds, staggered by
//! switch ID; the final drain starts at 39.0..39.2 s. Sampling timestamps
//! stay unchanged. See `REPORT_BATCHING.md` for output limits and end handling.
//!
//! **The log** is a sequence of records, each led by its tag, little-endian:
//!
//! ```text
//! 19 SILENT / 20 HEARD [tag][switch u8][neighbour u8][port u16][at_ms u16]
//! 1 SILENT / 2 HEARD   legacy/long runs: same, with [at_ms u32]
//! 3 CUSTOMERS         [tag][n u8] n x [prefix u32][len u8]
//! 13 TRAFFIC          [tag][switch u8][sec u16][n u8] n x [cust u8][class u8][pkts u16][bytes u24]
//!                     (class | 0x80: packets with no sequence number;
//!                      class 4: new connections, pkts the count, bytes 0)
//! 4 TRAFFIC (old)     the same with [bytes u32]
//! 6 PAIRS             [tag][switch u8][sec u16][n u8] n x [src u32][dst u32]
//! 5 LATENCY (old)     [tag][switch u8][end_s u16][n u8] n x [port u16][neighbour u8][count u16][p1 u32][p50 u32][p99 u32]
//! 12 LATENCY          [tag][switch u8][end_s u16][n u8] n x [port u8][neighbour u8][count u8][p1 u16][p50 u16][p99 u16]
//!                     (delays in 10 us; port, count and delays saturate)
//! 7 CAPACITY          [tag][switch u8][n u8] n x [port u16][kbps u32]
//! 8 DROPS             [tag][switch u8][sec u16][n u8] n x [port u16][customer u32][report u32]
//! 14 LINKS            [tag][switch u8][sec u16][n u8] n x [port u8][bytes u24]
//! 9 LINKS (old)       [tag][switch u8][sec u16][n u8] n x [port u16][bytes u32]
//! 26 LATENCY_DELTA    [tag][switch u8][end_s u16][n u8] n x [row u8][flags u8], then per
//!                     flag 1 [neighbour u8], 2 [count u8], 4 [delay u16] (p1 = p50 = p99),
//!                     8 [p1 u16][p50 u16][p99 u16]
//!                     (the logging switch's, when shorter, for a LATENCY whose ports
//!                      match the last 12 written for its switch; a row left out is as
//!                      there; see `written`)
//! 10 ROUTES           [tag][switch u8][sec u16][n u8] n x [cust u8][dir u8][ports u8]
//!                     (on change, and every route every 10 s; see `Route`)
//! 16 PORT_TRAFFIC     legacy: as 13, with `cust` a host port
//!                     (a cell on change and the second after, and every
//!                     cell every 10 s; see `HOLD_PCT`)
//! 18 CUSTOMER_DELTA   as 13, with byte-sized customer ID; on change + refresh
//! 17 HOSTS (legacy)   [tag][switch u8][n u8] n x [port u8][addr u32]
//!                     (when a port is first named, and every 10 s)
//! 15 MINTTL           [tag][switch u8][end_s u16][n u8] n x [port u8][ttl u8]
//!                     (every 5 s; port 100 = any host port)
//! 27 HOST_TTLS        [tag][switch u8][end_s u16][steps u8][n u8] n x [count u8]
//!                     (`ladder` only, every 1 s: UDP packets in on any host
//!                      port at TTL 0..n-1, and how many were a sender's
//!                      next rung; saturating; see `ladder`)
//! 25 SIZE_QUARTILES_LOG [tag][switch u8][window u8][n u8]
//!                     n x [customer u8][samples u8][p25 u8][p50 u8][p75 u8]
//!                     size code 0=zero, 1..254=2^((code-1)/16) bytes, 255=overflow
//! 24 SIZE_QUINTILES_WINDOW [tag][switch u8][window u8][n u8]; same rows as 23
//!                     windows 0..6: [5*w,5*w+5); window 7: [35,39)
//! 23 SIZE_QUINTILES   [tag][switch u8][start_s u16][end_s u16][n u8]
//!                     n x [customer u8][samples u8][p20 u16][p40 u16][p60 u16][p80 u16][p100 u16]
//!                     sampled ingress data sizes, in bytes; five-second windows
//! 22 LOW_TTL_HOSTS    [tag][arrival_ms u16][switch u8][port u16][ttl u8][src_customer u8][src_host u8][dst_customer u8][dst_host u8]
//!                     /24: host suffix; /32: zero padding. ID 0: unknown.
//! 21 LOW_TTL (legacy)          [tag][arrival_ms u16][switch u8][port u16][ttl u8][src_customer u8][dst_customer u8]
//!                     truth builds: new minima below 59, 5-token cap, +1 token/s
//! 11 MINTTL (old)     the same with [port u16]
//!                     (13-15: bytes and ports saturate; a 10 Mbps port moves
//!                      1.25 MB a second, 7% of a u24)
//! ```
//!
//! TRAFFIC cells with `class | 0x40` count packets leaving the network
//! at `switch`, to a host, rather than entering it.
//!
//! `cust` is 0 for a source in no range and `k + 1` for row `k` of
//! CUSTOMERS, which the logging switch writes first; latencies are in
//! microseconds. `src/bin/print.rs` reads it back.

pub mod addressed;
pub mod bursts;
pub mod held;
mod ladder;
mod low_ttl;
#[cfg(test)]
mod report_tests;
#[cfg(all(test,feature="run3"))]
mod run3_controller_tests;
mod size_quintiles;
pub use size_quintiles::{LOG_SIZE_OVERFLOW_BYTES, decode_log_size, encode_log_size};
pub mod fine_series;
pub mod resolve;
pub mod run3;
pub mod run3_summary;
pub mod run3_export;
pub mod run3_discovery;
#[cfg(all(test, feature="run3"))]
mod run3_transport;
mod written;
mod log_ips;
mod legacy_log_ips;

use std::collections::{BTreeMap, HashMap, HashSet};
use switch_program_sdk::*;

/// The switch that writes the log. Every other switch reports to it. S7
/// is the middle of the hidden 3x5 grid. With the `practice` feature it is
/// S1, the practice network's hub: of its six switches it had the fewest
/// reports refused on the way (119 on truth run-c at load 1.5, against
/// 177-399), and every one logs everything. With `delay` it is S1 too,
/// one end of the link that build watches. With `traceroute` it is
/// `TRACE_LOGGER`, and with `ladder` too. With `linkfail` it is S1 as well: an end of two of the
/// three links that build watches (0-1, 1-6), and one or two hops from the
/// third (10-11). With `portstats` it is S12: one end of 12-13, so S13's
/// records travel one hop, S7's one and S6's two; and not S7, which in
/// truth run 1 ran past its 80 events a second.
pub const LOGGER: u32 = if cfg!(feature = "delay1314") {
    14
} else if cfg!(feature = "portstats") || cfg!(feature = "wireloss") {
    12
} else if cfg!(feature = "practice") || cfg!(feature = "delay") || cfg!(feature = "linkfail") {
    1
} else if cfg!(feature = "traceroute") || cfg!(feature = "ladder") {
    TRACE_LOGGER
} else if cfg!(feature = "traffic") {
    TRAFFIC_LOGGER
} else if cfg!(feature = "login") {
    8
} else {
    7
};
/// With `delay`, the only switches that make records: the two ends of
/// link 1-2.
pub const DELAY_SWITCHES: [u32; 2] = if cfg!(feature = "delay1314") { [13, 14] } else { [1, 2] };
/// With `traffic`, the logging switch: S3, one hop from both S2 and S8 on
/// the grid, and quiet (under 0.7 Mbit/s in on any port in truth run 1).
pub const TRAFFIC_LOGGER: u32 = 3;
/// With `traffic`, the only switches that make records, and only
/// TRAFFIC: S2 (egg 31, the UDP flood) and S8 (egg 32, Login stopping).
pub const TRAFFIC_SWITCHES: [u32; 2] = [2, 8];
/// With `traffic`, ranges counted on their own whatever the contract
/// says, and ahead of it: the second Login, 10.11.92.0/24 at S8 in truth
/// run 1. It is not in the contract (no preset), so without this it is
/// only "unknown". A per-prefix ACL counter, configured by hand.
pub const TRAFFIC_PINNED: [(u32, u8); 1] = [(0x0a0b_5c00, 24)];
/// With `portstats`, the links watched: only their ends make records, and
/// only about the port facing the other end (eggs 28 and 29).
pub const PORTSTATS_LINKS: [(u32, u32); 2] = [(12, 13), (6, 7)];
/// With `traceroute`, the logging switch: S4, Mapper's own switch, where
/// its TTL ladder starts. A grid corner (two links), so few report copies
/// reach it, and its own host port's rows never travel.
pub const TRACE_LOGGER: u32 = 4;
/// With `traceroute`, a MINTTL row is sent only at or under this TTL. A
/// customer's packets arrive at 63 at its own switch and lose one a hop,
/// and no grid path is longer than 7 hops, so 8 leaves out every
/// ordinary packet and keeps a ladder's and a loop's.
pub const TRACE_LOW_TTL: u8 = 8;
/// With `ladder`, the TTLs a HOST_TTLS record counts, from 0 up: Mapper's
/// ladder (TTL 1-8 sent) arrives at S4 as 0-7.
pub const LADDER_RUNGS: usize = 8;
/// Builds that never read PAIRS or CUSTOMERS skip both: the new-pair punt
/// costs events, and the customer list costs bytes.
const NO_PAIRS: bool = cfg!(feature = "wireloss") || cfg!(feature = "login") || cfg!(feature = "delay") || cfg!(feature = "traceroute") || cfg!(feature = "ladder") || cfg!(feature = "linkfail") || cfg!(feature = "portstats");
/// With `linkfail`, the links whose SILENT and HEARD records are sent: two
/// links that went down together in truth run 1 (0-1 and 10-11, egg 25)
/// and one that flapped (1-6, egg 26). Only their ends send anything.
pub const LINKFAIL_LINKS: [(u8, u8); 3] = [(0, 1), (10, 11), (1, 6)];
/// With `linkfail`, how often (in timer ticks) an end of a watched link
/// sends every SILENT and HEARD it has made again, so one lost on the way
/// (a partitioned end, a full report queue) still reaches the log. The
/// logging switch writes each one once.
pub const LINKFAIL_RESTATE_TICKS: u64 = 20;
/// With `linkfail`, the most SILENT and HEARD records a switch keeps to
/// send again: the newest. 64 x 9 B fits one report.
const LINKFAIL_HISTORY: usize = 64;
/// The most the logging switch writes, one byte under the cap: 64 KB in
/// a truth run (the `links` build), 24 KB in a claim (`delay` among
/// them), 16 KB in a practice claim. A record that would pass it is
/// skipped here rather than lost by the simulator, and later, smaller
/// ones still go in.
pub const LOG_LIMIT_BYTES: usize = if cfg!(feature = "links") && !cfg!(feature = "delay") && !cfg!(feature = "portstats") && !cfg!(feature = "wireloss") {
    64 * 1024
} else if cfg!(feature = "practice") {
    16 * 1024
} else {
    24 * 1024
} - 1;
/// The `ip_proto` of our reports; nothing else in the network uses it.
const PROTO_REPORT: u8 = 93;
const REPORT_IP: u32 = 0xe000_0007; // 224.0.0.7
/// A port is silent after this many keepalive periods without one.
const QUIET: u64 = 10;
const TICK_NS: u64 = 100_000_000; // 100 ms

/// Hosts attach at port 100 and up; switch-to-switch ports are below.
pub const APP_PORT: u16 = 100;
/// Truth traffic is sent on change, with periodic full refreshes.
pub const DELTA_CUSTOMERS: bool = cfg!(feature = "routes");
/// Byte-sized customer IDs; zero is unknown. Truth builds retain the full
/// contract, claim builds retain their existing 15-customer footprint.
pub const MAX_CUSTOMERS: usize = if cfg!(feature = "routes") { 255 } else { 15 };
/// Overflow port used in legacy PORT_TRAFFIC logs (read compatibility only).
pub const OVERFLOW_PORT: u8 = 255;
/// What a packet is counted as: anything else, TCP, UDP, or an ack (kind
/// 4, credited to the customer it acknowledges).
pub const CLASSES: u32 = 4;
pub const CLASS_NAMES: [&str; CLASSES as usize] = ["other", "tcp", "udp", "ack"];
pub const CLASS_ACK: u8 = 3;
const KIND_ACK: u64 = 4;
/// A packet with no sequence number (`seq` reads 0) is counted in a second
/// copy of the slots (see `OurLogger::unnumbered`), and its cells carry
/// this bit in `class`. Customers number every packet, TCP and UDP, from
/// 0, so a flow's first packet lands here too; planted traffic is never
/// numbered.
pub const UNNUMBERED_BIT: u8 = 0x80;
/// A packet leaving the network, to a host, is counted in a third copy of
/// the slots, and its cells carry this bit in `class`.
pub const EGRESS_BIT: u8 = 0x40;
const T_CUST: u32 = 1;
const C_PKTS: u32 = 1;
/// Bytes per slot, then one new-connection counter per customer ID
/// (see `OurLogger::byte_slots`).
const C_BYTES: u32 = 2;
/// Bytes in on each switch port, indexed by port; reports are left out.
/// A grid switch has at most 4 switch ports; a higher one is not counted
/// (a counter index past the end is a no-op).
const C_LINK: u32 = 4;
const LINK_SLOTS: u32 = 8;
/// Customer packets in per (TTL, port class), at slot `ttl * 5 + class`:
/// class 0-3 is switch port 0-3, 4 any host port. TTL 64 also stands for
/// any higher; the TTL is as the switch sees it, after its decrement.
const C_TTL: u32 = 6;
pub const TTL_CLASSES: u32 = 5;
const TTL_CAP: u32 = 64;
const TTL_SLOTS: u32 = (TTL_CAP + 1) * TTL_CLASSES;
/// The seconds each MINTTL window covers.
const TTL_WINDOW_S: u64 = 1;
/// Packets leaving by each port, per customer and direction: slot
/// `(cust + 1) * 16 + dir * 8 + idx` (see [`Route`] for `idx`).
const C_ROUTE: u32 = 5;
const ROUTE_BLOCK: u32 = 16;
/// `harness_egress` reads a host port `100 + h` as `101 + h`; less this
/// is its `idx`, `5 + h`.
const HOST_IDX_SHIFT: u32 = APP_PORT as u32 + 1 - Route::FIRST_HOST_IDX as u32;
/// Every ROUTES_REFRESH_S seconds a switch repeats its whole route table,
/// so a lost report hides a change for at most that long.
const ROUTES_REFRESH_S: u64 = 10;
/// In the truth build a slot's cell is sent only when its second moved from the
/// one last sent by more than HOLD_PCT percent (and a packet), as 0 when it
/// stops, and again every TRAFFIC_REFRESH_S seconds; `src/held.rs` carries
/// it to the seconds between. A move is sent again the second after, so one
/// lost report loses only its own second. New-connection cells are always
/// sent.
pub const HOLD_PCT: u64 = 10;
pub const TRAFFIC_REFRESH_S: u16 = 10;
/// Every (source, destination) pair seen, one slot each (or shared, by
/// chance). Never cleared: a pair is new once per run.
const R_SEEN: u32 = 1;
const SEEN_MASK: u32 = 0xFFF;
/// Mixed into the destination before the add, so A->B and B->A differ.
const PAIR_MIX: u32 = 0xA5A;
const PUNT_NEW_PAIR: u32 = 3;
/// Packet metadata shared between stages.
const M_BASE: u32 = 10;
const M_CUSTOMER: u32 = 18;
const M_EDGE: u32 = 11;
const M_IDX: u32 = 12;
const M_HIT: u32 = 13;
const M_ACK: u32 = 14;
const M_NEW: u32 = 15;
const M_OUT: u32 = 16;
const M_OIDX: u32 = 17;
const SECOND_NS: u64 = 1_000_000_000;
const WINDOW_NS: u64 = SECOND_NS;
/// The handout's run length. No timer fires at its end, so the last
/// latency window closes a second early, with time to reach the log.
const RUN_NS: u64 = 40 * SECOND_NS;
const LAST_WINDOW_NS: u64 = RUN_NS - SECOND_NS;
/// LATENCY goes in last, into whatever room the cap leaves. The logging
/// switch holds every LATENCY record it gets and, from this time on (after
/// the last window, 39 s, has reached it), writes them: the even windows
/// first, so the whole run is there at 0.5 Hz, then the odd ones, until
/// the log is full.
const LATENCY_FLUSH_NS: u64 = LAST_WINDOW_NS + 200_000_000;
/// LATENCY bytes written per timer while flushing: a call may return at
/// most 4096 B of actions, and the timer's own records share them.
const LATENCY_FLUSH_BYTES: usize = 3_000;
/// LATENCY records taken per timer while flushing, however small they are
/// written: each costs fuel, and a call has 4M.
const LATENCY_FLUSH_RECORDS: usize = 150;
/// Room LATENCY never takes, kept for records that arrive after the flush
/// starts. Far switches' last second (TRAFFIC, LINKS, DROPS, MINTTL for
/// 38-39 s, ~1 KB in all) can reach the logger after 39.2 s when the
/// paths to it are full.
const LATENCY_RESERVE_BYTES: usize = 2_048;
/// Traffic cells per report, so a report stays well inside a packet.
const MAX_CELLS: usize = 100;

pub const TAG_SILENT: u8 = 1;
pub const TAG_HEARD: u8 = 2;
/// Millisecond timestamps through 65.535 s; older tags retain u32 timestamps.
pub const TAG_SILENT_SHORT: u8 = 19;
pub const TAG_HEARD_SHORT: u8 = 20;
pub const TAG_CUSTOMERS: u8 = 3;
pub const TAG_TRAFFIC: u8 = 4;
/// LATENCY as first written: 17 B a port. Still decoded, never written.
pub const TAG_LATENCY: u8 = 5;
/// LATENCY as written now: 9 B a port (see the format table).
pub const TAG_LATENCY_SHORT: u8 = 12;
/// The unit of a short LATENCY row's delays: 10 us, so a u16 reaches 655 ms.
pub const LATENCY_UNIT_US: u32 = 10;
pub const TAG_PAIRS: u8 = 6;
pub const TAG_CAPACITY: u8 = 7;
pub const TAG_DROPS: u8 = 8;
pub const TAG_LINKS: u8 = 9;
pub const TAG_ROUTES: u8 = 10;
pub const TAG_MIN_TTL: u8 = 11;
/// TRAFFIC, LINKS and MINTTL as written now: a cell's bytes in 3 B, a
/// port in 1 (see the format table). The old tags are still decoded.
pub const TAG_TRAFFIC_SHORT: u8 = 13;
pub const TAG_LINKS_SHORT: u8 = 14;
pub const TAG_MIN_TTL_SHORT: u8 = 15;
/// Legacy host-port traffic and address records, decoded for old logs.
pub const TAG_PORT_TRAFFIC: u8 = 16;
pub const TAG_HOSTS: u8 = 17;
/// Customer deltas: byte-sized IDs in both reports and the final log.
pub const TAG_CUSTOMER_DELTA: u8 = 18;
pub const TAG_LOW_TTL: u8 = 21; // legacy customer-only events
pub const TAG_LOW_TTL_HOSTS: u8 = 22;
pub const TAG_SIZE_QUINTILES: u8 = 23;
pub const TAG_SIZE_QUINTILES_WINDOW: u8 = 24;
pub const TAG_SIZE_QUARTILES_LOG: u8 = 25;
/// LATENCY as only the rows that moved since the last written for its
/// switch (see `written`).
pub const TAG_LATENCY_DELTA: u8 = 26;
/// Each second's host-port packets at TTL 0-7 (the `ladder` build).
pub const TAG_HOST_TTLS: u8 = 27;
/// The most a short record's 3-byte byte count holds; more saturates.
const U24_MAX: u32 = (1 << 24) - 1;
/// The timer CAPACITY goes out on: after the logger's CUSTOMERS (timer 1).
const CAPACITY_TICK: u64 = 2;
/// The class of a traffic cell that counts new connections.
pub const CLASS_NEW: u8 = 4;
/// Pairs per PAIRS record, so a report stays well inside a packet.
const MAX_PAIRS: usize = 100;
/// Record bytes per report: a full TRAFFIC or PAIRS record, the most one
/// report carried before records were bundled.
const BUNDLE_BYTES: usize = 5 + 8 * MAX_CELLS;
const REPORT_PERIOD_NS: u64 = 2 * SECOND_NS;
// Keep room for the ScheduleTimer action appended after sending.
const REPORT_ACTION_BYTES: usize = 4096 - 32;

/// One customer's packets of one class, in one second, at one switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub cust: u8,
    pub class: u8,
    pub pkts: u16,
    pub bytes: u32,
}

/// What one egress port refused in a second: customer packets, and our
/// own reports (the port's queue 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dropped {
    pub port: u16,
    pub customer: u32,
    pub report: u32,
}

/// The ports one customer's packets left `switch` by, in one direction:
/// `dir` 0 is its data (toward its peer), 1 the acks it gets back
/// (toward the customer). Bit `idx` of `ports` is set for each port used:
/// `idx` 1-4 is switch port `idx - 1`, 5-7 host port `100 + idx - 5`
/// (7 also stands for any higher host port). A split route sets two bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    pub cust: u8,
    pub dir: u8,
    pub ports: u8,
}

impl Route {
    pub const FIRST_HOST_IDX: u8 = 5;
    const MAX_IDX: u8 = 7;

    /// The port numbers in `ports`, lowest first.
    pub fn port_list(&self) -> Vec<u16> {
        (1..=Self::MAX_IDX)
            .filter(|i| self.ports & (1 << i) != 0)
            .map(|i| { if i < Self::FIRST_HOST_IDX { i as u16 - 1 } else { APP_PORT + (i - Self::FIRST_HOST_IDX) as u16
                } })
            .collect()
    }
}

/// One port's keepalive delay over a window, in microseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortLatency {
    pub port: u16,
    pub neighbour: u8,
    pub count: u16,
    pub p1: u32,
    pub p50: u32,
    pub p99: u32,
}

/// Fixed two-byte endpoint: customer ID followed by host suffix.
/// /24 uses the low IP byte; /32 uses zero padding. Customer 0 is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomerHost {
    pub customer: u8,
    pub host: u8,
}
impl CustomerHost {
    pub fn from_ip(addr: u32, customers: &[(u32, u8)]) -> Self {
        let customer = low_ttl::customer(addr, customers);
        let host = match customer.checked_sub(1).and_then(|i| customers.get(i as usize)) {
            Some((_, 24)) => addr as u8,
            _ => 0,
        };
        Self { customer, host }
    }
    /// None means unknown, missing map, unsupported prefix, or invalid /32 padding.
    pub fn ip(self, customers: &[(u32, u8)]) -> Option<u32> {
        let &(prefix, len) = customers.get(self.customer.checked_sub(1)? as usize)?;
        match len {
            24 => Some((prefix & 0xffff_ff00) | self.host as u32),
            32 if self.host == 0 => Some(prefix),
            _ => None,
        }
    }
}

/// Estimated packet-size quintiles from at most eight ingress samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeQuintile {
    pub customer: u8,
    pub samples: u8,
    /// p20, p40, p60, p80, p100, nearest rank, in whole bytes.
    pub bytes: [u16; 5],
}

/// Fixed five-byte row: customer, sample count, and three logarithmic codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeQuartile {
    pub customer: u8,
    pub samples: u8,
    /// p25, p50, p75; 0 = zero, 1..254 = log sizes, 255 = overflow.
    pub codes: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    Run3(run3::Report),
    Fine(fine_series::Report),
    AddressTraffic { switch: u8, sec: u16, cells: Vec<addressed::AddressCell> },
    AddressMap { first: u8, ranges: Vec<(u32, u8)> },
    LocalTraffic { switch: u8, sec: u16, cells: Vec<Cell> },
    Bursts(bursts::Report),
    SizeQuartiles { switch: u8, window: u8, rows: Vec<SizeQuartile> },
    SizeQuintiles { switch: u8, start_s: u16, end_s: u16, rows: Vec<SizeQuintile> },
    /// Low-TTL event with fixed-width exact endpoints for /24 and /32 ranges.
    LowTtlHosts { at_ms: u16, switch: u8, port: u16, ttl: u8, src: CustomerHost, dst: CustomerHost },
    /// A rate-limited packet observation, using arrival time and actual IP endpoints.
    LowTtl { at_ms: u16, switch: u8, port: u16, ttl: u8, src_customer: u8, dst_customer: u8 },
    /// A port of `switch` toward `neighbour` went quiet (`silent`) or spoke
    /// again, at `at_ms`.
    Link { silent: bool, switch: u8, neighbour: u8, port: u16, at_ms: u32 },
    /// The customer list, in the order `cust - 1` indexes.
    Customers(Vec<(u32, u8)>),
    /// What entered the network at `switch` during second `sec`.
    Traffic { switch: u8, sec: u16, cells: Vec<Cell> },
    /// TRAFFIC with each cell's `cust` the host port it was counted at,
    /// or OVERFLOW_PORT in legacy logs.
    PortTraffic { switch: u8, sec: u16, cells: Vec<Cell> },
    /// On-change counters, keyed by source IP (ACK destination IP).
    /// Reconstruct with `held::filled` before treating as per-second Traffic.
    CustomerDelta { switch: u8, sec: u16, cells: Vec<Cell> },
    /// The address first heard from or to each host port of `switch`.
    Hosts { switch: u8, hosts: Vec<(u8, u32)> },
    /// Keepalive delay on each port of `switch`, in the window ending at `end_s`.
    Latency { switch: u8, end_s: u16, ports: Vec<PortLatency> },
    /// New connections (source, destination) punted at `switch` during `sec`.
    Pairs { switch: u8, sec: u16, pairs: Vec<(u32, u32)> },
    /// Each port of `switch` and its link's speed, in kbit/s.
    Capacity { switch: u8, ports: Vec<(u16, u32)> },
    /// The ports of `switch` that refused packets during `sec`.
    Drops { switch: u8, sec: u16, ports: Vec<Dropped> },
    /// Bytes in on each switch port of `switch` during `sec`.
    Links { switch: u8, sec: u16, ports: Vec<(u16, u32)> },
    /// The routes at `switch` that changed during `sec` (every route, on a
    /// refresh). Each holds from `sec` until the next one for its
    /// (switch, cust, dir).
    Routes { switch: u8, sec: u16, routes: Vec<Route> },
    /// The lowest TTL of a customer packet in on each port of `switch` in
    /// the window ending at `end_s`: a switch port, or 100 for any host
    /// port. A port nothing came in on is left out.
    MinTtl { switch: u8, end_s: u16, ports: Vec<(u16, u8)> },
    /// UDP packets in on any host port of `switch` in the second ending
    /// at `end_s`: `counts[t]` at TTL t as the switch sees it, from 0 up,
    /// and `steps` of them a step of their sender's ladder (see `ladder`),
    /// each saturating at 255.
    HostTtls { switch: u8, end_s: u16, steps: u8, counts: Vec<u8> },
}

impl Record {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        match self {
            Record::Run3(r) => return r.encode(),
            Record::Fine(r) => return r.encode(),
            Record::AddressTraffic { .. } | Record::AddressMap { .. } | Record::LocalTraffic { .. } => return addressed::encode(self),
            Record::Bursts(r) => return r.encode(),
            Record::SizeQuartiles { switch, window, rows } => {
                b.extend_from_slice(&[TAG_SIZE_QUARTILES_LOG, *switch, *window, rows.len() as u8]);
                for row in rows {
                    b.extend_from_slice(&[row.customer, row.samples]);
                    b.extend_from_slice(&row.codes);
                }
            }
            Record::SizeQuintiles { switch, start_s, end_s, rows } => {
                let window = if *start_s == 35 && *end_s == 39 { Some(7) }
                    else if *start_s <= 30 && *start_s % 5 == 0 && *end_s == *start_s + 5 { Some((*start_s / 5) as u8) }
                    else { None };
                if let Some(window) = window {
                    b.extend_from_slice(&[TAG_SIZE_QUINTILES_WINDOW, *switch, window, rows.len() as u8]);
                } else {
                    b.extend_from_slice(&[TAG_SIZE_QUINTILES, *switch]);
                    b.extend_from_slice(&start_s.to_le_bytes());
                    b.extend_from_slice(&end_s.to_le_bytes());
                    b.push(rows.len() as u8);
                }
                for row in rows {
                    b.extend_from_slice(&[row.customer, row.samples]);
                    for value in row.bytes { b.extend_from_slice(&value.to_le_bytes()); }
                }
            }
            Record::LowTtlHosts { at_ms, switch, port, ttl, src, dst } => {
                b.push(TAG_LOW_TTL_HOSTS);
                b.extend_from_slice(&at_ms.to_le_bytes());
                b.push(*switch);
                b.extend_from_slice(&port.to_le_bytes());
                b.extend_from_slice(&[*ttl, src.customer, src.host, dst.customer, dst.host]);
            }
            Record::LowTtl { at_ms, switch, port, ttl, src_customer, dst_customer } => {
                b.push(TAG_LOW_TTL);
                b.extend_from_slice(&at_ms.to_le_bytes());
                b.push(*switch);
                b.extend_from_slice(&port.to_le_bytes());
                b.extend_from_slice(&[*ttl, *src_customer, *dst_customer]);
            }
            Record::Link { silent, switch, neighbour, port, at_ms } => {
                let short = *at_ms <= u16::MAX as u32;
                let tag = match (*silent, short) {
                    (true, true) => TAG_SILENT_SHORT,
                    (false, true) => TAG_HEARD_SHORT,
                    (true, false) => TAG_SILENT,
                    (false, false) => TAG_HEARD,
                };
                b.extend_from_slice(&[tag, *switch, *neighbour]);
                b.extend_from_slice(&port.to_le_bytes());
                if short {
                    b.extend_from_slice(&(*at_ms as u16).to_le_bytes());
                } else {
                    // Keep long diagnostic runs exact rather than wrapping time.
                    b.extend_from_slice(&at_ms.to_le_bytes());
                }
            }
            Record::Customers(rows) => {
                b.extend_from_slice(&[TAG_CUSTOMERS, rows.len() as u8]);
                for (addr, len) in rows {
                    b.extend_from_slice(&addr.to_le_bytes());
                    b.push(*len);
                }
            }
            Record::Traffic { switch, sec, cells } | Record::PortTraffic { switch, sec, cells } | Record::CustomerDelta { switch, sec, cells } => {
                let tag = match self { Record::Traffic { .. } => TAG_TRAFFIC_SHORT, Record::CustomerDelta { .. } => TAG_CUSTOMER_DELTA, _ => TAG_PORT_TRAFFIC };
                b.extend_from_slice(&[tag, *switch]);
                b.extend_from_slice(&sec.to_le_bytes());
                b.push(cells.len() as u8);
                for c in cells {
                    b.extend_from_slice(&[c.cust, c.class]);
                    b.extend_from_slice(&c.pkts.to_le_bytes());
                    b.extend_from_slice(&u24(c.bytes));
                }
            }
            Record::Hosts { switch, hosts } => {
                b.extend_from_slice(&[TAG_HOSTS, *switch, hosts.len() as u8]);
                for (port, addr) in hosts {
                    b.push(*port);
                    b.extend_from_slice(&addr.to_le_bytes());
                }
            }
            Record::Latency { switch, end_s, ports } => {
                b.extend_from_slice(&[TAG_LATENCY_SHORT, *switch]);
                b.extend_from_slice(&end_s.to_le_bytes());
                b.push(ports.len() as u8);
                for p in ports {
                    b.extend_from_slice(&[p.port.min(u8::MAX as u16) as u8, p.neighbour, p.count.min(u8::MAX as u16) as u8]);
                    for v in [p.p1, p.p50, p.p99] {
                        b.extend_from_slice(&((v / LATENCY_UNIT_US).min(u16::MAX as u32) as u16).to_le_bytes());
                    }
                }
            }
            Record::Pairs { switch, sec, pairs } => {
                b.extend_from_slice(&[TAG_PAIRS, *switch]);
                b.extend_from_slice(&sec.to_le_bytes());
                b.push(pairs.len() as u8);
                for (src, dst) in pairs {
                    b.extend_from_slice(&src.to_le_bytes());
                    b.extend_from_slice(&dst.to_le_bytes());
                }
            }
            Record::Capacity { switch, ports } => {
                b.extend_from_slice(&[TAG_CAPACITY, *switch, ports.len() as u8]);
                for (port, kbps) in ports {
                    b.extend_from_slice(&port.to_le_bytes());
                    b.extend_from_slice(&kbps.to_le_bytes());
                }
            }
            Record::Drops { switch, sec, ports } => {
                b.extend_from_slice(&[TAG_DROPS, *switch]);
                b.extend_from_slice(&sec.to_le_bytes());
                b.push(ports.len() as u8);
                for d in ports {
                    b.extend_from_slice(&d.port.to_le_bytes());
                    b.extend_from_slice(&d.customer.to_le_bytes());
                    b.extend_from_slice(&d.report.to_le_bytes());
                }
            }
            Record::Links { switch, sec, ports } => {
                b.extend_from_slice(&[TAG_LINKS_SHORT, *switch]);
                b.extend_from_slice(&sec.to_le_bytes());
                b.push(ports.len() as u8);
                for (port, bytes) in ports {
                    b.push(port_u8(*port));
                    b.extend_from_slice(&u24(*bytes));
                }
            }
            Record::Routes { switch, sec, routes } => {
                b.extend_from_slice(&[TAG_ROUTES, *switch]);
                b.extend_from_slice(&sec.to_le_bytes());
                b.push(routes.len() as u8);
                for r in routes {
                    b.extend_from_slice(&[r.cust, r.dir, r.ports]);
                }
            }
            Record::MinTtl { switch, end_s, ports } => {
                b.extend_from_slice(&[TAG_MIN_TTL_SHORT, *switch]);
                b.extend_from_slice(&end_s.to_le_bytes());
                b.push(ports.len() as u8);
                for (port, ttl) in ports {
                    b.extend_from_slice(&[port_u8(*port), *ttl]);
                }
            }
            Record::HostTtls { switch, end_s, steps, counts } => {
                b.extend_from_slice(&[TAG_HOST_TTLS, *switch]);
                b.extend_from_slice(&end_s.to_le_bytes());
                b.extend_from_slice(&[*steps, counts.len() as u8]);
                b.extend_from_slice(counts);
            }
        }
        b
    }

    /// Every whole record in `log`, in order. Stops at an unknown tag or a
    /// record cut short.
    pub fn decode(log: &[u8]) -> Vec<Record> {
        Self::decode_with_bytes_read(log).0
    }

    /// Run3 transport uses self-contained Record::encode records, never log
    /// dictionaries or latency deltas. Do not build unused dictionaries here:
    /// timer batches can contain hundreds of distinct addresses.
    pub fn decode_network(bytes: &[u8]) -> Vec<Record> {
        let mut out=Vec::new();let mut r=Reader{b:bytes,at:0};
        let context=written::Written::default();
        while r.at<bytes.len() {
            if matches!(bytes[r.at],52..=57 | TAG_LATENCY_DELTA) {break;}
            let Some(record)=r.record(&context) else {break};
            out.push(record);
        }
        out
    }

    /// Alias retained for consumers of the customer-ID and low-TTL formats.
    pub fn decode_with_consumed(log: &[u8]) -> (Vec<Record>, usize) {
        Self::decode_with_bytes_read(log)
    }

    /// `decode`, and how many bytes of `log` its records took. An old
    /// record re-encodes shorter, so summing `encode()` undercounts.
    pub fn decode_with_bytes_read(log: &[u8]) -> (Vec<Record>, usize) {
        let mut out = Vec::new();
        let mut r = Reader { b: log, at: 0 };
        let mut written = written::Written::default();
        let mut bytes_read = 0;
        while let Some(rec) = r.record(&written) {
            written.wrote(&rec);
            out.push(rec);
            bytes_read = r.at;
        }
        (out, bytes_read)
    }
}

/// `v` in 3 bytes, little-endian, saturating.
fn u24(v: u32) -> [u8; 3] {
    let [a, b, c, _] = v.min(U24_MAX).to_le_bytes();
    [a, b, c]
}

/// A port in 1 byte, saturating: ports are 0-3 or 100 and up.
fn port_u8(port: u16) -> u8 {
    port.min(u8::MAX as u16) as u8
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let s = self.b.get(self.at..self.at + N)?;
        self.at += N;
        s.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn u24(&mut self) -> Option<u32> {
        self.take::<3>().map(|[a, b, c]| u32::from_le_bytes([a, b, c, 0]))
    }

    /// The record at `at`; a delta is read against `written`, what came before it.
    fn record(&mut self, written: &written::Written) -> Option<Record> {
        let tag = self.u8()?;
        Some(match tag {
            run3::TAG => Record::Run3(run3::Report::read(self)?),
            52 | 53 | log_ips::LEGACY_DEFINITIONS_TAG | log_ips::DEFINITIONS_TAG | log_ips::RUN3_TAG | log_ips::FINE_TAG => written.read_ips(tag, self)?,
            fine_series::TAG => Record::Fine(fine_series::Report::read(self)?),
            30..=32 => addressed::decode(tag, self)?,
            33..=36 => Record::Bursts(bursts::Report::read(tag, self)?),
            TAG_LATENCY_DELTA => {
                let plain = written.read_delta(self)?;
                Reader { b: &plain, at: 0 }.record(written)?
            }
            TAG_SILENT | TAG_HEARD => Record::Link {
                silent: tag == TAG_SILENT,
                switch: self.u8()?,
                neighbour: self.u8()?,
                port: self.u16()?,
                at_ms: self.u32()?,
            },
            TAG_SILENT_SHORT | TAG_HEARD_SHORT => Record::Link {
                silent: tag == TAG_SILENT_SHORT,
                switch: self.u8()?,
                neighbour: self.u8()?,
                port: self.u16()?,
                at_ms: self.u16()? as u32,
            },
            TAG_SIZE_QUARTILES_LOG => {
                let switch = self.u8()?;
                let window = self.u8()?;
                if window > 7 { return None; }
                let n = self.u8()?;
                let rows = (0..n).map(|_| { Some(SizeQuartile { customer: self.u8()?, samples: self.u8()?,
                    codes: [self.u8()?, self.u8()?, self.u8()?] })
                    }).collect::<Option<_>>()?;
                Record::SizeQuartiles { switch, window, rows }
            }
            TAG_SIZE_QUINTILES | TAG_SIZE_QUINTILES_WINDOW => {
                let switch = self.u8()?;
                let (start_s, end_s) = if tag == TAG_SIZE_QUINTILES_WINDOW {
                    match self.u8()? {
                        window @ 0..=6 => (window as u16 * 5, (window as u16 + 1) * 5),
                        7 => (35, 39),
                        _ => return None,
                    }
                } else { (self.u16()?, self.u16()?) };
                let n = self.u8()?;
                let rows = (0..n).map(|_| { Some(SizeQuintile { customer: self.u8()?, samples: self.u8()?,
                    bytes: [self.u16()?, self.u16()?, self.u16()?, self.u16()?, self.u16()?] })
                    }).collect::<Option<_>>()?;
                Record::SizeQuintiles { switch, start_s, end_s, rows }
            }
            TAG_LOW_TTL_HOSTS => Record::LowTtlHosts { at_ms: self.u16()?, switch: self.u8()?, port: self.u16()?,
                ttl: self.u8()?, src: CustomerHost { customer: self.u8()?, host: self.u8()? },
                dst: CustomerHost { customer: self.u8()?, host: self.u8()? } },
            TAG_LOW_TTL => Record::LowTtl { at_ms: self.u16()?, switch: self.u8()?, port: self.u16()?,
                ttl: self.u8()?, src_customer: self.u8()?, dst_customer: self.u8()? },
            TAG_CUSTOMERS => {
                let n = self.u8()?;
                let rows = (0..n).map(|_| Some((self.u32()?, self.u8()?))).collect::<Option<_>>()?;
                Record::Customers(rows)
            }
            TAG_TRAFFIC => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let cells = (0..n)
                    .map(|_| { Some(Cell { cust: self.u8()?, class: self.u8()?, pkts: self.u16()?, bytes: self.u32()? })
                    })
                    .collect::<Option<_>>()?;
                Record::Traffic { switch, sec, cells }
            }
            TAG_TRAFFIC_SHORT | TAG_PORT_TRAFFIC | TAG_CUSTOMER_DELTA => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let cells = (0..n)
                    .map(|_| { Some(Cell { cust: self.u8()?, class: self.u8()?, pkts: self.u16()?, bytes: self.u24()? })
                    })
                    .collect::<Option<_>>()?;
                match tag { TAG_PORT_TRAFFIC => Record::PortTraffic { switch, sec, cells }, TAG_CUSTOMER_DELTA => Record::CustomerDelta { switch, sec, cells }, _ => Record::Traffic { switch, sec, cells } }
            }
            TAG_HOSTS => {
                let (switch, n) = (self.u8()?, self.u8()?);
                let hosts = (0..n).map(|_| Some((self.u8()?, self.u32()?))).collect::<Option<_>>()?;
                Record::Hosts { switch, hosts }
            }
            TAG_LATENCY => {
                let (switch, end_s, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n)
                    .map(|_| {
                        Some(PortLatency {
                            port: self.u16()?,
                            neighbour: self.u8()?,
                            count: self.u16()?,
                            p1: self.u32()?,
                            p50: self.u32()?,
                            p99: self.u32()?,
                        })
                    })
                    .collect::<Option<_>>()?;
                Record::Latency { switch, end_s, ports }
            }
            TAG_LATENCY_SHORT => {
                let (switch, end_s, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n)
                    .map(|_| {
                        let (port, neighbour, count) = (self.u8()? as u16, self.u8()?, self.u8()? as u16);
                        let mut us = || self.u16().map(|v| v as u32 * LATENCY_UNIT_US);
                        Some(PortLatency { port, neighbour, count, p1: us()?, p50: us()?, p99: us()? })
                    })
                    .collect::<Option<_>>()?;
                Record::Latency { switch, end_s, ports }
            }
            TAG_PAIRS => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let pairs = (0..n).map(|_| Some((self.u32()?, self.u32()?))).collect::<Option<_>>()?;
                Record::Pairs { switch, sec, pairs }
            }
            TAG_CAPACITY => {
                let (switch, n) = (self.u8()?, self.u8()?);
                let ports = (0..n).map(|_| Some((self.u16()?, self.u32()?))).collect::<Option<_>>()?;
                Record::Capacity { switch, ports }
            }
            TAG_DROPS => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n)
                    .map(|_| { Some(Dropped { port: self.u16()?, customer: self.u32()?, report: self.u32()? })
                    })
                    .collect::<Option<_>>()?;
                Record::Drops { switch, sec, ports }
            }
            TAG_LINKS => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n).map(|_| Some((self.u16()?, self.u32()?))).collect::<Option<_>>()?;
                Record::Links { switch, sec, ports }
            }
            TAG_LINKS_SHORT => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n).map(|_| Some((self.u8()? as u16, self.u24()?))).collect::<Option<_>>()?;
                Record::Links { switch, sec, ports }
            }
            TAG_ROUTES => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let routes = (0..n).map(|_| { Some(Route { cust: self.u8()?, dir: self.u8()?, ports: self.u8()? })
                    }).collect::<Option<_>>()?;
                Record::Routes { switch, sec, routes }
            }
            TAG_MIN_TTL => {
                let (switch, end_s, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n).map(|_| Some((self.u16()?, self.u8()?))).collect::<Option<_>>()?;
                Record::MinTtl { switch, end_s, ports }
            }
            TAG_MIN_TTL_SHORT => {
                let (switch, end_s, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n).map(|_| Some((self.u8()? as u16, self.u8()?))).collect::<Option<_>>()?;
                Record::MinTtl { switch, end_s, ports }
            }
            TAG_HOST_TTLS => {
                let (switch, end_s, steps, n) = (self.u8()?, self.u16()?, self.u8()?, self.u8()?);
                let counts = (0..n).map(|_| self.u8()).collect::<Option<_>>()?;
                Record::HostTtls { switch, end_s, steps, counts }
            }
            _ => return None,
        })
    }
}

/// Stage 6: punt keepalives (reason 1) and reports (reason 2), and with
/// `ttl` count each customer packet by TTL and port.
fn punt_stage() -> String {
    if low_ttl::ENABLED { return low_ttl::epoch_stage(); }
    if !cfg!(feature = "ttl") {
        return format!(
            "
                stage alu=14 mem=1
                    load    r0, kind
                    const   r1, {keepalive}
                    eq      r2, r0, r1
                    bif     r2 -> 9
                    load    r3, ip_proto
                    const   r4, {report}
                    eq      r2, r3, r4
                    bif     r2 -> 11
                    bif     r1 -> 12
                    punt    1
                    bif     r1 -> 12
                    punt    2
                    noop",
            keepalive = KIND_KEEPALIVE,
            report = PROTO_REPORT,
        );
    }
    // With `ttl`, a customer packet is also counted in `C_TTL` at
    // `min(ttl, 64) * 5 + class`, class being its switch port 0-3 or 4 for
    // a host port; a switch port past 3 is not counted. The stage touches
    // no other memory, so the counter fits here.
    format!(
        "
                stage alu=19 mem=1
                    load    r0, kind
                    const   r1, {keepalive}
                    eq      r2, r0, r1
                    bif     r2 -> 31
                    load    r3, ip_proto
                    const   r4, {report}
                    eq      r2, r3, r4
                    bif     r2 -> 33
                    const   r11, 1
                    load    r5, ingress_port
                    const   r6, {app_port}
                    lt      r7, r5, r6
                    bif     r7 -> 15
                    const   r5, {host_class}
                    bif     r11 -> 19
                    const   r8, {host_class}
                    lt      r9, r5, r8
                    xor     r10, r9, r11
                    bif     r10 -> 34
                    load    r12, ip_ttl
                    const   r13, {ttl_cap}
                    lt      r14, r13, r12
                    xor     r15, r14, r11
                    bif     r15 -> 25
                    const   r12, {ttl_cap}
                    add     r16, r12, r12
                    add     r16, r16, r16
                    add     r16, r16, r12
                    add     r16, r16, r5
                    counter c{c_ttl}[r16], r11
                    bif     r11 -> 34
                    punt    1
                    bif     r1 -> 34
                    punt    2
                    noop",
        keepalive = KIND_KEEPALIVE,
        report = PROTO_REPORT,
        app_port = APP_PORT,
        ttl_cap = TTL_CAP,
        host_class = TTL_CLASSES - 1,
        c_ttl = C_TTL,
    )
}

/// The `q`-th percentile of `sorted`, nearest rank.
fn percentile(sorted: &[u32], q: u64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (q * sorted.len() as u64).div_ceil(100).max(1) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

/// The ranges counted on their own, in the order `cust - 1` indexes: the
/// contract's first MAX_CUSTOMERS, or with `traffic`, TRAFFIC_PINNED ahead
/// of them (a contract range equal to a pinned one is not listed twice).
fn counted_ranges(customers: &[Customer]) -> Vec<(u32, u8)> {
    let pinned: &[(u32, u8)] = if cfg!(feature = "traffic") { &TRAFFIC_PINNED } else { &[] };
    let contract = customers.iter().map(|c| (c.prefix_addr, c.prefix_len)).filter(|r| !pinned.contains(r));
    pinned.iter().copied().chain(contract).take(MAX_CUSTOMERS).collect()
}

/// Whether a slot's second moved from the one last sent: it started or
/// stopped, or its packets or bytes changed by more than HOLD_PCT percent
/// and by more than a packet.
fn moved((was_pkts, was_bytes): (u64, u64), (pkts, bytes): (u64, u64)) -> bool {
    let packet = was_bytes / was_pkts.max(1);
    (was_pkts == 0) != (pkts == 0) || was_pkts.abs_diff(pkts) > (was_pkts * HOLD_PCT / 100).max(1) || was_bytes.abs_diff(bytes) > (was_bytes * HOLD_PCT / 100).max(packet)
}

pub struct OurLogger {
    run3: Option<run3::State>,
    export: run3_export::State,
    dictionary_exhaustion_logged: bool,
    me: u32,
    local_ports: Vec<u16>,
    /// Each port's link speed from the host, in kbit/s, parallel to
    /// `local_ports`; empty if the host gave none.
    capacity_kbps: Vec<u32>,
    period_ns: u64,
    customers: Vec<(u32, u8)>,
    address_dictionary: Vec<(u32, u8)>,
    address_sent: BTreeMap<(u32,u8,u8), ((u64,u64),bool)>,
    /// One counter block per customer, plus unknown.
    blocks: u32,
    /// port -> (the switch on the other end, when we last heard it).
    heard: HashMap<u16, (u32, u64)>,
    silent: HashSet<u16>,
    ticks: u64,
    /// Our reports' sequence numbers, and every (origin, seq) seen, so a
    /// flooded report is passed on once.
    seq: u32,
    /// Encoded records waiting for the next staggered send; FIFO, unsplit.
    pending_reports: std::collections::VecDeque<Vec<u8>>,
    next_report_ns: u64,
    draining_reports: bool,
    seen: HashSet<(u32, u32)>,
    /// The counters at the last second boundary, and that second.
    last_pkts: Vec<u64>,
    last_bytes: Vec<u64>,
    last_sec: u64,
    /// In truth builds, each slot's (pkts, bytes) as last sent, and whether it
    /// moved last second.
    sent: Vec<(u64, u64)>,
    moved_last: Vec<bool>,
    /// port -> keepalive delays (us) this window, and when it closes.
    delays: HashMap<u16, Vec<u32>>,
    /// New connections at the last second boundary, per block, and the
    /// pairs punted since.
    last_new: Vec<u64>,
    new_pairs: Vec<(u32, u32)>,
    window_end_ns: u64,
    /// Bytes in per switch port at the last second boundary.
    last_link: Vec<u64>,
    /// port -> (customer, report) packets refused since the last second boundary.
    drops: BTreeMap<u16, (u64, u64)>,
    /// Packets per route slot at the last second boundary, and the port
    /// set last reported for each (cust, dir).
    last_route: Vec<u64>,
    routes: BTreeMap<(u8, u8), u8>,
    /// Packets per TTL slot at the last MINTTL window's end.
    last_ttl: Vec<u64>,
    /// HOST_TTLS's last reading of the ladder counter.
    ladder: ladder::Ladder,
    ttl_epoch: u64,
    size_window: u64,
    burst_state: bursts::State,
    burst_collector: bursts::Collector,
    low_ttl_events: Vec<Record>,
    /// Bytes this switch has written to the log (the logging switch only).
    logged: usize,
    /// The last LATENCY written for each switch, which the next is
    /// written as a delta against.
    written: written::Written,
    /// LATENCY held back to go in last.
    held_latency: Vec<Record>,
    /// With `linkfail`: the SILENT and HEARD records this switch made on a
    /// watched link, to send again; and, at the logging switch, every one
    /// written, so a repeat is not written twice.
    link_history: Vec<Record>,
    links_written: HashSet<Vec<u8>>,
}

impl OurLogger {
    pub(crate) fn new(switch_id: u32, local_ports: Vec<u16>, customers: &[Customer]) -> (Self, ProgramSetup) {
        // IDs and the emitted map must cover the same complete contract.
        if DELTA_CUSTOMERS {
            assert!(customers.len() <= 255, "truth logger supports at most 255 customer ranges (byte IDs; 0 is unknown)");
        }
        let customers = counted_ranges(customers);
        let blocks = if DELTA_CUSTOMERS { customers.len() as u32 + 1 } else { MAX_CUSTOMERS as u32 + 1 };
        let mut me = Self {
            run3: cfg!(feature = "run3").then(run3::State::default),
            export: run3_export::State::new(None),
            dictionary_exhaustion_logged: false,
            me: switch_id,
            local_ports,
            capacity_kbps: Vec::new(),
            period_ns: TICK_NS,
            address_dictionary: if cfg!(feature = "login") { Vec::new() } else { customers.clone() },
            address_sent: BTreeMap::new(),
            customers,
            blocks,
            heard: HashMap::new(),
            silent: HashSet::new(),
            ticks: 0,
            seq: 0,
            pending_reports: std::collections::VecDeque::new(),
            next_report_ns: (switch_id as u64 % (REPORT_PERIOD_NS / TICK_NS)) * TICK_NS,
            draining_reports: false,
            seen: HashSet::new(),
            last_pkts: Vec::new(),
            last_bytes: Vec::new(),
            last_sec: 0,
            sent: Vec::new(),
            moved_last: Vec::new(),
            delays: HashMap::new(),
            last_new: Vec::new(),
            new_pairs: Vec::new(),
            window_end_ns: WINDOW_NS,
            last_link: vec![0; LINK_SLOTS as usize],
            drops: BTreeMap::new(),
            last_route: vec![0; (blocks * ROUTE_BLOCK) as usize],
            routes: BTreeMap::new(),
            last_ttl: vec![0; TTL_SLOTS as usize],
            ladder: ladder::Ladder::default(),
            ttl_epoch: 1,
            size_window: 0,
            burst_state: bursts::State::default(),
            burst_collector: bursts::Collector::default(),
            low_ttl_events: Vec::new(),
            logged: 0,
            written: written::Written::default(),
            held_latency: Vec::new(),
            link_history: Vec::new(),
            links_written: HashSet::new(),
        };
        if cfg!(feature = "run3") {
            let setup = run3::setup(&me.local_ports);
            return (me, setup);
        }
        me.last_pkts = vec![0; me.slots() as usize];
        me.last_bytes = vec![0; me.slots() as usize];
        me.sent = vec![(0, 0); me.slots() as usize];
        me.moved_last = vec![false; me.slots() as usize];
        me.last_new = vec![0; me.blocks as usize];
        let mut setup = ProgramSetup::new();
        setup.declare_table(T_CUST, MatchKind::Lpm, MAX_CUSTOMERS as u32);
        for (k, (addr, len)) in me.customers.iter().take(MAX_CUSTOMERS).enumerate() {
            setup.add_entry(
                T_CUST,
                TableEntry {
                    id: wire::EntryIdW(k as u64 + 1),
                    key: *addr as u64,
                    prefix_len: *len,
                    priority: 0,
                    action: TableAction::SetMeta { key: wire::MetaKeyW(M_CUSTOMER), value: k as u64 + 1 },
                },
            );
        }
        setup.declare_counter_array(C_PKTS, me.slots() + if bursts::ENABLED { blocks } else { 0 });
        setup.declare_counter_array(C_BYTES, me.byte_slots() + if bursts::ENABLED { blocks } else { 0 } + if DELTA_CUSTOMERS { addressed::unknown_slots(blocks) } else { 0 });
        if cfg!(feature = "links") && !DELTA_CUSTOMERS {
            setup.declare_counter_array(C_LINK, if bursts::ENABLED { bursts::LINK_COUNTERS } else { LINK_SLOTS });
        }
        if cfg!(feature = "routes") {
            setup.declare_counter_array(C_ROUTE, me.blocks * ROUTE_BLOCK + if DELTA_CUSTOMERS && cfg!(feature="links") { if bursts::ENABLED { bursts::LINK_COUNTERS } else { LINK_SLOTS } } else { 0 });
        }
        if low_ttl::ENABLED { low_ttl::setup(&mut setup); }
        if ladder::ENABLED { ladder::setup(&mut setup); }
        if cfg!(feature = "ttl") && !low_ttl::ENABLED {
            setup.declare_counter_array(C_TTL, TTL_SLOTS);
        }
        setup.declare_register_array(R_SEEN, if size_quintiles::ENABLED { size_quintiles::SEEN_SLOTS + me.blocks * size_quintiles::samples(me.blocks) * 2 + 1 } else { SEEN_MASK + 1 });
        // Native builds assemble below; WASM loads the identical precompiled
        // program so parsing does not consume the controller's setup fuel.
        #[cfg(target_arch = "wasm32")]
        {
            if DELTA_CUSTOMERS { setup.declare_register_array(3, addressed::unknown_slots(me.blocks)); }
            let offsets: [u32; 257] = include!(concat!(env!("OUT_DIR"), "/program_offsets.rs"));
            let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/programs.bin"));
            let n = me.customers.len();
            let program = switch_program_sdk::__export::postcard::from_bytes(&bytes[offsets[n] as usize..offsets[n+1] as usize]).unwrap();
            setup.set_program(program);
            return (me, setup);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
        // IP source identifies data; ACK destination identifies its original
        // sender. Both ingress and egress use this same customer table result.
        let (ikey, okey) = (M_BASE, M_BASE);
        let mut program = format!(
            "
                stage alu=14 mem=1
                    load    r0, ingress_port
                    const   r1, {last_switch_port}
                    lt      r2, r1, r0
                    storem  m{edge}, r2
                    load    r10, harness_egress
                    const   r11, {app_port}
                    lt      r12, r11, r10
                    const   r3, 1
                    add     r13, r0, r3
                    eq      r14, r10, r13
                    xor     r14, r14, r3
                    and     r12, r12, r14
                    {store_out}
                    load    r6, kind
                    const   r7, {ack}
                    eq      r8, r6, r7
                    storem  m{is_ack}, r8
                    xor     r9, r8, r3
                    load    r5, ip_src
                    bif     r9 -> 21
                    load    r5, ip_dst
                    table   t{t_cust}, r5 -> m{hit}
                    loadm   r20, m{customer}
                    add     r20, r20, r20
                    add     r20, r20, r20
                    storem  m{base}, r20
                    noop
                stage alu=24 mem=2
                    loadm   r0, m{edge}
                    loadm   r15, m{out}
                    or      r2, r0, r15
                    const   r1, 1
                    xor     r2, r2, r1
                    bif     r2 -> 41
                    const   r3, 0
                    loadm   r8, m{is_ack}
                    bif     r8 -> 18
                    load    r4, ip_proto
                    const   r5, 6
                    eq      r6, r4, r5
                    const   r5, 17
                    eq      r7, r4, r5
                    add     r3, r3, r6
                    add     r3, r3, r7
                    add     r3, r3, r7
                    bif     r1 -> 20
                    const   r9, {class_ack}
                    add     r3, r3, r9
                    xor     r16, r15, r1
                    bif     r16 -> 28
                    const   r17, {egress}
                    add     r18, r3, r17
                    loadm   r19, m{okey}
                    add     r18, r18, r19
                    storem  m{oidx}, r18
                    counter c{c_pkts}[r18], r1
                    xor     r2, r0, r1
                    bif     r2 -> 41
                    loadm   r20, m{ikey}
                    add     r3, r3, r20
                    load    r10, seq
                    const   r11, 0
                    eq      r12, r10, r11
                    xor     r13, r12, r1
                    bif     r13 -> 39
                    const   r14, {unnumbered}
                    add     r3, r3, r14
                    storem  m{idx}, r3
                    counter c{c_pkts}[r3], r1
                    noop
                stage alu=9 mem=2
                    loadm   r0, m{edge}
                    const   r1, 1
                    xor     r2, r0, r1
                    bif     r2 -> 17
                    loadm   r3, m{is_ack}
                    bif     r3 -> 17
                    load    r4, ip_src
                    load    r5, ip_dst
                    const   r6, {mix}
                    xor     r5, r5, r6
                    add     r7, r4, r5
                    const   r6, {mask}
                    and     r8, r7, r6
                    rread   a{seen}[r8] -> r9
                    bif     r9 -> 17
                    rwrite  a{seen}[r8], r1
                    storem  m{new}, r1
                    noop
                stage alu=6 mem=3
                    loadm   r0, m{edge}
                    loadm   r15, m{out}
                    load    r4, size
                    const   r1, 1
                    xor     r2, r15, r1
                    bif     r2 -> 8
                    loadm   r18, m{oidx}
                    counter c{c_bytes}[r18], r4
                    xor     r2, r0, r1
                    bif     r2 -> 12
                    loadm   r3, m{idx}
                    counter c{c_bytes}[r3], r4
                    loadm   r5, m{new}
                    xor     r6, r5, r1
                    bif     r6 -> 19
                    loadm   r7, m{customer}
                    const   r8, {new_offset}
                    add     r7, r7, r8
                    counter c{c_bytes}[r7], r1
                    noop
{punt_stage}
            ",
            punt_stage = if size_quintiles::ENABLED { String::new() } else { punt_stage() },
            last_switch_port = APP_PORT - 1,
            edge = M_EDGE,
            hit = M_HIT,
            is_ack = M_ACK,
            ack = KIND_ACK,
            class_ack = CLASS_ACK,
            unnumbered = me.unnumbered(),
            egress = 2 * me.unnumbered(),
            new_offset = me.slots(),
            customer = M_CUSTOMER,
            base = M_BASE,
            out = M_OUT,
            oidx = M_OIDX,
            store_out = if cfg!(feature = "routes") { format!("storem  m{M_OUT}, r12") } else { "noop".into() },
            idx = M_IDX,
            t_cust = T_CUST,
            c_pkts = C_PKTS,
            c_bytes = C_BYTES,
            app_port = APP_PORT,
            seen = R_SEEN,
            mask = SEEN_MASK,
            mix = PAIR_MIX,
            new = M_NEW,
        );
        if size_quintiles::ENABLED {
            // Compute sample eligibility before the register stage; retain
            // existing new-pair handling while excluding non-data sizes.
            let end = program.find("stage alu=24 mem=2").unwrap();
            let first = program[..end].replace("stage alu=14 mem=1", "")
                .replace("                    noop", &format!("
                    load r0, size
                    const r1, 65535
                    lt r2, r1, r0
                    bif r2 -> @size_overflow
                    bif r1 -> @size_ready
                    size_overflow:
                    const r0, 65535
                    size_ready:
                    storem m{}, r0
                    load r3, kind
                    storem m{}, r3
                    noop", size_quintiles::SIZE_META, size_quintiles::SKIP_META));
            let first = low_ttl::stage(&first).replace("stage alu=40 mem=8", "stage alu=20 mem=1");
            program.replace_range(..end, &first);
            let a = program.find("stage alu=9 mem=2").unwrap();
            let b = a + program[a..].find("stage alu=6 mem=3").unwrap();
            program.replace_range(a..b, &size_quintiles::sampling_stage(me.blocks, switch_id));
            let a = program.find("stage alu=6 mem=3").unwrap();
            program.replace_range(a.., &program[a..].replace("stage alu=6 mem=3", "stage alu=8 mem=4").replace("                    noop", &format!("
                    loadm r0, m{}
                    const r1, {}
                    add r0, r0, r1
                    loadm r2, m{}
                    counter c{}[r0], r2
                    noop", size_quintiles::INDEX_META, me.slots() + me.blocks, size_quintiles::DELTA_META, C_BYTES)));
            program = low_ttl::epoch_stage() + &program;
        }
        if bursts::ENABLED {
            // Preserve the existing ACK-destination attribution; a second lookup
            // supplies actual source attribution solely for burst counters.
            let end = program.find("stage alu=24 mem=2").unwrap();
            let start = program[..end].rfind("stage ").unwrap();
            let first = program[start..end].replace("noop", &format!("
                loadm r21, m{M_CUSTOMER}
                const r22, 0
                storem m{M_CUSTOMER}, r22
                load r22, ip_src
                table t{T_CUST}, r22 -> m{M_HIT}
                loadm r22, m{M_CUSTOMER}
                storem m26, r22
                storem m{M_CUSTOMER}, r21
                noop"))
                .replace("mem=1", "mem=2").replace("alu=20", "alu=25").replace("alu=14", "alu=18");
            program.replace_range(start..end, &first);
            // Append after existing instructions to preserve numeric branch targets.
            program = program.replace("stage alu=24 mem=2", "stage alu=24 mem=3");
            let a = program.find("stage alu=24 mem=3").unwrap();
            let b = a + program[a+1..].find("stage ").unwrap() + 1;
            let stage = program[a..b].replace("noop", &format!("loadm r20, m{M_EDGE}\n bif r20 -> @source\n const r20, 1\n bif r20 -> @end\n source:\n load r20, harness_egress\n load r21, ingress_port\n const r1, 1\n add r21, r21, r1\n eq r20, r20, r21\n bif r20 -> @end\n loadm r20, m26\n const r21, {}\n add r20, r20, r21\n counter c{C_PKTS}[r20], r1\n end:\n noop", me.slots()));
            let body = stage.lines().skip(1).collect::<Vec<_>>().join("\n");
            program.replace_range(a..b, &low_ttl::stage(&body));
            let a = program.find(if size_quintiles::ENABLED { "stage alu=8 mem=4" } else { "stage alu=6 mem=3" }).unwrap();
            let b = program[a+1..].find("stage ").map(|i| a+1+i).unwrap_or(program.len());
            let stage = program[a..b].replace("noop", &format!("loadm r20, m{M_EDGE}\n bif r20 -> @source\n const r20, 1\n bif r20 -> @end\n source:\n load r20, harness_egress\n load r21, ingress_port\n const r22, 1\n add r21, r21, r22\n eq r20, r20, r21\n bif r20 -> @end\n loadm r20, m26\n const r21, {}\n add r20, r20, r21\n load r21, size\n counter c{C_BYTES}[r20], r21\n end:\n noop", me.byte_slots()));
            let body = stage.lines().skip(1).collect::<Vec<_>>().join("\n");
            program.replace_range(a..b, &low_ttl::stage(&body));
        }
        if cfg!(feature = "links") {
            program += &format!(
                "
                stage alu=8 mem=1
                    load    r0, ingress_port
                    const   r1, {app_port}
                    lt      r2, r0, r1
                    load    r3, ip_proto
                    const   r4, {report}
                    eq      r5, r3, r4
                    const   r6, 1
                    xor     r7, r2, r6
                    or      r8, r7, r5
                    bif     r8 -> 12
                    load    r9, size
                    counter c{c_link}[r0], r9
                    noop
                ",
                app_port = APP_PORT,
                report = PROTO_REPORT,
                c_link = C_LINK,
            );
        }
        if bursts::ENABLED {
            let a = program.rfind("stage ").unwrap();
            let stage = program[a..].replace("noop", &format!("
                load r0, harness_egress
                const r1, 0
                eq r2, r0, r1
                bif r2 -> @end
                const r2, {LINK_SLOTS}
                lt r2, r2, r0
                bif r2 -> @end
                const r1, 1
                sub r0, r0, r1
                add r0, r0, r0
                const r2, {LINK_SLOTS}
                add r0, r0, r2
                counter c{C_LINK}[r0], r1
                add r0, r0, r1
                load r2, size
                counter c{C_LINK}[r0], r2
                end:
                noop"));
            let body = stage.lines().skip(1).collect::<Vec<_>>().join("\n");
            program.replace_range(a.., &low_ttl::stage(&body));
        }
        // The harness's port reads as port + 1, 0 for none (a keepalive, a
        // report), and the host port it came in on for an announcement;
        // both are skipped. A packet sent back out the switch port it came
        // in on is counted: that is a routing loop. A switch port p is idx p + 1, a host port 100 + h is
        // 5 + h, at most 7. The slot is base * 4 = (cust + 1) * 16, plus 8
        // for an ack, plus idx.
        if cfg!(feature = "routes") {
            program += &format!(
                "
                stage alu=22 mem=1
                    load    r0, harness_egress
                    const   r1, 1
                    load    r2, ingress_port
                    add     r3, r2, r1
                    eq      r4, r0, r3
                    loadm   r16, m{edge}
                    and     r4, r4, r16
                    const   r5, 0
                    eq      r6, r0, r5
                    or      r4, r4, r6
                    bif     r4 -> 32
                    const   r5, {app_port}
                    lt      r6, r5, r0
                    xor     r7, r6, r1
                    bif     r7 -> 17
                    const   r8, {host_shift}
                    sub     r0, r0, r8
                    const   r8, {max_idx}
                    lt      r9, r8, r0
                    xor     r10, r9, r1
                    bif     r10 -> 22
                    const   r0, {max_idx}
                    loadm   r11, m{base}
                    add     r12, r11, r11
                    add     r12, r12, r12
                    loadm   r13, m{is_ack}
                    xor     r14, r13, r1
                    bif     r14 -> 30
                    const   r15, {ack_half}
                    add     r12, r12, r15
                    add     r12, r12, r0
                    counter c{c_route}[r12], r1
                    noop
                ",
                edge = M_EDGE,
                app_port = APP_PORT,
                host_shift = HOST_IDX_SHIFT,
                max_idx = Route::MAX_IDX,
                base = M_BASE,
                is_ack = M_ACK,
                ack_half = ROUTE_BLOCK / 2,
                c_route = C_ROUTE,
            );
        }
        // `delay` never reads the pairs, and S1 and S2 need their events
        // for keepalives.
        let punt_new = if NO_PAIRS || cfg!(feature = "traffic") { "noop".into() } else { format!("punt    {PUNT_NEW_PAIR}") };
        if low_ttl::ENABLED { program += &low_ttl::event_stage(); } else {
        program += &format!(
                "
                stage alu=2 mem=0
                    loadm   r0, m{new}
                    const   r1, 1
                    xor     r2, r0, r1
                    bif     r2 -> 5
                    {punt_new}
                    noop
                ",
                new = M_NEW,
            );
        }
        if DELTA_CUSTOMERS {
            let classifier = if size_quintiles::ENABLED { 1 } else { 0 };
            program = program.split("stage ").skip(1).enumerate().map(|(i, body)| {
                if i == classifier { format!("stage alu=1 mem=1\ntable t{T_CUST}, r0 -> m{M_HIT}\n") }
                else if i == classifier + 1 { format!("stage alu=1 mem=1\ncounter c{C_PKTS}[r0], r1\n") }
                else { format!("stage {body}") }
            }).collect();
        }
        if ladder::ENABLED { program += &ladder::stages(); }
        let mut parsed = text::parse_tiny_program(&program).expect("our_logger program");
        if DELTA_CUSTOMERS {
            addressed::configure(&me, &mut setup, &mut parsed);
        }
        setup.set_program(parsed);
        (me, setup)
        }
    }

    /// Slots in one copy of the counters: CLASSES per block.
    fn unnumbered(&self) -> u32 {
        self.blocks * CLASSES
    }

    /// C_PKTS slots: copies in numbered and in unnumbered, and with
    /// `routes` (which marks `out`), out to a host.
    fn slots(&self) -> u32 {
        (if cfg!(feature = "routes") { 3 } else { 2 }) * self.unnumbered() + if DELTA_CUSTOMERS { addressed::unknown_slots(self.blocks) } else { 0 }
    }

    /// C_BYTES: traffic, one new-connection counter per block, then size samples.
    fn byte_slots(&self) -> u32 {
        self.slots() + self.blocks + if size_quintiles::ENABLED { self.blocks * size_quintiles::samples(self.blocks) } else { 0 }
    }

    /// Keep sampling at the original cadence, but send records together
    /// every two seconds. The logger's own records need no network trip.
    fn queue_reports(&mut self, records: Vec<Record>, now_ns: u64, out: &mut Vec<Action>) {
        if self.me == LOGGER {
            if cfg!(feature="run3") {
                self.pending_reports.extend(records.iter().map(Record::encode));
                while let Some(bytes)=self.pending_reports.front() {
                    let used=switch_program_sdk::__export::postcard::to_allocvec(&*out).unwrap().len();
                    if used+bytes.len()+24>REPORT_ACTION_BYTES {break;}
                    let bytes=self.pending_reports.pop_front().unwrap();
                    for r in Record::decode_network(&bytes) {self.log(&r,out);}
                }
            } else {
            for r in &records { self.log(r, out); } }
            return;
        }
        self.pending_reports.extend(records.iter().map(Record::encode));
        if now_ns >= self.next_report_ns {
            let offset = (self.me as u64 % (REPORT_PERIOD_NS / TICK_NS)) * TICK_NS;
            // Absolute slots: delayed callbacks cannot miss a modulo equality
            // or cause a catch-up storm of empty reports.
            self.next_report_ns = now_ns + REPORT_PERIOD_NS
                - (now_ns + REPORT_PERIOD_NS - offset) % REPORT_PERIOD_NS;
            self.draining_reports = true;
        }
        // Final measurements close at 39 s. Never leave them waiting for
        // a regular 40+ s slot. Use only 0..200 ms of final staggering,
        // then keep draining on every callback, including late records.
        let final_send = LAST_WINDOW_NS + (self.me as u64 % 3) * TICK_NS;
        if now_ns >= final_send { self.draining_reports = true; }
        if self.draining_reports { self.drain_reports(out); }
    }

    fn drain_reports(&mut self, out: &mut Vec<Action>) {
        while !self.pending_reports.is_empty() {
            let mut bundle = Vec::new();
            let mut count = 0;
            for r in &self.pending_reports {
                if !bundle.is_empty() && bundle.len() + r.len() > BUNDLE_BYTES { break; }
                bundle.extend_from_slice(r);
                count += 1;
            }
            let seq = self.seq + 1;
            let mut payload = self.me.to_le_bytes().to_vec();
            payload.extend_from_slice(&seq.to_le_bytes());
            payload.extend_from_slice(&bundle);
            let before = out.len();
            self.flood(&payload, None, out);
            if switch_program_sdk::__export::postcard::to_allocvec(&*out).unwrap().len() > REPORT_ACTION_BYTES {
                out.truncate(before);
                // Retain both the records and sequence number for next tick.
                return;
            }
            self.pending_reports.drain(..count);
            self.seq = seq;
            self.seen.insert((self.me, seq));
            // Reports share a low-priority queue with other controllers' traffic.
            // Spread locally produced bundles over timer callbacks instead of
            // injecting the entire two-second accumulation in one burst.
            if cfg!(feature="run3") && !self.pending_reports.is_empty() {return;}
        }
        self.draining_reports = false;
    }

    /// Write `r` to the log, if it fits under LOG_LIMIT_BYTES; otherwise
    /// skip it. Only the logging switch calls this.
    fn log(&mut self, r: &Record, out: &mut Vec<Action>) {
        if cfg!(feature = "run3") && run3::log(self, r, out) {
            return;
        }
        if let Record::AddressTraffic { switch, sec, cells } = r {
            addressed::write(self, *switch, *sec, cells, out);
            return;
        }
        if let Record::Bursts(report) = r {
            self.burst_collector.accept(report.clone());
            return;
        }
        // `linkfail` sends its link records again and again: write each once.
        if cfg!(feature = "linkfail") && matches!(r, Record::Link { .. }) && !self.links_written.insert(r.encode()) {
            return;
        }
        if matches!(r, Record::Latency { .. }) {
            self.held_latency.push(r.clone());
            return;
        }
        self.write(r, out);
    }

    /// Write `r` if it fits under LOG_LIMIT_BYTES. Its encoded size, or 0
    /// if it was skipped.
    fn write(&mut self, r: &Record, out: &mut Vec<Action>) -> usize {
        self.write_leaving(r, 0, out)
    }

    /// As `write`, if `room` is left under LOG_LIMIT_BYTES after it.
    fn write_leaving(&mut self, r: &Record, room: usize, out: &mut Vec<Action>) -> usize {
        let bytes = self.written.encode(r);
        if bytes.is_empty() {
            // One explicit collector marker. Leave the rejected summary pending;
            // an exhaustion marker is never counted as its successful write.
            if !self.dictionary_exhaustion_logged {
                let marker=Record::Run3(run3::Report {switch:self.me as u8,
                    tick:self.run3.as_ref().and_then(|s|s.last_tick).unwrap_or(0),offset_ns:0,
                    rows:run3::Rows::DictionaryFull(log_ips::LIMIT as u64)});
                let marker=marker.encode();
                if self.logged+marker.len()+room<=LOG_LIMIT_BYTES {
                    self.logged+=marker.len();out.push(actions::log_write(marker));
                    self.dictionary_exhaustion_logged=true;
                }
            }
            return 0;
        }
        let reserve = if !cfg!(feature = "run3")
            && bursts::ENABLED && !self.burst_collector.finished && !matches!(r, Record::Bursts(_)) { bursts::LOG_BUDGET } else { 0 };
        if self.logged + bytes.len() + room.max(reserve) > LOG_LIMIT_BYTES {
            return 0;
        }
        self.written.wrote_output(r);
        let n = bytes.len();
        self.logged += n;
        out.push(actions::log_write(bytes));
        n
    }

    /// From LATENCY_FLUSH_NS on, write held LATENCY, up to
    /// LATENCY_FLUSH_BYTES and LATENCY_FLUSH_RECORDS a timer: even windows
    /// first, then odd ones, each in time order. A window that arrives late
    /// is held and sorted in like the rest, never written out of turn.
    fn flush_latency(&mut self, now_ns: u64, out: &mut Vec<Action>) {
        if now_ns < LATENCY_FLUSH_NS || self.held_latency.is_empty() {
            return;
        }
        // Popped from the back, so the first to go sorts last.
        let key = |r: &Record| match r {
            Record::Latency { end_s, .. } => std::cmp::Reverse((end_s % 2, *end_s)),
            _ => std::cmp::Reverse((0, 0)),
        };
        self.held_latency.sort_by_key(key);
        let mut sent = 0;
        for _ in 0..LATENCY_FLUSH_RECORDS {
            if sent >= LATENCY_FLUSH_BYTES {
                break;
            }
            let Some(r) = self.held_latency.pop() else { break; };
            // Failsafe: LATENCY stops short of the reserve, so it is the
            // first thing the cap cuts, never anything else.
            sent += self.write_leaving(&r, LATENCY_RESERVE_BYTES, out);
        }
    }

    /// Flood reports over switch interfaces, excluding the incoming interface.
    /// A fast inbound beacon cannot establish reverse-direction report service:
    /// the reverse low-priority queue can be starved by customer traffic.
    fn flood(&self, payload: &[u8], skip: Option<u16>, out: &mut Vec<Action>) {
        let direct = if cfg!(feature="run3") {
            self.local_ports.iter().copied().find(|p| Some(*p)!=skip && *p<APP_PORT && self.heard.get(p).is_some_and(|(peer,_)|*peer==LOGGER))
        } else {None};
        // Each injected copy spends export tokens in action order. Prefer an
        // observed direct collector neighbour before the redundant copies, so
        // an almost-empty bucket does not discard our shortest delivery path.
        // Still send every alternate: a direct report queue can be starved.
        for port in direct.iter().chain(self.local_ports.iter().filter(|p| Some(**p) != skip && **p < APP_PORT && Some(**p)!=direct)) {
            out.push(actions::inject_packet(*port, REPORT_IP, REPORT_IP, PROTO_REPORT, 1, payload.to_vec()));
        }
    }

    /// A report from another switch: `[origin u32][seq u32][records]`.
    fn on_report(&mut self, payload: &[u8], port: u16, out: &mut Vec<Action>) {
        if payload.len() < 8 {
            return;
        }
        let origin = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let seq = u32::from_le_bytes(payload[4..8].try_into().unwrap());
        if !self.seen.insert((origin, seq)) {
            return;
        }
        let records=if cfg!(feature="run3") {Record::decode_network(&payload[8..])}
            else if self.me==LOGGER {Record::decode(&payload[8..])} else {Vec::new()};
        if cfg!(feature="run3") {
            for r in &records {run3::receive(self,origin,r);}
        }
        if self.me==LOGGER {
            for r in &records {self.log(r,out);}
        } else {
            self.flood(payload, Some(port), out);
        }
    }

    /// A port quiet for QUIET periods, or speaking again, is a record.
    fn watch_links(&mut self, now_ns: u64, made: &mut Vec<Record>) {
        let quiet = QUIET * self.period_ns;
        let mut ports: Vec<u16> = self.heard.keys().copied().collect();
        ports.sort_unstable();
        for port in ports {
            let (neighbour, last) = self.heard[&port];
            let is_quiet = now_ns.saturating_sub(last) >= quiet;
            if is_quiet == self.silent.contains(&port) {
                continue;
            }
            if is_quiet {
                self.silent.insert(port);
            } else {
                self.silent.remove(&port);
            }
            let at = if is_quiet { last } else { now_ns };
            made.push(Record::Link { silent: is_quiet, switch: self.me as u8, neighbour: neighbour as u8, port, at_ms: (at / 1_000_000) as u32 });
        }
    }

    /// Customer and report packets each port refused since the last timer.
    fn count_drops(&mut self, port_drops: &[PortDrops]) {
        for d in port_drops {
            let report = d.queues.get(1).copied().unwrap_or(0) as u64;
            let (customer, reports) = self.drops.entry(d.port).or_default();
            *customer += (d.dropped as u64).saturating_sub(report);
            *reports += report;
        }
    }

    /// At each second boundary, what entered and left here since the last
    /// one, what came in on each link, each route that changed, and what
    /// each port refused. TRAFFIC goes out every second, empty if nothing
    /// entered, so a second missing from the log is a lost report, not a
    /// quiet one.
    fn count_traffic(&mut self, now_ns: u64, counters: &[CounterSnapshot], made: &mut Vec<Record>) {
        let sec = now_ns / SECOND_NS;
        if sec == self.last_sec {
            return;
        }
        let find = |id| counters.iter().find(|c| c.id.0 == id);
        let (Some(pkts), Some(bytes)) = (find(C_PKTS), find(C_BYTES)) else {
            return;
        };
        let (unnumbered, slots) = (self.unnumbered(), self.slots() as usize);
        let refresh = self.last_sec % TRAFFIC_REFRESH_S as u64 == 0;
        let mut cells = Vec::new();
        let mut address_cells = Vec::new();
        let mut address_totals = BTreeMap::<(u32,u8,u8),(u64,u64)>::new();
        for i in 0..slots.min(pkts.values.len()).min(bytes.values.len()) {
            let dp = pkts.values[i] - self.last_pkts[i];
            let db = bytes.values[i] - self.last_bytes[i];
            self.last_pkts[i] = pkts.values[i];
            self.last_bytes[i] = bytes.values[i];
            if DELTA_CUSTOMERS {
                let c=addressed::cell(self,i as u32,0,0,&bytes.values);
                let total=address_totals.entry((c.addr,c.prefix,c.class)).or_default();
                total.0+=dp;total.1+=db;
                continue;
            }
            let moves = moved(self.sent[i], (dp, db));
            let send = if DELTA_CUSTOMERS && !refresh { moves || self.moved_last[i] } else { dp != 0 };
            self.moved_last[i] = moves;
            // A refresh sends every slot that moved; the rest read as 0.
            if refresh {
                self.sent[i] = (0, 0);
            }
            if !send {
                continue;
            }
            self.sent[i] = (dp, db);
            if DELTA_CUSTOMERS {
                address_cells.push(addressed::cell(self, i as u32, dp, db, &bytes.values));
                continue;
            }
            let (j, flag) = match i as u32 {
                i if i >= 2 * unnumbered => (i - 2 * unnumbered, EGRESS_BIT),
                i if i >= unnumbered => (i - unnumbered, UNNUMBERED_BIT),
                i => (i, 0),
            };
            cells.push(Cell { cust: (j / CLASSES) as u8, class: (j % CLASSES) as u8 | flag, pkts: dp.min(u16::MAX as u64) as u16, bytes: db.min(u32::MAX as u64) as u32 });
        }
        for ((addr,prefix,class),value) in address_totals {
            let (previous,repeated)=self.address_sent.entry((addr,prefix,class)).or_default();
            let moves=moved(*previous,value);
            let send = if cfg!(feature = "login") {
                value.0 != 0 || *previous != (0, 0)
            } else if refresh { value.0 != 0 } else { moves || *repeated };
            *repeated=moves;
            if refresh {*previous=(0,0);}
            if send {
                *previous=value;
                address_cells.push(addressed::AddressCell {addr,prefix,class,pkts:value.0.min(u16::MAX as u64) as u16,bytes:value.1.min(U24_MAX as u64) as u32});
            }
        }
        let new = bytes.values.get(slots..).unwrap_or_default();
        for i in 0..self.last_new.len().min(new.len()) {
            let dn = new[i] - self.last_new[i];
            if dn > 0 {
                if DELTA_CUSTOMERS {
                    let (addr, prefix) = self.customers.get(i.wrapping_sub(1)).copied().unwrap_or((0, 255));
                    address_cells.push(addressed::AddressCell { addr, prefix, class: CLASS_NEW, pkts: dn.min(u16::MAX as u64) as u16, bytes: 0 });
                } else {
                    cells.push(Cell { cust: i as u8, class: CLASS_NEW, pkts: dn.min(u16::MAX as u64) as u16, bytes: 0 });
                }
                self.last_new[i] = new[i];
            }
        }
        // Labelled with the second that just ended.
        let ended = self.last_sec as u16;
        self.last_sec = sec;
        let switch = self.me as u8;
        // `chunks` of nothing is nothing; a quiet second still gets one.
        let traffic = if cells.is_empty() { vec![Vec::new()] } else { cells.chunks(MAX_CELLS).map(<[Cell]>::to_vec).collect() };
        let record = |cells| { if DELTA_CUSTOMERS { Record::CustomerDelta { switch, sec: ended, cells } } else { Record::Traffic { switch, sec: ended, cells,
                } } };
        if DELTA_CUSTOMERS {
            if address_cells.is_empty() { made.push(Record::AddressTraffic { switch, sec: ended, cells: vec![] }); }
            for chunk in address_cells.chunks(70) {
                made.push(Record::AddressTraffic { switch, sec: ended, cells: chunk.to_vec() });
            }
        } else { made.extend(traffic.into_iter().map(record)); }
        let pairs = std::mem::take(&mut self.new_pairs);
        made.extend(pairs.chunks(MAX_PAIRS).map(|chunk| Record::Pairs { switch, sec: ended, pairs: chunk.to_vec() }));
        let drops = std::mem::take(&mut self.drops);
        if !drops.is_empty() {
            let clip = |n: u64| n.min(u32::MAX as u64) as u32;
            let ports = drops.into_iter().map(|(port, (customer, report))| Dropped { port, customer: clip(customer), report: clip(report) }).collect();
            made.push(Record::Drops { switch, sec: ended, ports });
        }
        if let Some(ttl) = find(C_TTL) {
            self.count_ttl(sec, ttl, made);
        }
        if let Some(rungs) = find(ladder::COUNTER) {
            made.extend(self.ladder.second(self.me as u8, sec as u16, rungs));
        }
        if let Some(route) = find(C_ROUTE) {
            self.count_routes(ended as u64, route, made);
        }
        let Some(link) = find(C_LINK) else {
            return;
        };
        let ports = self
            .local_ports
            .iter()
            .copied()
            .filter(|&p| p < APP_PORT)
            .filter_map(|p| {
                let now = *link.values.get(p as usize)?;
                let moved = now - std::mem::replace(&mut self.last_link[p as usize], now);
                Some((p, moved.min(u32::MAX as u64) as u32))
            })
            .collect();
        made.push(Record::Links { switch, sec: ended, ports });
    }

    /// At the end of each TTL_WINDOW_S window (and at 39 s, the last
    /// second a timer sees), the lowest TTL in on each port since the last
    /// one: the first bucket, from TTL 0 up, whose count rose.
    fn count_ttl(&mut self, sec: u64, ttl: &CounterSnapshot, made: &mut Vec<Record>) {
        if sec % TTL_WINDOW_S != 0 && sec != LAST_WINDOW_NS / SECOND_NS {
            return;
        }
        let mut ports = Vec::new();
        for class in 0..TTL_CLASSES {
            let rose = (0..=TTL_CAP).find(|t| {
                let i = (t * TTL_CLASSES + class) as usize;
                ttl.values.get(i).zip(self.last_ttl.get(i)).is_some_and(|(now, last)| now > last)
            });
            if let Some(t) = rose {
                let port = if class == TTL_CLASSES - 1 { APP_PORT } else { class as u16 };
                ports.push((port, t as u8));
            }
        }
        let n = self.last_ttl.len().min(ttl.values.len());
        self.last_ttl[..n].copy_from_slice(&ttl.values[..n]);
        if !ports.is_empty() {
            made.push(Record::MinTtl { switch: self.me as u8, end_s: sec as u16, ports });
        }
    }

    /// The ports each (customer, direction) left by in second `ended`; a
    /// set that differs from the last one reported is a ROUTES cell. A
    /// customer that sent nothing keeps its route, so a pause is not a
    /// change. Every ROUTES_REFRESH_S seconds every route goes out again.
    fn count_routes(&mut self, ended: u64, route: &CounterSnapshot, made: &mut Vec<Record>) {
        let mut changed = Vec::new();
        for (block, slots) in route.values.chunks(ROUTE_BLOCK as usize / 2).enumerate() {
            let start = block * ROUTE_BLOCK as usize / 2;
            let mut ports = 0u8;
            for (idx, &now) in slots.iter().enumerate() {
                let Some(last) = self.last_route.get_mut(start + idx) else { break; };
                if now > *last {
                    ports |= 1 << idx;
                }
                *last = now;
            }
            let key = ((block / 2) as u8, (block % 2) as u8);
            if ports != 0 && self.routes.insert(key, ports) != Some(ports) {
                changed.push(Route { cust: key.0, dir: key.1, ports });
            }
        }
        let routes = if ended > 0 && ended % ROUTES_REFRESH_S == 0 {
            self.routes.iter().map(|(&(cust, dir), &ports)| Route { cust, dir, ports }).collect()
        } else {
            changed
        };
        if !routes.is_empty() {
            made.push(Record::Routes { switch: self.me as u8, sec: ended as u16, routes });
        }
    }

    /// At the end of each window, every port's keepalive delays.
    fn report_latency(&mut self, now_ns: u64, made: &mut Vec<Record>) {
        let end = self.window_end_ns;
        if now_ns < end {
            return;
        }
        // Every WINDOW_NS up to 39 s, which closes the last one; then never.
        self.window_end_ns = if end + WINDOW_NS < RUN_NS {
            end + WINDOW_NS
        } else if end < LAST_WINDOW_NS {
            LAST_WINDOW_NS
        } else {
            u64::MAX
        };
        let end_s = (end / SECOND_NS) as u16;
        let mut ports: Vec<u16> = self.heard.keys().copied().collect();
        ports.sort_unstable();
        let rows = ports
            .into_iter()
            .map(|port| {
                let mut d = self.delays.remove(&port).unwrap_or_default();
                d.sort_unstable();
                PortLatency {
                    port,
                    neighbour: self.heard[&port].0 as u8,
                    count: d.len().min(u16::MAX as usize) as u16,
                    p1: percentile(&d, 1),
                    p50: percentile(&d, 50),
                    p99: percentile(&d, 99),
                }
            })
            .collect::<Vec<_>>();
        self.delays.clear();
        if !rows.is_empty() {
            made.push(Record::Latency { switch: self.me as u8, end_s, ports: rows });
        }
    }
}

impl OurLogger {
    /// With `portstats`: the end of a watched link keeps its port facing the
    /// other end, in LINKS, DROPS and LATENCY, and its CAPACITY whole (it
    /// goes out at 0.2 s, maybe before the first keepalive names the
    /// port). Any other switch, and any other record, sends nothing.
    fn keep_watched_port(&self, made: &mut Vec<Record>) {
        let other = PORTSTATS_LINKS.iter().find_map(|&(a, b)| match self.me {
            m if m == a => Some(b),
            m if m == b => Some(a),
            _ => None,
        });
        let Some(other) = other else {
            made.clear();
            return;
        };
        let faces = |port: u16| self.heard.get(&port).is_some_and(|&(n, _)| n == other);
        made.retain_mut(|r| match r {
            Record::Links { ports, .. } => {
                ports.retain(|&(p, _)| faces(p));
                !ports.is_empty()
            }
            Record::Drops { ports, .. } => {
                ports.retain(|d| faces(d.port));
                !ports.is_empty()
            }
            Record::Latency { ports, .. } => {
                ports.retain(|l| faces(l.port));
                !ports.is_empty()
            }
            Record::Capacity { .. } => true,
            _ => false,
        });
    }
}

impl SwitchProgram for OurLogger {
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let (mut me, setup) = Self::new(input.switch_id, input.local_ports, &input.customers);
        if cfg!(feature="run3") {me.export=run3_export::State::new(input.observe);}
        me.capacity_kbps = input.port_capacity_bps.iter().map(|b| (b / 1_000).min(u32::MAX as u64) as u32).collect();
        if let Some(h) = input.harness {
            me.period_ns = h.keepalive_period_ns;
        }
        (me, setup)
    }

    fn init(switch_id: u32, local_ports: Vec<u16>) -> (Self, ProgramSetup) {
        Self::new(switch_id, local_ports, &[])
    }

    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = Vec::new();
        if low_ttl::ENABLED && matches!(ev.reason, PuntReason::Custom(low_ttl::PUNT | low_ttl::PUNT_NEW)) {
            // The log timestamp is packet arrival, not delayed controller delivery.
            if let Ok(at_ms) = u16::try_from(ev.arrived_ns / 1_000_000) {
                self.low_ttl_events.push(Record::LowTtlHosts { at_ms, switch: self.me as u8,
                    port: ev.ingress_port, ttl: ev.ip_ttl,
                    src: CustomerHost::from_ip(ev.ip_src, &self.customers),
                    dst: CustomerHost::from_ip(ev.ip_dst, &self.customers) });
            }
            if ev.reason == PuntReason::Custom(low_ttl::PUNT_NEW) { self.new_pairs.push((ev.ip_src, ev.ip_dst)); }
        } else if ev.reason == PuntReason::Custom(PUNT_NEW_PAIR) {
            self.new_pairs.push((ev.ip_src, ev.ip_dst));
        } else if ev.ip_proto == PROTO_REPORT {
            self.on_report(&ev.payload, ev.ingress_port, &mut out);
        } else if let Some(k) = keepalive(&ev.payload) {
            // `arrived_ns` is when the packet reached the switch; `now_ns`
            // is later, when the punt came through to us.
            self.heard.insert(ev.ingress_port, (k.switch, ev.arrived_ns));
            let us = ev.arrived_ns.saturating_sub(k.sent_ns) / 1_000;
            self.delays.entry(ev.ingress_port).or_default().push(us.min(u32::MAX as u64) as u32);
        }
        if cfg!(feature="run3") {self.export.pace(ev.now_ns,out)} else {out}
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if cfg!(feature = "run3") {
            let now=ev.now_ns;
            let out=run3::timer(self, ev);
            return self.export.pace(now,out);
        }
        let ev = if DELTA_CUSTOMERS { addressed::unpack_counters(self, ev) } else { ev };
        let mut out = Vec::new();
        if self.me == LOGGER {
            // Ask for the log at time zero; the customer list goes first,
            // on the next timer, once the log is ours.
            match self.ticks {
                0 => out.push(actions::name_logging_switch()),
                1 if !NO_PAIRS => self.log(&Record::Customers(self.customers.clone()), &mut out),
                _ => {}
            }
        }
        if low_ttl::ENABLED {
            let epoch = ev.now_ns / SECOND_NS + 1;
            if epoch != self.ttl_epoch {
                out.extend(low_ttl::advance(epoch, self.ttl_epoch));
                self.ttl_epoch = epoch;
            }
        }
        let mut made = std::mem::take(&mut self.low_ttl_events);
        if self.ticks == CAPACITY_TICK && !self.capacity_kbps.is_empty() {
            let ports = self.local_ports.iter().copied().zip(self.capacity_kbps.iter().copied()).collect();
            made.push(Record::Capacity { switch: self.me as u8, ports });
        }
        self.ticks += 1;
        self.watch_links(ev.now_ns, &mut made);
        if bursts::ENABLED {
            made.extend(self.burst_state.tick(self.me as u8, self.slots() as usize, self.byte_slots() as usize, self.blocks as usize, &ev));
        }
        self.count_drops(&ev.port_drops);
        self.count_traffic(ev.now_ns, &ev.counters, &mut made);
        self.report_latency(ev.now_ns, &mut made);
        if size_quintiles::ENABLED {
            let sec = ev.now_ns / SECOND_NS;
            let window = sec / size_quintiles::WINDOW_S;
            let partial = sec == LAST_WINDOW_NS / SECOND_NS;
            if window > self.size_window || (partial && self.size_window == window) {
                let start_s = (self.size_window * size_quintiles::WINDOW_S) as u16;
                if let Some(bytes) = ev.counters.iter().find(|c| c.id.0 == C_BYTES) {
                    let offset = (self.slots() + self.blocks) as usize;
                    let rows = size_quintiles::rows(bytes.values.get(offset..).unwrap_or_default(),
                        size_quintiles::epoch_base(start_s as u64 * SECOND_NS), self.blocks);
                    for chunk in rows.chunks(60) {
                        made.push(Record::SizeQuartiles { switch: self.me as u8, window: (start_s / 5) as u8, rows: chunk.to_vec() });
                    }
                }
                self.size_window = if partial { window + 1 } else { window };
                if !partial {
                    out.extend(low_ttl::advance_size(size_quintiles::epoch_base(ev.now_ns),
                        size_quintiles::epoch_base(start_s as u64 * SECOND_NS)));
                }
            }
        }
        if cfg!(feature = "delay") {
            // Delay and load on link 1-2, and the port speeds that make
            // the load a fraction; nothing else, from nowhere else.
            let mine = DELAY_SWITCHES.contains(&self.me);
            made.retain(|r| { mine && matches!(r, Record::Latency { .. } | Record::Links { .. } | Record::Capacity { .. })
            });
        }
        if cfg!(feature = "traceroute") {
            // Only low TTLs: MINTTL rows at or under TRACE_LOW_TTL, from
            // every switch, and nothing else. A quiet network sends nothing.
            made = made
                .into_iter()
                .filter_map(|r| match r {
                    Record::MinTtl { switch, end_s, mut ports } => {
                        ports.retain(|&(_, ttl)| ttl <= TRACE_LOW_TTL);
                        (!ports.is_empty()).then_some(Record::MinTtl { switch, end_s, ports })
                    }
                    _ => None,
                })
                .collect();
        }
        if cfg!(feature = "ladder") {
            // Only the logging switch's own HOST_TTLS: nothing travels.
            let logs = self.me == LOGGER;
            made.retain(|r| logs && matches!(r, Record::HostTtls { .. }));
        }
        if cfg!(feature = "linkfail") {
            // SILENT and HEARD on the watched links only, from their ends;
            // and every LINKFAIL_RESTATE_TICKS, all of them again.
            let me = self.me as u8;
            let watched_port = |port: u16| { self.heard.get(&port).is_some_and(|&(n, _)| watched_link(me, n as u8))
            };
            let mut drops: Vec<Record> = made
                .iter()
                .filter_map(|r| match r {
                    // Customer packets the ports facing a watched link
                    // refused: what tells a full link from a failed one.
                    Record::Drops { switch, sec, ports } => {
                        let ports: Vec<Dropped> = ports.iter().copied().filter(|d| d.customer > 0 && watched_port(d.port)).collect();
                        (!ports.is_empty()).then(|| Record::Drops { switch: *switch, sec: *sec, ports })
                    }
                    _ => None,
                })
                .collect();
            made.retain(|r| matches!(r, Record::Link { switch, neighbour, .. } if watched_link(*switch, *neighbour)));
            self.link_history.extend(made.iter().cloned());
            let excess = self.link_history.len().saturating_sub(LINKFAIL_HISTORY);
            self.link_history.drain(..excess);
            if self.ticks % LINKFAIL_RESTATE_TICKS == 0 {
                // The history holds this tick's records too.
                made = self.link_history.clone();
            }
            // DROPS go once, never again: the rules read either end's, and
            // S1, the logging switch, is an end of every watched link but
            // 10-11, so its own never cross a link.
            made.append(&mut drops);
        }
        if cfg!(feature = "portstats") {
            self.keep_watched_port(&mut made);
        }
        if cfg!(feature = "wireloss") {
            let peer = match self.me { 11 => Some(12), 12 => Some(11), _ => None };
            let faces = |p: u16| peer.is_some_and(|n| self.heard.get(&p).is_some_and(|x| x.0 == n));
            made.retain_mut(|r| match r {
                Record::Traffic { cells, .. } if self.me == 11 => {
                    cells.retain(|c| c.class & 0x7f == 1);
                    true // Empty records establish quiet seconds and report coverage.
                }
                Record::Links { ports, .. } => { ports.retain(|x| faces(x.0)); !ports.is_empty() }
                Record::Latency { ports, .. } => { ports.retain(|x| faces(x.port)); !ports.is_empty() }
                Record::Drops { ports, .. } => { ports.retain(|x| faces(x.port)); !ports.is_empty() }
                Record::Capacity { .. } => peer.is_some(),
                _ => false,
            });
        }
        if cfg!(feature = "traffic") {
            // What enters the network at S2 and S8, each second; nothing
            // else, from nowhere else.
            let mine = TRAFFIC_SWITCHES.contains(&self.me);
            made.retain(|r| mine && matches!(r, Record::Traffic { .. }));
        }
        if cfg!(feature = "login") {
            made.retain(|r| self.me == 8 && matches!(r, Record::AddressTraffic { .. }));
        }
        self.queue_reports(made, ev.now_ns, &mut out);
        if self.me == LOGGER {
            let summaries = if bursts::ENABLED && ev.now_ns >= bursts::FINALIZE_NS {
                self.burst_collector.finish()
            } else { vec![] };
            // Both batches fit individually, but together can exceed the
            // controller's 4096-byte action-output limit. Delay latency one tick.
            if summaries.is_empty() {
                self.flush_latency(ev.now_ns, &mut out);
            } else {
                for r in summaries { self.write(&Record::Bursts(r), &mut out); }
            }
        }
        // Aim at the next 100 ms mark: an action lands a control delay
        // after the call, so a plain TICK_NS drifts and a second would
        // sometimes hold nine ticks.
        out.push(actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS));
        out
    }
}

/// With `linkfail`: `switch`'s port toward `neighbour` is an end of a
/// watched link.
fn watched_link(switch: u8, neighbour: u8) -> bool {
    LINKFAIL_LINKS.iter().any(|&(a, b)| (a, b) == (switch, neighbour) || (b, a) == (switch, neighbour))
}

// Off for detectors, which link this crate only to decode the log.
#[cfg(feature = "switch")]
switch_program!(OurLogger);

#[cfg(test)]
mod tests {
    use super::*;

    fn every_kind() -> Vec<Record> {
        vec![
            Record::Customers(vec![(0x0a00_1e00, 24), (0x0a00_2000, 24)]),
            Record::Link { silent: true, switch: 1, neighbour: 2, port: 3, at_ms: 15_070 },
            Record::Traffic {
                switch: 3,
                sec: 12,
                cells: vec![Cell { cust: 1, class: 1, pkts: 250, bytes: 250_000 }, Cell { cust: 0, class: 2 | UNNUMBERED_BIT, pkts: 3, bytes: 120 }],
            },
            Record::Latency { switch: 4, end_s: 35, ports: vec![PortLatency { port: 2, neighbour: 1, count: 48, p1: 510, p50: 900, p99: 4_200 }] },
            Record::Pairs { switch: 4, sec: 12, pairs: vec![(0x0a2c_4901, 0x0a2f_2701), (0x0a2c_4901, 0x0a2f_2702)] },
            Record::Capacity { switch: 2, ports: vec![(0, 10_000), (1, 2_000), (100, 1_000_000)] },
            Record::Drops { switch: 2, sec: 17, ports: vec![Dropped { port: 1, customer: 310, report: 4 }] },
            Record::Links { switch: 2, sec: 17, ports: vec![(0, 1_250_000), (1, 400)] },
            Record::Link { silent: false, switch: 1, neighbour: 2, port: 3, at_ms: 20_000 },
            Record::Routes { switch: 7, sec: 17, routes: vec![Route { cust: 2, dir: 0, ports: 0b10 }, Route { cust: 0, dir: 1, ports: 0b1010_0000 }] },
            Record::PortTraffic { switch: 7, sec: 17, cells: vec![Cell { cust: 101, class: 1, pkts: 40, bytes: 60_000 }, Cell { cust: 102, class: CLASS_ACK | EGRESS_BIT, pkts: 40, bytes: 1_600 }] },
            Record::Hosts { switch: 7, hosts: vec![(101, 0x0a00_1e05), (102, 0x0a2f_2701)] },
            Record::MinTtl { switch: 7, end_s: 20, ports: vec![(1, 3), (100, 63)] },
            Record::HostTtls { switch: 4, end_s: 20, steps: 19, counts: vec![3, 2, 3, 2, 3, 2, 3, 255] },
        ]
    }

    const SWITCH_PORTS: [u16; 2] = [0, 1];

    /// A switch that is not the logger: two switch ports and a host port.
    fn reporter() -> OurLogger {
        OurLogger::new(3, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &contract(3)).0
    }

    /// A switch that is not the logger, with host ports 100 to 100 + n - 1.
    #[cfg(feature = "routes")]
    fn with_hosts(n: u16, customers: &[Customer]) -> OurLogger {
        OurLogger::new(3, SWITCH_PORTS.into_iter().chain((0..n).map(|h| APP_PORT + h)).collect(), customers).0
    }

    /// Every counter array the reporter declares, all zero but the bytes in
    /// on each switch port.
    fn counters(link_bytes: [u64; 2]) -> Vec<CounterSnapshot> {
        counters_for(&reporter(), link_bytes)
    }

    /// `counters`, sized for `me`.
    fn counters_for(me: &OurLogger, link_bytes: [u64; 2]) -> Vec<CounterSnapshot> {
        let mut link = vec![0; LINK_SLOTS as usize];
        link[..2].copy_from_slice(&link_bytes);
        let mut arrays = vec![(C_PKTS, vec![0; me.slots() as usize]), (C_BYTES, vec![0; me.byte_slots() as usize])];
        if cfg!(feature = "links") {
            arrays.push((C_LINK, link));
        }
        if cfg!(feature = "routes") {
            arrays.push((C_ROUTE, vec![0; (me.blocks * ROUTE_BLOCK) as usize]));
        }
        if cfg!(feature = "ttl") {
            arrays.push((C_TTL, vec![0; TTL_SLOTS as usize]));
        }
        if ladder::ENABLED {
            arrays.push((ladder::COUNTER, vec![0; ladder::SLOTS]));
        }
        arrays.into_iter().map(|(id, values)| CounterSnapshot { id: wire::CounterArrayIdW(id), values }).collect()
    }

    /// Slot `slot` of counter array `id` in `c`, set to `n`.
    fn set(c: &mut [CounterSnapshot], id: u32, slot: u32, n: u64) {
        c.iter_mut().find(|c| c.id.0 == id).unwrap().values[slot as usize] = n;
    }

    /// `counters`, with route slot `cust * 16 + dir * 8 + idx` at `n` packets
    /// for each `(cust, dir, idx, n)`.
    fn with_routes(routes: &[(u32, u32, u32, u64)]) -> Vec<CounterSnapshot> {
        let mut c = counters([0, 0]);
        let route = c.iter_mut().find(|c| c.id.0 == C_ROUTE).unwrap();
        for &(cust, dir, idx, n) in routes {
            route.values[(cust * ROUTE_BLOCK + dir * ROUTE_BLOCK / 2 + idx) as usize] = n;
        }
        c
    }

    fn routes_in(sent: &[Record]) -> Vec<Route> {
        sent.iter().flat_map(|r| { if let Record::Routes { routes, .. } = r { routes.clone() } else { vec![]
                } }).collect()
    }

    fn timer(now_ns: u64, counters: Vec<CounterSnapshot>, port_drops: Vec<PortDrops>) -> TimerEvent {
        TimerEvent { now_ns, port_drops, counters }
    }

    /// The records of each report sent out of port 0, in order.
    fn reports(actions: &[Action]) -> Vec<Vec<Record>> {
        actions
            .iter()
            .filter_map(|a| match a {
                Action::InjectPacket { port, payload, .. } if port.0 == SWITCH_PORTS[0] => { Some(Record::decode(&payload[8..]))
                }
                _ => None,
            })
            .collect()
    }

    /// Sampling tests inspect records immediately, independently of transport
    /// cadence. Batching tests below exercise the real schedule separately.
    fn sent_at(me: &mut OurLogger, now_ns: u64, counters: Vec<CounterSnapshot>, port_drops: Vec<PortDrops>) -> Vec<Record> {
        let mut records = reports(&me.on_timer(timer(now_ns, counters, port_drops))).concat();
        while !me.pending_reports.is_empty() {
            let mut actions = Vec::new();
            me.drain_reports(&mut actions);
            assert!(!actions.is_empty(), "pending report cannot make progress");
            records.extend(reports(&actions).concat());
        }
        records.into_iter().map(|r| match r {
            Record::AddressTraffic {switch,sec,cells} => Record::CustomerDelta {switch,sec,cells:cells.into_iter().map(|c| Cell {
                cust: me.customers.iter().position(|p|*p==(c.addr,c.prefix)).map_or(0,|i|(i+1) as u8),
                class:c.class,pkts:c.pkts,bytes:c.bytes,
            }).collect()},
            other=>other,
        }).collect()
    }

    #[test]
    #[cfg(not(feature = "run3"))]
    fn a_second_with_nothing_entering_still_reports_its_traffic() {
        let mut me = reporter();
        let sent = sent_at(&mut me, SECOND_NS, counters([0, 0]), vec![]);
        let quiet = if DELTA_CUSTOMERS { Record::CustomerDelta { switch: 3, sec: 0, cells: vec![] } } else { Record::Traffic { switch: 3, sec: 0, cells: vec![] } };
        assert!(sent.contains(&quiet), "{sent:?}");
    }

    /// The counter slot of `class` in `block`, in copy `copy`: 0 in and
    /// numbered, 1 in and unnumbered, 2 out to a host.
    #[cfg(feature = "routes")]
    fn slot(me: &OurLogger, copy: u32, block: u32, class: u8) -> u32 {
        copy * me.unnumbered() + block * CLASSES + class as u32
    }

    #[test]
    #[cfg(all(not(feature = "routes"),not(feature = "run3")))]
    fn claim_builds_count_new_connections_by_customer() {
        let mut me = reporter();
        let mut c = counters([0, 0]);
        // Contract row 1 (cust 2) opened 5 connections.
        set(&mut c, C_BYTES, me.slots() + 2, 5);
        let sent = sent_at(&mut me, SECOND_NS, c, vec![]);
        assert!(sent.contains(&Record::Traffic { switch: 3, sec: 0, cells: vec![Cell { cust: 2, class: CLASS_NEW, pkts: 5, bytes: 0 }] }), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn the_truth_build_counts_traffic_by_customer_in_and_out() {
        let mut me = with_hosts(3, &contract(3));
        let mut c = counters_for(&me, [0, 0]);
        // Customer 1 sends TCP; customer 2 receives ACKs.
        set(&mut c, C_PKTS, slot(&me, 0, 1, 1), 40);
        set(&mut c, C_BYTES, slot(&me, 0, 1, 1), 60_000);
        set(&mut c, C_PKTS, slot(&me, 2, 2, CLASS_ACK), 40);
        set(&mut c, C_BYTES, slot(&me, 2, 2, CLASS_ACK), 1_600);
        let sent = sent_at(&mut me, SECOND_NS, c, vec![]);
        let cells = vec![Cell { cust: 1, class: 1, pkts: 40, bytes: 60_000 }, Cell { cust: 2, class: CLASS_ACK | EGRESS_BIT, pkts: 40, bytes: 1_600 }];
        assert!(sent.contains(&Record::CustomerDelta { switch: 3, sec: 0, cells }), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn the_truth_build_counts_new_connections_by_customer() {
        let mut me = with_hosts(3, &contract(3));
        let mut c = counters_for(&me, [0, 0]);
        set(&mut c, C_BYTES, me.slots() + 1, 5);
        let sent = sent_at(&mut me, SECOND_NS, c, vec![]);
        assert!(sent.contains(&Record::CustomerDelta { switch: 3, sec: 0, cells: vec![Cell { cust: 1, class: CLASS_NEW, pkts: 5, bytes: 0 }] }), "{sent:?}");
    }

    /// The cells customer 1's TCP slot sends, second by second, given its
    /// (pkts, bytes) each second.
    #[cfg(feature = "routes")]
    fn customer_1_tcp_cells(per_second: &[(u64, u64)]) -> Vec<Vec<Cell>> {
        let mut me = with_hosts(3, &contract(3));
        let mut total = (0, 0);
        let mut seconds = Vec::new();
        for (k, &(pkts, bytes)) in per_second.iter().enumerate() {
            total = (total.0 + pkts, total.1 + bytes);
            let mut c = counters_for(&me, [0, 0]);
            set(&mut c, C_PKTS, slot(&me, 0, 1, 1), total.0);
            set(&mut c, C_BYTES, slot(&me, 0, 1, 1), total.1);
            let sent = sent_at(&mut me, (k as u64 + 1) * SECOND_NS, c, vec![]);
            seconds.push(sent.into_iter().filter_map(|r| { if let Record::CustomerDelta { cells, .. } = r { Some(cells) } else { None } }).flatten().collect());
        }
        seconds
    }

    #[cfg(feature = "routes")]
    fn tcp_1(pkts: u16, bytes: u32) -> Vec<Cell> {
        vec![Cell { cust: 1, class: 1, pkts, bytes }]
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn a_customer_steady_within_a_tenth_is_sent_twice_then_held() {
        let sent = customer_1_tcp_cells(&[(100, 100_000), (105, 105_000), (95, 95_000), (100, 100_000)]);
        assert_eq!(sent, vec![tcp_1(100, 100_000), tcp_1(105, 105_000), vec![], vec![]]);
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn a_customer_that_moves_more_than_a_tenth_is_sent_again() {
        let sent = customer_1_tcp_cells(&[(100, 100_000), (111, 111_000), (99, 99_000)]);
        assert_eq!(sent, vec![tcp_1(100, 100_000), tcp_1(111, 111_000), tcp_1(99, 99_000)]);
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn a_customer_that_stops_is_sent_as_a_zero_cell_twice() {
        let sent = customer_1_tcp_cells(&[(100, 100_000), (0, 0), (0, 0), (0, 0)]);
        assert_eq!(sent, vec![tcp_1(100, 100_000), tcp_1(0, 0), tcp_1(0, 0), vec![]]);
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn a_start_is_sent_twice_but_one_packet_more_is_held() {
        let sent = customer_1_tcp_cells(&[(0, 0), (1, 1_000), (2, 2_000), (2, 2_000)]);
        assert_eq!(sent, vec![vec![], tcp_1(1, 1_000), tcp_1(2, 2_000), vec![]]);
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn bigger_packets_at_the_same_count_are_sent() {
        let sent = customer_1_tcp_cells(&[(10, 10_000), (10, 15_000)]);
        assert_eq!(sent, vec![tcp_1(10, 10_000), tcp_1(10, 15_000)]);
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn every_moving_cell_is_sent_again_every_refresh() {
        let sent = customer_1_tcp_cells(&[(100, 100_000); 12]);
        let at: Vec<usize> = sent.iter().enumerate().filter(|(_, cells)| !cells.is_empty()).map(|(k, _)| k).collect();
        assert_eq!(at, vec![0, 1, TRAFFIC_REFRESH_S as usize]);
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn new_connections_are_sent_every_second_they_move() {
        let mut me = with_hosts(3, &contract(3));
        let news: Vec<Record> = (1..=2u64)
            .flat_map(|k| {
                let mut c = counters_for(&me, [0, 0]);
                set(&mut c, C_BYTES, me.slots() + 1, 5 * k);
                sent_at(&mut me, k * SECOND_NS, c, vec![])
            })
            .filter(|r| matches!(r, Record::CustomerDelta { .. }))
            .collect();
        let new = |sec| Record::CustomerDelta { switch: 3, sec, cells: vec![Cell { cust: 1, class: CLASS_NEW, pkts: 5, bytes: 0 }] };
        assert_eq!(news, vec![new(0), new(1)]);
    }

    #[test]
    #[cfg(feature = "links")]
    #[cfg(not(feature = "run3"))]
    fn links_report_the_bytes_in_on_every_switch_port_each_second() {
        let mut me = reporter();
        sent_at(&mut me, SECOND_NS, counters([500, 0]), vec![]);
        let sent = sent_at(&mut me, 2 * SECOND_NS, counters([1_500, 40]), vec![]);
        assert!(sent.contains(&Record::Links { switch: 3, sec: 1, ports: vec![(0, 1_000), (1, 40)] }), "{sent:?}");
    }

    /// Every record `me` sends over its first `secs` seconds of timers.
    #[cfg(feature = "delay")]
    fn sent_over(me: &mut OurLogger, secs: u64) -> Vec<Record> {
        (1..=secs * 10).flat_map(|t| sent_at(me, t * TICK_NS, counters([t * 1_000, 0]), vec![])).collect()
    }

    #[test]
    #[cfg(feature = "delay")]
    fn delay_a_switch_off_link_1_2_sends_nothing() {
        let mut me = reporter();
        assert_eq!(sent_over(&mut me, 3), vec![]);
    }

    #[test]
    #[cfg(feature = "delay")]
    fn delay_s2_sends_only_latency_links_and_capacity() {
        let mut me = OurLogger::new(2, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        me.capacity_kbps = vec![10_000, 10_000, 1_000_000];
        me.heard.insert(SWITCH_PORTS[0], (1, 0));
        let sent = sent_over(&mut me, 3);
        let has = |f: fn(&Record) -> bool| sent.iter().any(f);
        assert!(has(|r| matches!(r, Record::Latency { switch: 2, .. })), "{sent:?}");
        assert!(has(|r| matches!(r, Record::Links { switch: 2, .. })), "{sent:?}");
        assert!(has(|r| matches!(r, Record::Capacity { switch: 2, .. })), "{sent:?}");
        assert!(sent.iter().all(|r| matches!(r, Record::Latency { .. } | Record::Links { .. } | Record::Capacity { .. })), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "delay")]
    fn delay_the_logging_switch_writes_no_customer_list() {
        let mut me = OurLogger::new(LOGGER, vec![SWITCH_PORTS[0]], &[Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None }]).0;
        let writes: Vec<Action> = (1..=3).flat_map(|t| me.on_timer(timer(t * TICK_NS, counters([0, 0]), vec![]))).collect();
        assert!(!writes.iter().any(|a| matches!(a, Action::LogWrite { .. })), "{writes:?}");
    }

    /// `counters`, with one packet at each `(ttl, class)` of the TTL
    /// histogram on top of `base`'s.
    #[cfg(feature = "traceroute")]
    fn with_ttls(base: &[CounterSnapshot], hits: &[(u32, u32)]) -> Vec<CounterSnapshot> {
        let mut c = base.to_vec();
        let ttl = c.iter_mut().find(|c| c.id.0 == C_TTL).unwrap();
        for &(t, class) in hits {
            ttl.values[(t * TTL_CLASSES + class) as usize] += 1;
        }
        c
    }

    #[test]
    #[cfg(feature = "traceroute")]
    fn traceroute_ordinary_ttls_send_nothing() {
        // Hosts at 63, a transit packet at 61: no low TTL, no report at all.
        let mut me = reporter();
        let c = with_ttls(&counters([0, 0]), &[(63, TTL_CLASSES - 1), (61, 0)]);
        let sent: Vec<Record> = (1..=3).flat_map(|s| sent_at(&mut me, s * SECOND_NS, with_ttls(&c, &[(63, 4)]), vec![])).collect();
        assert_eq!(sent, vec![]);
    }

    #[test]
    #[cfg(feature = "traceroute")]
    fn traceroute_sends_only_the_low_ttl_rows() {
        // A ladder's first rung from the host, a loop at TTL 1 on port 1,
        // and ordinary traffic on port 0.
        let mut me = reporter();
        let c = with_ttls(&counters([0, 0]), &[(0, TTL_CLASSES - 1), (1, 1), (62, 0), (63, TTL_CLASSES - 1)]);
        let sent = sent_at(&mut me, SECOND_NS, c, vec![]);
        assert_eq!(sent, vec![Record::MinTtl { switch: 3, end_s: 1, ports: vec![(1, 1), (APP_PORT, 0)] }]);
    }

    #[test]
    #[cfg(feature = "traceroute")]
    fn traceroute_keeps_a_row_at_the_limit_and_drops_one_past_it() {
        let mut me = reporter();
        let c = with_ttls(&counters([0, 0]), &[(TRACE_LOW_TTL as u32, 0), (TRACE_LOW_TTL as u32 + 1, 1)]);
        let sent = sent_at(&mut me, SECOND_NS, c, vec![]);
        assert_eq!(sent, vec![Record::MinTtl { switch: 3, end_s: 1, ports: vec![(0, TRACE_LOW_TTL)] }]);
    }

    #[test]
    #[cfg(feature = "traceroute")]
    fn traceroute_s4_logs_and_writes_no_customer_list() {
        assert_eq!(LOGGER, 4);
        let mut me = OurLogger::new(LOGGER, vec![SWITCH_PORTS[0]], &[Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None }]).0;
        let writes: Vec<Action> = (1..=3).flat_map(|t| me.on_timer(timer(t * TICK_NS, counters([0, 0]), vec![]))).collect();
        assert!(!writes.iter().any(|a| matches!(a, Action::LogWrite { .. })), "{writes:?}");
        // Its own low row goes straight into the log.
        let c = with_ttls(&counters([0, 0]), &[(0, TTL_CLASSES - 1)]);
        let writes = me.on_timer(timer(SECOND_NS, c, vec![]));
        let logged: Vec<u8> = writes.iter().filter_map(|a| { if let Action::LogWrite { bytes, .. } = a { Some(bytes.clone()) } else { None
                } }).flatten().collect();
        assert_eq!(Record::decode(&logged), vec![Record::MinTtl { switch: 4, end_s: 1, ports: vec![(APP_PORT, 0)] }]);
    }

    #[test]
    #[cfg(feature = "traceroute")]
    fn traceroute_never_punts_new_pairs() {
        let (_, setup) = OurLogger::new(3, vec![0, 100], &[]);
        let text = format!("{:?}", setup.into_wire().program);
        // Two punts are left: keepalives (1) and reports (2).
        assert_eq!(text.matches("Punt {").count(), 2, "{text}");
    }

    /// The records `me`'s timer at `now_ns` writes straight into the log.
    #[cfg(feature = "ladder")]
    fn logged_at(me: &mut OurLogger, now_ns: u64, counters: Vec<CounterSnapshot>) -> Vec<Record> {
        let writes = me.on_timer(timer(now_ns, counters, vec![]));
        let bytes: Vec<u8> = writes.iter().filter_map(|a| { if let Action::LogWrite { bytes, .. } = a { Some(bytes.clone()) } else { None
                } }).flatten().collect();
        Record::decode(&bytes)
    }

    #[cfg(feature = "ladder")]
    fn ladder_logger() -> OurLogger {
        OurLogger::new(LOGGER, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None }]).0
    }

    #[test]
    #[cfg(feature = "ladder")]
    fn ladder_s4_logs_and_writes_nothing_while_quiet() {
        assert_eq!(LOGGER, 4);
        let mut me = ladder_logger();
        let quiet: Vec<Record> = (1..=12).flat_map(|t| logged_at(&mut me, t * TICK_NS, counters_for(&ladder_logger(), [0, 0]))).collect();
        assert_eq!(quiet, vec![]);
    }

    #[test]
    #[cfg(feature = "ladder")]
    fn ladder_writes_each_seconds_rungs_and_steps_from_the_ladder_counter() {
        // A ladder 8 from its first packet, then one more TTL 0 and 1.
        let mut me = ladder_logger();
        let mut c = counters_for(&me, [0, 0]);
        set(&mut c, ladder::COUNTER, 0, 1);
        (1..LADDER_RUNGS).for_each(|t| set(&mut c, ladder::COUNTER, (LADDER_RUNGS + t) as u32, 1));
        set(&mut c, ladder::COUNTER, LADDER_RUNGS as u32, 1);
        set(&mut c, ladder::COUNTER, LADDER_RUNGS as u32 + 1, 2);
        assert_eq!(logged_at(&mut me, SECOND_NS, c), vec![Record::HostTtls { switch: 4, end_s: 1, steps: 9, counts: vec![2, 2, 1, 1, 1, 1, 1, 1] }]);
    }

    #[test]
    #[cfg(feature = "ladder")]
    fn ladder_other_switches_send_nothing() {
        let mut me = reporter();
        let mut c = counters([0, 0]);
        set(&mut c, ladder::COUNTER, 0, 3);
        set(&mut c, ladder::COUNTER, LADDER_RUNGS as u32 + 1, 3);
        assert_eq!(sent_at(&mut me, SECOND_NS, c, vec![]), vec![]);
    }

    #[test]
    #[cfg(not(feature = "links"))]
    fn without_the_links_feature_no_links_record_goes_out() {
        let mut me = reporter();
        let sent = sent_at(&mut me, SECOND_NS, counters([500, 0]), vec![]);
        assert!(!sent.iter().any(|r| matches!(r, Record::Links { .. })), "{sent:?}");
    }

    #[test]
    #[cfg(not(feature = "run3"))]
    fn drops_are_summed_over_the_second_and_split_customer_from_report() {
        let mut me = reporter();
        let on_port_1 = || { vec![PortDrops { port: 1, dropped: 3, policy: 0, queues: vec![2, 1] }]
        };
        let no_queues = || { vec![PortDrops { port: 100, dropped: 5, policy: 0, queues: vec![] }]
        };
        sent_at(&mut me, SECOND_NS / 2, vec![], on_port_1());
        let sent = sent_at(&mut me, SECOND_NS, counters([0, 0]), [on_port_1(), no_queues()].concat());
        let dropped = vec![Dropped { port: 1, customer: 4, report: 2 }, Dropped { port: 100, customer: 5, report: 0 }];
        assert!(sent.contains(&Record::Drops { switch: 3, sec: 0, ports: dropped }), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn a_route_goes_out_when_it_changes_and_not_while_the_customer_is_quiet() {
        let mut me = reporter();
        // Customer 2's data leaves by switch port 1 (idx 2), its acks by host port 100 (idx 5).
        let sent = sent_at(&mut me, SECOND_NS, with_routes(&[(2, 0, 2, 50), (2, 1, 5, 40)]), vec![]);
        assert_eq!(routes_in(&sent), [Route { cust: 2, dir: 0, ports: 0b100 }, Route { cust: 2, dir: 1, ports: 0b10_0000 }]);
        assert_eq!(Route { cust: 2, dir: 1, ports: 0b10_0000 }.port_list(), [100]);
        // The same ports again, then a quiet second: nothing new.
        let sent = sent_at(&mut me, 2 * SECOND_NS, with_routes(&[(2, 0, 2, 90), (2, 1, 5, 80)]), vec![]);
        assert_eq!(routes_in(&sent), []);
        let sent = sent_at(&mut me, 3 * SECOND_NS, with_routes(&[(2, 0, 2, 90), (2, 1, 5, 80)]), vec![]);
        assert_eq!(routes_in(&sent), []);
        // Failover mid-second: both ports, then only the new one.
        let sent = sent_at(&mut me, 4 * SECOND_NS, with_routes(&[(2, 0, 2, 95), (2, 0, 1, 30), (2, 1, 5, 80)]), vec![]);
        assert_eq!(routes_in(&sent), [Route { cust: 2, dir: 0, ports: 0b110 }]);
        let sent = sent_at(&mut me, 5 * SECOND_NS, with_routes(&[(2, 0, 2, 95), (2, 0, 1, 80), (2, 1, 5, 80)]), vec![]);
        assert_eq!(routes_in(&sent), [Route { cust: 2, dir: 0, ports: 0b10 }]);
        assert_eq!(Route { cust: 2, dir: 0, ports: 0b110 }.port_list(), [0, 1]);
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn every_route_goes_out_again_on_a_refresh() {
        let mut me = reporter();
        sent_at(&mut me, SECOND_NS, with_routes(&[(1, 0, 1, 5)]), vec![]);
        for s in 2..=ROUTES_REFRESH_S {
            assert_eq!(routes_in(&sent_at(&mut me, s * SECOND_NS, with_routes(&[(1, 0, 1, 5)]), vec![])), []);
        }
        let sent = sent_at(&mut me, (ROUTES_REFRESH_S + 1) * SECOND_NS, with_routes(&[(1, 0, 1, 5)]), vec![]);
        assert!(sent.contains(&Record::Routes { switch: 3, sec: ROUTES_REFRESH_S as u16, routes: vec![Route { cust: 1, dir: 0, ports: 0b10 }] }), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "ttl")]
    #[cfg(not(feature = "run3"))]
    fn min_ttl_goes_out_every_window_for_each_port_that_saw_a_packet() {
        let mut me = reporter();
        let ttl = |seen: &[(u32, u32, u64)]| {
            let mut c = counters([0, 0]);
            let slots = &mut c.iter_mut().find(|c| c.id.0 == C_TTL).unwrap().values;
            for &(t, class, n) in seen {
                slots[(t * TTL_CLASSES + class) as usize] = n;
            }
            c
        };
        // Port 1 sees TTL 60 and 3; hosts TTL 64.
        let early = [(60, 1, 9), (3, 1, 1), (64, 4, 5)];
        for s in 1..TTL_WINDOW_S {
            assert!(!sent_at(&mut me, s * SECOND_NS, ttl(&early), vec![]).iter().any(|r| matches!(r, Record::MinTtl { .. })));
        }
        let sent = sent_at(&mut me, TTL_WINDOW_S * SECOND_NS, ttl(&early), vec![]);
        assert!(sent.contains(&Record::MinTtl { switch: 3, end_s: TTL_WINDOW_S as u16, ports: vec![(1, 3), (APP_PORT, 64)] }), "{sent:?}");
        // The next window only TTL 60 moves on port 1: the 3 is not repeated.
        let later = [(60, 1, 20), (3, 1, 1), (64, 4, 5)];
        let sent = sent_at(&mut me, 2 * TTL_WINDOW_S * SECOND_NS, ttl(&later), vec![]);
        assert!(sent.contains(&Record::MinTtl { switch: 3, end_s: 2 * TTL_WINDOW_S as u16, ports: vec![(1, 60)] }), "{sent:?}");
    }

    /// A logging switch fed `n` reports of records like a busy run's, then
    /// its timers to past the flush; every LogWrite it returned, in order.
    fn run_logger(latency_per_s: usize, traffic_cells: usize) -> (OurLogger, Vec<Vec<u8>>) {
        let mut logger = OurLogger::new(LOGGER, vec![0, 1], &[]).0;
        // Isolate the latency fixture: it has no 100 ms burst samples.
        logger.burst_collector.finished = true;
        let mut writes = Vec::new();
        let mut keep = |out: Vec<Action>| {
            writes.extend(out.into_iter().filter_map(|a| { if let Action::LogWrite { bytes } = a { Some(bytes) } else { None
                } }));
        };
        // Every record's delays differ from every other's, as a busy run's do.
        let row = |j: u32| PortLatency { port: 1, neighbour: 2, count: 10, p1: 500 + 10 * j, p50: 550 + 10 * j, p99: 900 + 10 * j };
        for sec in 1..=39u16 {
            for origin in 0..15u32 {
                let mut recs = vec![Record::Traffic { switch: origin as u8, sec: sec - 1, cells: vec![Cell { cust: 1, class: 1, pkts: 9, bytes: 9_000 }; traffic_cells] }];
                recs.extend((0..latency_per_s).map(|k| Record::Latency { switch: origin as u8, end_s: sec, ports: vec![row((sec as usize * latency_per_s + k) as u32); 4] }));
                let mut payload = (origin + 100).to_le_bytes().to_vec();
                payload.extend_from_slice(&(sec as u32).to_le_bytes());
                payload.extend(recs.iter().flat_map(Record::encode));
                let mut out = Vec::new();
                logger.on_report(&payload, 0, &mut out);
                keep(out);
            }
        }
        let mut t = LATENCY_FLUSH_NS - TICK_NS;
        while t < RUN_NS {
            keep(logger.on_timer(timer(t, vec![], vec![])));
            t += TICK_NS;
        }
        (logger, writes)
    }

    #[test]
    #[cfg(feature = "links")]
    #[cfg(not(feature = "run3"))]
    fn latency_goes_in_last_even_windows_first_and_fills_what_is_left() {
        let (logger, writes) = run_logger(1, 4);
        let recs = Record::decode(&writes.concat());
        let first_latency = recs.iter().position(|r| matches!(r, Record::Latency { .. })).unwrap();
        assert!(recs[first_latency..].iter().all(|r| matches!(r, Record::Latency { .. })), "latency is last");
        let ends: Vec<u16> = recs[first_latency..].iter().map(|r| { if let Record::Latency { end_s, .. } = r { *end_s } else { 0
                } }).collect();
        let first_odd = ends.iter().position(|e| e % 2 == 1).unwrap_or(ends.len());
        assert!(ends[..first_odd].iter().all(|e| e % 2 == 0) && ends[first_odd..].iter().all(|e| e % 2 == 1), "{ends:?}");
        // Small enough to all fit: every window of every switch is there.
        assert_eq!(ends.len(), 39 * 15);
        assert!(logger.held_latency.is_empty());
    }

    #[test]
    #[cfg(feature = "links")]
    fn when_latency_does_not_fit_it_is_cut_evenly_and_nothing_passes_the_limit() {
        // ~40 KB of TRAFFIC, then far more LATENCY than the rest of the log.
        let (logger, writes) = run_logger(6, 7);
        let total: usize = writes.iter().map(Vec::len).sum();
        assert!(total <= LOG_LIMIT_BYTES && total == logger.logged, "{total}");
        let recs = Record::decode(&writes.concat());
        assert_eq!(recs.iter().filter(|r| matches!(r, Record::Traffic { .. })).count(), 39 * 15, "no TRAFFIC lost to LATENCY");
        let ends: Vec<u16> = recs.iter().filter_map(|r| { if let Record::Latency { end_s, .. } = r { Some(*end_s) } else { None
                } }).collect();
        // It ran out during the even windows: no odd one, and the even ones cover the whole run.
        assert!(!ends.is_empty() && ends.iter().all(|e| e % 2 == 0), "{ends:?}");
        assert!(LOG_LIMIT_BYTES - total >= LATENCY_RESERVE_BYTES - 100, "the reserve is kept: {total}");
    }

    #[test]
    fn a_flush_timer_writes_at_most_latency_flush_records_however_small_they_are() {
        let mut logger = OurLogger::new(LOGGER, vec![0, 1], &[]).0;
        let row = PortLatency { port: 1, neighbour: 2, count: 10, p1: 500, p50: 550, p99: 900 };
        // Unchanged windows: after each switch's first, a 5 B delta each.
        logger.held_latency = (1..=39u16).flat_map(|end_s| { (0..15u8).map(move |switch| Record::Latency { switch, end_s, ports: vec![row; 4] })
            }).collect();
        let out = logger.on_timer(timer(LATENCY_FLUSH_NS, vec![], vec![]));
        let latency = out.iter().filter(|a| matches!(a, Action::LogWrite { bytes } if [TAG_LATENCY_SHORT, TAG_LATENCY_DELTA].contains(&bytes[0]))).count();
        assert_eq!(latency, LATENCY_FLUSH_RECORDS);
    }

    #[test]
    fn latency_is_written_short_and_old_latency_still_reads() {
        let row = PortLatency { port: 3, neighbour: 9, count: 300, p1: 555, p50: 1_009, p99: 900_000 };
        let b = Record::Latency { switch: 2, end_s: 7, ports: vec![row] }.encode();
        assert_eq!((b[0], b.len()), (TAG_LATENCY_SHORT, 5 + 9));
        // Delays in 10 us, rounded down; count and p99 saturate.
        let short = PortLatency { port: 3, neighbour: 9, count: 255, p1: 550, p50: 1_000, p99: u16::MAX as u32 * 10 };
        assert_eq!(Record::decode(&b), [Record::Latency { switch: 2, end_s: 7, ports: vec![short] }]);
        // A log written before: tag 5, 17 B a port.
        let mut old = vec![TAG_LATENCY, 2, 7, 0, 1, 3, 0, 9, 44, 1];
        for v in [555u32, 1_009, 4_200] {
            old.extend_from_slice(&v.to_le_bytes());
        }
        let was = PortLatency { port: 3, neighbour: 9, count: 300, p1: 555, p50: 1_009, p99: 4_200 };
        assert_eq!(Record::decode(&old), [Record::Latency { switch: 2, end_s: 7, ports: vec![was] }]);
    }

    #[test]
    fn traffic_links_and_min_ttl_are_written_short_and_old_ones_still_read() {
        let traffic = Record::Traffic { switch: 7, sec: 38, cells: vec![Cell { cust: 33, class: 1 | EGRESS_BIT, pkts: 1_250, bytes: 1_250_000 }] };
        let links = Record::Links { switch: 7, sec: 38, ports: vec![(3, 1_250_000)] };
        let min_ttl = Record::MinTtl { switch: 7, end_s: 38, ports: vec![(APP_PORT, 63)] };
        let short: Vec<(u8, usize)> = [&traffic, &links, &min_ttl].map(|r| r.encode()).iter().map(|b| (b[0], b.len())).collect();
        assert_eq!(short, [(TAG_TRAFFIC_SHORT, 5 + 7), (TAG_LINKS_SHORT, 5 + 4), (TAG_MIN_TTL_SHORT, 5 + 2)]);
        let log: Vec<u8> = [&traffic, &links, &min_ttl].iter().flat_map(|r| r.encode()).collect();
        assert_eq!(Record::decode(&log), [traffic.clone(), links.clone(), min_ttl.clone()]);
        // A log written before: 8 B a cell, 6 B a link port, 3 B a TTL port.
        let mut old = vec![TAG_TRAFFIC, 7, 38, 0, 1, 33, 1 | EGRESS_BIT];
        old.extend_from_slice(&1_250u16.to_le_bytes());
        old.extend_from_slice(&1_250_000u32.to_le_bytes());
        old.extend_from_slice(&[TAG_LINKS, 7, 38, 0, 1, 3, 0]);
        old.extend_from_slice(&1_250_000u32.to_le_bytes());
        old.extend_from_slice(&[TAG_MIN_TTL, 7, 38, 0, 1, APP_PORT as u8, 0, 63]);
        assert_eq!(Record::decode(&old), [traffic, links, min_ttl]);
    }

    #[test]
    fn short_byte_counts_and_ports_saturate_rather_than_wrap() {
        let max = (1 << 24) - 1;
        let traffic = Record::Traffic { switch: 1, sec: 2, cells: vec![Cell { cust: 1, class: 1, pkts: 9, bytes: u32::MAX }] };
        let links = Record::Links { switch: 1, sec: 2, ports: vec![(300, 20_000_000)] };
        let min_ttl = Record::MinTtl { switch: 1, end_s: 2, ports: vec![(300, 5)] };
        let log: Vec<u8> = [traffic, links, min_ttl].iter().flat_map(Record::encode).collect();
        assert_eq!(
            Record::decode(&log),
            [
                Record::Traffic { switch: 1, sec: 2, cells: vec![Cell { cust: 1, class: 1, pkts: 9, bytes: max }] },
                Record::Links { switch: 1, sec: 2, ports: vec![(255, max)] },
                Record::MinTtl { switch: 1, end_s: 2, ports: vec![(255, 5)] },
            ]
        );
    }

    #[test]
    fn the_logging_switch_never_writes_past_the_limit_and_keeps_what_still_fits() {
        let mut logger = OurLogger::new(LOGGER, vec![0, 1], &[]).0;
        let big = Record::Pairs { switch: 3, sec: 1, pairs: vec![(1, 2); 100] };
        let small = Record::Link { silent: true, switch: 1, neighbour: 2, port: 1, at_ms: 17_100 };
        let mut out = Vec::new();
        while logger.logged + big.encode().len() + if bursts::ENABLED { bursts::LOG_BUDGET } else { 0 } <= LOG_LIMIT_BYTES {
            logger.log(&big, &mut out);
        }
        // The big one no longer fits; the small one still does, once room allows.
        logger.log(&big, &mut out);
        logger.log(&small, &mut out);
        let written: usize = out.iter().map(|a| { if let Action::LogWrite { bytes } = a { bytes.len() } else { 0
                } }).sum();
        assert!(written <= LOG_LIMIT_BYTES, "{written}");
        assert_eq!(written, logger.logged);
        let fits_small = LOG_LIMIT_BYTES - (written - small.encode().len()) >= small.encode().len();
        assert!(fits_small && matches!(out.last(), Some(Action::LogWrite { bytes }) if *bytes == small.encode()));
    }

    #[test]
    fn a_record_the_cap_refuses_is_never_what_later_deltas_build_on() {
        let mut logger = OurLogger::new(LOGGER, vec![0, 1], &[]).0;
        // Isolate the latency cap from the separate burst reservation.
        logger.burst_collector.finished = true;
        let flat = |port: u16, d: u32| PortLatency { port, neighbour: 4, count: 10, p1: d, p50: d, p99: d };
        let latency = |end_s: u16, a: u32, b: u32| Record::Latency { switch: 3, end_s, ports: vec![flat(0, a), flat(1, b), flat(2, 300)] };
        // Built on `refused`, `later` would differ in row 0 only and read back as `first`.
        let (first, refused, later) = (latency(1, 1_000, 2_000), latency(2, 1_110, 2_220), latency(3, 1_000, 2_220));
        let mut out = Vec::new();
        logger.write(&first, &mut out);
        // Room for a one-row delta (9 B), not a two-row one (13 B).
        logger.logged = LOG_LIMIT_BYTES - 10;
        logger.write(&refused, &mut out);
        logger.write(&later, &mut out);
        let log: Vec<u8> = out.into_iter().filter_map(|a| { if let Action::LogWrite { bytes } = a { Some(bytes) } else { None
                } }).flatten().collect();
        assert_eq!(Record::decode(&log), [first, later]);
    }

    #[test]
    fn the_logging_switch_writes_a_reports_records_one_at_a_time() {
        let mut logger = OurLogger::new(LOGGER, vec![0, 1], &[]).0;
        let recs = every_kind();
        let mut payload = 3u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&1u32.to_le_bytes());
        payload.extend(recs.iter().flat_map(Record::encode));
        let mut out = Vec::new();
        logger.on_report(&payload, 0, &mut out);
        let writes: Vec<Vec<u8>> = out.iter().filter_map(|a| { if let Action::LogWrite { bytes } = a { Some(bytes.clone()) } else { None
                } }).collect();
        // LATENCY is held back to go in last; everything else is written now.
        let (held, now): (Vec<&Record>, Vec<&Record>) = recs.iter().partition(|r| matches!(r, Record::Latency { .. }));
        assert_eq!(writes, now.iter().map(|r| r.encode()).collect::<Vec<_>>());
        assert_eq!(logger.held_latency.iter().collect::<Vec<_>>(), held);
        // The same report by another way is not written twice.
        let mut again = Vec::new();
        logger.on_report(&payload, 1, &mut again);
        assert!(again.is_empty(), "{again:?}");
    }

    #[test]
    fn reports_log_immediately_across_gaps_and_deduplicate_late_copies() {
        let mut logger = OurLogger::new(LOGGER, vec![0, 1], &[]).0;
        let report = |origin: u32, seq: u32| {
            let r = Record::Traffic { switch: origin as u8, sec: seq as u16, cells: vec![] };
            let mut p = origin.to_le_bytes().to_vec();
            p.extend_from_slice(&seq.to_le_bytes());
            p.extend(r.encode());
            p
        };
        let mut out = Vec::new();
        logger.on_report(&report(100, 3), 0, &mut out);
        logger.on_report(&report(100, 2), 0, &mut out);
        logger.on_report(&report(100, 2), 1, &mut out);
        assert_eq!(out.len(), 2); // No wait for report 1; duplicate 2 is ignored.
        logger.on_report(&report(101, 1), 0, &mut out);
        assert_eq!(out.len(), 3);
        logger.on_report(&report(100, 1), 0, &mut out);
        let written: Vec<Record> = out.iter().flat_map(|a| match a {
            Action::LogWrite { bytes } => Record::decode(bytes),
            _ => vec![],
        }).collect();
        let expected: Vec<Record> = [(100, 3), (100, 2), (101, 1), (100, 1)]
            .into_iter().map(|(switch, sec)| Record::Traffic { switch, sec, cells: vec![] }).collect();
        assert_eq!(written, expected);
        out.clear();
        logger.on_report(&report(100, 1), 1, &mut out);
        logger.on_report(&report(100, 3), 1, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn a_second_without_drops_has_no_drops_record() {
        let mut me = reporter();
        let sent = sent_at(&mut me, SECOND_NS, counters([0, 0]), vec![]);
        assert!(!sent.iter().any(|r| matches!(r, Record::Drops { .. })), "{sent:?}");
    }

    #[test]
    #[cfg(not(feature = "run3"))]
    fn a_seconds_records_go_out_in_one_report() {
        let mut me = reporter();
        let drops = vec![PortDrops { port: 1, dropped: 1, policy: 0, queues: vec![1, 0] }];
        let out = me.on_timer(timer(SECOND_NS, counters([800, 0]), drops));
        let kinds: Vec<Vec<u8>> = reports(&out).iter().map(|rs| rs.iter().map(|r| r.encode()[0]).collect()).collect();
        let expected: Vec<u8> = [if DELTA_CUSTOMERS { 30 } else { TAG_TRAFFIC_SHORT }, TAG_DROPS].into_iter().chain(cfg!(feature = "links").then_some(TAG_LINKS_SHORT)).collect();
        assert_eq!(kinds, vec![expected]);
    }

    #[test]
    #[cfg(not(feature = "run3"))]
    fn a_report_never_outgrows_the_largest_record() {
        let mut me = reporter();
        me.new_pairs = (0..250).map(|k| (0x0a00_0001, 0x0b00_0000 + k)).collect();
        let mut out = me.on_timer(timer(SECOND_NS, counters([0, 0]), vec![]));
        assert!(!me.pending_reports.is_empty(), "large batch must spill to later callbacks");
        out.extend(me.on_timer(timer(SECOND_NS + TICK_NS, counters([0, 0]), vec![])));
        let payloads: Vec<usize> = out
            .iter()
            .filter_map(|a| match a {
                Action::InjectPacket { port, payload, .. } if port.0 == SWITCH_PORTS[0] => { Some(payload.len() - 8)
                }
                _ => None,
            })
            .collect();
        assert!(payloads.len() > 1 && payloads.iter().all(|&n| n <= BUNDLE_BYTES), "{payloads:?}");
        let pairs: usize = reports(&out).concat().iter().map(|r| { if let Record::Pairs { pairs, .. } = r { pairs.len() } else { 0
                } }).sum();
        assert_eq!(pairs, 250);
    }

    #[test]
    fn every_record_survives_the_log() {
        let recs = every_kind();
        let log: Vec<u8> = recs.iter().flat_map(Record::encode).collect();
        assert_eq!(Record::decode(&log), recs);
    }

    #[test]
    fn a_cut_log_keeps_its_whole_records() {
        let recs = every_kind();
        let log: Vec<u8> = recs.iter().flat_map(Record::encode).collect();
        assert_eq!(Record::decode(&log[..log.len() - 1]), recs[..recs.len() - 1]);
        assert_eq!(Record::decode(&[]), []);
        assert_eq!(Record::decode(&[TAG_TRAFFIC, 1, 0]), []);
    }

    #[test]
    fn bytes_read_are_what_the_log_held_not_what_its_records_re_encode_to() {
        let mut old = vec![TAG_TRAFFIC, 7, 38, 0, 1, 33, 1];
        old.extend_from_slice(&1_250u16.to_le_bytes());
        old.extend_from_slice(&1_250_000u32.to_le_bytes());
        let (records, bytes_read) = Record::decode_with_bytes_read(&old);
        assert_eq!(bytes_read, old.len());
        assert!(records[0].encode().len() < old.len(), "an old TRAFFIC re-encodes shorter");
    }

    #[test]
    fn bytes_read_stop_at_the_last_whole_record() {
        let recs = every_kind();
        let log: Vec<u8> = recs.iter().flat_map(Record::encode).collect();
        let last_len = recs.last().unwrap().encode().len();
        assert_eq!(Record::decode_with_bytes_read(&log).1, log.len());
        assert_eq!(Record::decode_with_bytes_read(&log[..log.len() - 1]).1, log.len() - last_len);
        assert_eq!(Record::decode_with_bytes_read(&[TAG_TRAFFIC, 1, 0]).1, 0);
    }

    /// `n` contract ranges, 10.0.k.0/24.
    fn contract(n: usize) -> Vec<Customer> {
        (0..n as u32).map(|k| Customer { prefix_addr: 0x0a00_0000 + (k << 8), prefix_len: 24, cca: Cca::Withheld, ask_bps: None }).collect()
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn the_truth_build_logs_the_whole_contract_and_counts_and_routes_all_sixty_three() {
        let ranges: Vec<(u32, u8)> = contract(63).iter().map(|c| (c.prefix_addr, c.prefix_len)).collect();
        let (me, setup) = OurLogger::new(3, vec![0, 100], &contract(63));
        assert_eq!(me.customers, ranges);
        let tables = setup.into_wire().tables;
        let entries: Vec<u64> = tables.iter().find(|t| t.id.0 == T_CUST).unwrap().initial_entries.iter().map(|e| e.key).collect();
        assert_eq!(entries, ranges.iter().map(|r| r.0 as u64).collect::<Vec<_>>());
    }

    #[test]
    #[cfg(feature = "routes")]
    fn the_logger_writes_the_whole_contract_first() {
        let mut me = OurLogger::new(LOGGER, vec![0, 100], &contract(63)).0;
        let actions: Vec<Action> = (0..2).flat_map(|t| me.on_timer(timer(t * TICK_NS, vec![], vec![]))).collect();
        let written: Vec<Record> = actions.iter().filter_map(|a| { if let Action::LogWrite { bytes } = a { Some(Record::decode(bytes)) } else { None
                } }).flatten().collect();
        assert!(matches!(&written[..], [Record::Customers(rows)] if rows.len() == 63), "{written:?}");
    }

    /// The TinyVM rules (`validate` in src/tinyvm.rs), which the simulator
    /// does not check at load: each stage within its declared ALU and
    /// memory budgets, on one memory resource, in 64 instructions, with
    /// every branch forward; at most 8 stages.
    #[test]
    fn the_program_keeps_the_tinyvm_rules() {
        use wire::InstrW as I;
        let stages = OurLogger::new(1, vec![0, 1, 100, 101], &contract(3)).1
            .into_wire().program.stages;
        assert!(stages.len() <= 8, "{} stages", stages.len());
        for (s, stage) in stages.iter().enumerate() {
            let alu = stage
                .instrs
                .iter()
                .filter(|i| { matches!(i, I::Add { .. } | I::Sub { .. } | I::And { .. } | I::Or { .. } | I::Xor { .. } | I::Eq { .. } | I::Lt { .. } | I::Const { .. })
                })
                .count();
            let memory: Vec<(u8, u32)> = stage
                .instrs
                .iter()
                .filter_map(|i| match i {
                    I::TableLookup { table_id, .. } => Some((0, table_id.0)),
                    I::RegisterRead { array, .. } | I::RegisterWrite { array, .. } => { Some((1, array.0))
                    }
                    I::CounterAdd { counter, .. } => Some((2, counter.0)),
                    _ => None,
                })
                .collect();
            let resources: HashSet<&(u8, u32)> = memory.iter().collect();
            assert!(alu <= stage.max_alu_ops as usize, "stage {s}: {alu} ALU ops, {} declared", stage.max_alu_ops);
            assert!(memory.len() <= stage.max_memory_accesses as usize, "stage {s}: {} memory ops, {} declared", memory.len(), stage.max_memory_accesses);
            assert!(resources.len() <= 1, "stage {s} touches {resources:?}");
            assert!(stage.instrs.len() <= 64, "stage {s}: {} instructions", stage.instrs.len());
            for (at, i) in stage.instrs.iter().enumerate() {
                if let I::BranchIf { target, .. } = i {
                    assert!(*target as usize > at && (*target as usize) < stage.instrs.len(), "stage {s}: branch at {at} to {target}");
                }
            }
        }
    }

    #[test]
    #[cfg(all(not(feature = "routes"),not(feature = "run3")))]
    fn claim_builds_keep_fifteen_customers_so_their_logs_keep_their_size() {
        assert_eq!(counted_ranges(&contract(40)).len(), 15);
    }

    #[test]
    fn precompiled_programs_match_runtime_contract_sizes() {
        let offsets:[u32;257]=include!(concat!(env!("OUT_DIR"),"/program_offsets.rs"));
        let data=include_bytes!(concat!(env!("OUT_DIR"),"/programs.bin"));
        for count in [0,1,32,63] {
            let (me,setup)=OurLogger::new(3,vec![0,1,100,101],&contract(count));
            let n=me.customers.len();
            let actual=switch_program_sdk::__export::postcard::to_allocvec(&setup.into_wire().program).unwrap();
            assert_eq!(actual,&data[offsets[n] as usize..offsets[n+1] as usize]);
        }
    }

    #[test]
    #[cfg(not(feature = "run3"))]
    fn the_program_assembles_and_fits_a_timer() {
        // Stress up to 63 customers and 16 host ports in truth builds. Array sizes
        // depend on the actual contract, not the byte ID space (255).
        let host_ports = 16;
        let ports: Vec<_> = SWITCH_PORTS.into_iter().chain((0..host_ports).map(|h| APP_PORT + h)).collect();
        for tested_customers in if DELTA_CUSTOMERS { vec![39, 55, 63] } else { vec![MAX_CUSTOMERS] } {
        let (me, setup) = OurLogger::new(1, ports.clone(), &contract(tested_customers));
        assert_eq!(me.customers.len(), tested_customers);
        let setup = setup.into_wire();
        assert_eq!(setup.program.stages.len(), 6 + cfg!(feature = "links") as usize + cfg!(feature = "routes") as usize + (DELTA_CUSTOMERS && !cfg!(feature = "links")) as usize + 2 * ladder::ENABLED as usize);
        assert!(setup.program.stages.len() <= 8);
        // A timer carries every counter; at its fullest it must fit in 4096
        // bytes. In a 40 s run on 10 Mbit/s links no packet counter passes
        // 2^21 (40-byte acks back to back are 1.25 M) and no byte counter
        // 2^28 (50 MB), so a slot is at most 3 or 4 bytes on the wire, and
        // an unused one 1. A new pair is counted once per R_SEEN slot, so a
        // new-connection slot stays under 4096 (2 bytes).
        //
        // Model 80 active traffic slots (the rest serialize as zero). On
        // worlds/truth-like/run1.toml at load 1.5 the busiest switch (S7)
        // ends the run with 28 route slots in use: allow over twice that,
        // and every TTL on two of the five port classes.
        let (pkts, bytes, pairs) = ((1 << 21) - 1, (1 << 28) - 1, SEEN_MASK as u64);
        let (hot_traffic, hot_route, hot_ttl) = (80, 64, 2 * (TTL_CAP + 1));
        let array = |id, n: u32, hot: u32, v| CounterSnapshot {
            id: wire::CounterArrayIdW(id),
            values: (0..n).map(|i| if i < hot { v } else { 0 }).collect(),
        };
        let key_start = me.byte_slots() + if bursts::ENABLED {me.blocks} else {0};
        let byte_values = (0..key_start + if DELTA_CUSTOMERS {addressed::unknown_slots(me.blocks)} else {0}).map(|i| { if DELTA_CUSTOMERS && i >= key_start { if addressed::usable_unknown_slot(i-key_start) {(u32::MAX as u64)*16+12} else {0} } else if i < hot_traffic || (bursts::ENABLED && i >= me.byte_slots() && i < me.byte_slots() + host_ports as u32) { bytes } else if i >= me.slots() && i < me.slots() + 16 { pairs } else if size_quintiles::ENABLED && i >= me.slots() + me.blocks && i < me.byte_slots() { size_quintiles::epoch_base(0) + 65535 } else { 0 } }).collect();
        let mut packet_array = array(C_PKTS, me.slots() + if bursts::ENABLED {me.blocks} else {0}, hot_traffic, pkts);
        if bursts::ENABLED {
            for value in packet_array.values.iter_mut().skip(me.slots() as usize).take(host_ports as usize) { *value = pkts; }
        }
        let mut full = vec![packet_array, CounterSnapshot { id: wire::CounterArrayIdW(C_BYTES), values: byte_values }];
        if cfg!(feature = "links") {
            full.push(array(C_LINK, if bursts::ENABLED {bursts::LINK_COUNTERS} else {LINK_SLOTS}, LINK_SLOTS + if bursts::ENABLED {8} else {0}, bytes));
        }
        if cfg!(feature = "routes") {
            full.push(array(C_ROUTE, me.blocks * ROUTE_BLOCK, hot_route, pkts));
        }
        if cfg!(feature = "ttl") && !low_ttl::ENABLED {
            full.push(array(C_TTL, TTL_SLOTS, hot_ttl, pkts));
        }
        if ladder::ENABLED {
            full.push(array(ladder::COUNTER, ladder::SLOTS as u32, ladder::SLOTS as u32, pkts));
        }
        if DELTA_CUSTOMERS && cfg!(feature="links") {
            let i=full.iter().position(|c|c.id.0==C_LINK).unwrap();
            let mut links=full.remove(i).values;
            let route=full.iter_mut().find(|c|c.id.0==C_ROUTE).unwrap();
            links.append(&mut route.values);route.values=links;
        }
        for declaration in &setup.counters {
            assert_eq!(full.iter().find(|c|c.id==declaration.id).unwrap().values.len(), declaration.size as usize);
        }
        // Every port drops in both queues, up to the packet-count bound.
        // This is a sparse workload envelope, not a bound for arbitrary load.
        let most = pkts as u32;
        let port_drops = me.local_ports.iter().map(|&port| PortDrops { port, dropped: most, policy: most, queues: vec![most, most] }).collect();
        let event = TimerEvent { now_ns: RUN_NS, port_drops, counters: full };
        let size = switch_program_sdk::__export::postcard::to_allocvec(&event).unwrap().len();
        println!("{tested_customers} customers: timer {size} B, headroom {} B", 4096i64 - size as i64);
        assert!(size <= 4096, "{tested_customers} customers: {size} B ({} B over the callback input limit)", size.saturating_sub(4096));
            if DELTA_CUSTOMERS {
                for c in &event.counters {
                    let encoded = switch_program_sdk::__export::postcard::to_allocvec(c)
                        .unwrap()
                        .len();
                    println!(
                        "  counter {}: {} cells, {encoded} B",
                        c.id.0,
                        c.values.len()
                    );
                }
                // Auditable additive baseline, not an executable integrated program:
                // 350 destinations, zero dedicated pair/source volume slots, 16x4
                // generation buckets, 20 interface transport/high-TTL observations,
                // 16 app-port sequence observations, and eight link receive counts.
                let mut combined = event.clone();
                let mut discovery = vec![u64::from(u16::MAX) << 3];
                for _ in 0..16 {
                    discovery.push((u64::from(u16::MAX) << 3) | 4);
                    for _ in 0..4 {
                        discovery.extend([u64::MAX, 3]);
                    }
                }
                discovery.extend([pkts, pkts, bytes]); // full attempts, unknown volume
                let discovery_bytes =
                    switch_program_sdk::__export::postcard::to_allocvec(&discovery)
                        .unwrap()
                        .len();
                for _ in 0..350 {
                    discovery.extend([pkts, bytes]);
                }
                let destination_bytes = 350
                    * (switch_program_sdk::__export::postcard::to_allocvec(&pkts)
                        .unwrap()
                        .len()
                        + switch_program_sdk::__export::postcard::to_allocvec(&bytes)
                            .unwrap()
                            .len());
                discovery.extend(std::iter::repeat_n(pkts, 20 * 4 + 16 * 2 + 8));
                combined.counters.push(CounterSnapshot {
                    id: wire::CounterArrayIdW(7),
                    values: discovery,
                });
                let combined_size = switch_program_sdk::__export::postcard::to_allocvec(&combined)
                    .unwrap()
                    .len();
                println!(
                    "  RUN3 additive baseline: discovery {discovery_bytes} B, destination values {destination_bytes} B, observations {} B, combined {combined_size} B ({} over)",
                    (20 * 4 + 16 * 2 + 8) * 3,
                    combined_size - 4096
                );
            }
        }
    }

    #[test]
    fn percentiles_are_nearest_rank() {
        let d: Vec<u32> = (1..=100).collect();
        assert_eq!((percentile(&d, 1), percentile(&d, 50), percentile(&d, 99)), (1, 50, 99));
        assert_eq!(percentile(&[7], 99), 7);
        assert_eq!(percentile(&[], 50), 0);
    }
    /// Every record `me` sends out of port 0 by each timer from tick `from`
    /// to tick `to`, with `hear(tick)` the ports it heard a keepalive on
    /// just before that tick.
    #[cfg(feature = "linkfail")]
    fn linkfail_ticks(me: &mut OurLogger, from: u64, to: u64, hear: impl Fn(u64) -> Vec<(u16, u32)>) -> Vec<(u64, Vec<Record>)> {
        (from..=to)
            .map(|t| {
                for (port, neighbour) in hear(t) {
                    me.heard.insert(port, (neighbour, t * TICK_NS - 1));
                }
                (t, sent_at(me, t * TICK_NS, counters([0, 0]), vec![]))
            })
            .collect()
    }

    #[cfg(feature = "linkfail")]
    fn link_records(sent: &[(u64, Vec<Record>)]) -> Vec<Record> {
        sent.iter().flat_map(|(_, r)| r.clone()).collect()
    }

    #[test]
    #[cfg(feature = "linkfail")]
    fn linkfail_logs_at_s1() {
        assert_eq!(LOGGER, 1);
    }

    #[test]
    #[cfg(feature = "linkfail")]
    fn linkfail_a_switch_off_the_watched_links_sends_nothing() {
        // S3 hears S2 and S4 for a second, then neither: SILENT on both,
        // but neither link is watched.
        let mut me = reporter();
        let sent = linkfail_ticks(&mut me, 1, 60, |t| { if t <= 10 { vec![(0, 2), (1, 4)] } else { vec![]
            } });
        assert_eq!(link_records(&sent), vec![]);
    }

    #[test]
    #[cfg(feature = "linkfail")]
    fn linkfail_an_end_sends_only_its_watched_links_silent_and_heard() {
        // S0: port 0 toward S1 (watched), port 1 toward S5 (not). Both go
        // quiet at 1 s, and S1 is heard again at 3 s.
        let mut me = OurLogger::new(0, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        let sent = linkfail_ticks(&mut me, 1, 39, |t| match t {
            ..=10 => vec![(0, 1), (1, 5)],
            30.. => vec![(0, 1)],
            _ => vec![],
        });
        let mut got = link_records(&sent);
        got.dedup();
        let silent = Record::Link { silent: true, switch: 0, neighbour: 1, port: 0, at_ms: 999 };
        let heard = Record::Link { silent: false, switch: 0, neighbour: 1, port: 0, at_ms: 3_000 };
        assert!(got.iter().all(|r| *r == silent || *r == heard), "{got:?}");
        assert!(got.contains(&silent) && got.contains(&heard), "{got:?}");
    }

    #[test]
    #[cfg(feature = "linkfail")]
    fn linkfail_an_end_sends_its_records_again_every_restate() {
        // S11 loses S10 at 1 s and never hears it again: the SILENT goes
        // out when made, and again on every restate tick after.
        let mut me = OurLogger::new(11, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        let sent = linkfail_ticks(&mut me, 1, 100, |t| { if t <= 10 { vec![(1, 10)] } else { vec![] } });
        let ticks: Vec<u64> = sent.iter().filter(|(_, r)| !r.is_empty()).map(|(t, _)| *t).collect();
        let first = ticks[0];
        assert!(ticks[1..].iter().all(|t| t % LINKFAIL_RESTATE_TICKS == 0), "{ticks:?}");
        assert_eq!(ticks.len(), 1 + (first..=100).filter(|t| t % LINKFAIL_RESTATE_TICKS == 0 && *t > first).count(), "{ticks:?}");
        assert!(sent.iter().all(|(_, r)| r.iter().all(|r| matches!(r, Record::Link { silent: true, switch: 11, neighbour: 10, .. }))));
    }

    #[test]
    #[cfg(feature = "linkfail")]
    fn linkfail_an_end_sends_drops_toward_its_watched_link_only_every_second() {
        // S6: port 0 toward S1 (watched), port 1 toward S5 (not). Both
        // refuse customer packets every tick; port 0 also reports.
        let mut me = OurLogger::new(6, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        let sent: Vec<Record> = (1..=60)
            .flat_map(|t| {
                me.heard.insert(0, (1, t * TICK_NS - 1));
                me.heard.insert(1, (5, t * TICK_NS - 1));
                let drops = vec![
                    PortDrops { port: 0, dropped: 4, policy: 0, queues: vec![3, 1] },
                    PortDrops { port: 1, dropped: 7, policy: 0, queues: vec![7, 0] },
                ];
                sent_at(&mut me, t * TICK_NS, counters([0, 0]), drops)
            })
            .collect();
        let drops: Vec<&Record> = sent.iter().filter(|r| matches!(r, Record::Drops { .. })).collect();
        // One a second, restate ticks included, and only port 0's customer drops.
        assert_eq!(drops.len(), 6, "{sent:?}");
        for r in drops {
            let Record::Drops { switch: 6, ports, .. } = r else { panic!("{r:?}") };
            assert!(matches!(ports.as_slice(), [Dropped { port: 0, customer: 30 | 27, report: 10 | 9 }]), "{r:?}");
        }
        assert!(sent.iter().all(|r| matches!(r, Record::Drops { .. })), "nothing else: S6 heard S1 throughout");
    }

    #[test]
    #[cfg(feature = "linkfail")]
    fn linkfail_a_watched_end_without_customer_drops_sends_no_drops() {
        // S1 refuses only its own reports toward S6: no DROPS.
        let mut me = OurLogger::new(1, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        let sent: Vec<Record> = (1..=30)
            .flat_map(|t| {
                me.heard.insert(1, (6, t * TICK_NS - 1));
                sent_at(&mut me, t * TICK_NS, counters([0, 0]), vec![PortDrops { port: 1, dropped: 2, policy: 0, queues: vec![0, 2] }])
            })
            .collect();
        assert!(!sent.iter().any(|r| matches!(r, Record::Drops { .. })), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "linkfail")]
    fn linkfail_the_logging_switch_writes_each_link_record_once_and_no_customer_list() {
        let customer = Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None };
        let mut logger = OurLogger::new(LOGGER, vec![SWITCH_PORTS[0]], &[customer]).0;
        let mut out: Vec<Action> = (1..=3).flat_map(|t| logger.on_timer(timer(t * TICK_NS, counters([0, 0]), vec![]))).collect();
        assert!(!out.iter().any(|a| matches!(a, Action::LogWrite { .. })), "{out:?}");
        let silent = Record::Link { silent: true, switch: 10, neighbour: 11, port: 1, at_ms: 21_900 };
        let heard = Record::Link { silent: false, switch: 10, neighbour: 11, port: 1, at_ms: 30_102 };
        let report = |seq: u32, records: &[&Record]| {
            let mut p = 10u32.to_le_bytes().to_vec();
            p.extend_from_slice(&seq.to_le_bytes());
            records.iter().for_each(|r| p.extend(r.encode()));
            p
        };
        logger.on_report(&report(1, &[&silent]), 0, &mut out);
        logger.on_report(&report(2, &[&silent]), 0, &mut out);
        logger.on_report(&report(3, &[&silent, &heard]), 0, &mut out);
        let written: Vec<Vec<u8>> =
            out.iter().filter_map(|a| { if let Action::LogWrite { bytes, .. } = a { Some(bytes.clone()) } else { None
                } }).collect();
        assert_eq!(written, vec![silent.encode(), heard.encode()]);
    }

    /// Every record `me` sends over its first `secs` seconds of timers, with
    /// `drops` refused on each of ports 0 and 1 every timer.
    #[cfg(feature = "portstats")]
    fn portstats_sent_over(me: &mut OurLogger, secs: u64, drops: u32) -> Vec<Record> {
        let refused = || { (0..2).map(|port| PortDrops { port, dropped: drops, policy: 0, queues: vec![drops, 0] }).collect()
        };
        (1..=secs * 10).flat_map(|t| sent_at(me, t * TICK_NS, counters([t * 1_000, t * 500]), refused())).collect()
    }

    /// S7 with ports 0 (toward S2), 1 (toward S6) and a host port.
    #[cfg(feature = "portstats")]
    fn portstats_s7() -> OurLogger {
        let mut me = OurLogger::new(7, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        me.capacity_kbps = vec![10_000, 10_000, 1_000_000];
        me.heard.insert(SWITCH_PORTS[0], (2, 0));
        me.heard.insert(SWITCH_PORTS[1], (6, 0));
        me
    }

    #[test]
    #[cfg(feature = "portstats")]
    fn portstats_a_switch_off_the_watched_links_sends_nothing() {
        let mut me = reporter();
        assert_eq!(portstats_sent_over(&mut me, 3, 5), vec![]);
    }

    #[test]
    #[cfg(feature = "portstats")]
    fn portstats_s7_sends_its_port_toward_s6_only() {
        let mut me = portstats_s7();
        let sent = portstats_sent_over(&mut me, 3, 5);
        assert!(sent.contains(&Record::Links { switch: 7, sec: 1, ports: vec![(1, 5_000)] }), "{sent:?}");
        assert!(sent.contains(&Record::Drops { switch: 7, sec: 1, ports: vec![Dropped { port: 1, customer: 50, report: 0 }] }), "{sent:?}");
        assert!(sent.iter().any(|r| matches!(r, Record::Latency { switch: 7, ports, .. } if ports.iter().all(|p| p.port == 1 && p.neighbour == 6))), "{sent:?}");
        // CAPACITY whole: it may go out before a keepalive names the port.
        assert!(sent.contains(&Record::Capacity { switch: 7, ports: vec![(0, 10_000), (1, 10_000), (100, 1_000_000)] }), "{sent:?}");
        let other_port = |r: &Record| match r {
            Record::Links { ports, .. } => ports.iter().any(|&(p, _)| p != 1),
            Record::Drops { ports, .. } => ports.iter().any(|d| d.port != 1),
            Record::Latency { ports, .. } => ports.iter().any(|l| l.port != 1),
            _ => false,
        };
        assert!(!sent.iter().any(other_port), "{sent:?}");
        assert!(sent.iter().all(|r| matches!(r, Record::Links { .. } | Record::Drops { .. } | Record::Latency { .. } | Record::Capacity { .. })), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "portstats")]
    fn portstats_a_second_without_drops_on_the_watched_port_has_no_drops_record() {
        let mut me = portstats_s7();
        me.heard.insert(SWITCH_PORTS[1], (8, 0));
        me.heard.insert(SWITCH_PORTS[0], (6, 0));
        // Drops on port 1 only, which now faces S8.
        let refused = vec![PortDrops { port: 1, dropped: 9, policy: 0, queues: vec![9, 0] }];
        let sent: Vec<Record> = (1..=20).flat_map(|t| sent_at(&mut me, t * TICK_NS, counters([0, 0]), refused.clone())).collect();
        assert!(!sent.iter().any(|r| matches!(r, Record::Drops { .. })), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "portstats")]
    fn portstats_the_logger_is_s12_writes_no_customer_list_and_stops_at_24_kb() {
        assert_eq!(LOGGER, 12);
        assert_eq!(LOG_LIMIT_BYTES, 24 * 1024 - 1);
        let mut me = OurLogger::new(LOGGER, vec![SWITCH_PORTS[0]], &[Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None }]).0;
        let writes: Vec<Action> = (1..=3).flat_map(|t| me.on_timer(timer(t * TICK_NS, counters([0, 0]), vec![]))).collect();
        assert!(!writes.iter().any(|a| matches!(a, Action::LogWrite { .. })), "{writes:?}");
    }

    /// Every record `me` sends over its first `secs` seconds of timers,
    /// with nothing counted.
    #[cfg(feature = "traffic")]
    fn traffic_sent_over(me: &mut OurLogger, secs: u64) -> Vec<Record> {
        (1..=secs * 10).flat_map(|t| sent_at(me, t * TICK_NS, counters([0, 0]), vec![])).collect()
    }

    /// A switch with two switch ports and a host port, that knows its
    /// ports' speeds and hears a neighbour on port 0: everything it could
    /// report, it has.
    #[cfg(feature = "traffic")]
    fn traffic_switch(switch: u32) -> OurLogger {
        let mut me = OurLogger::new(switch, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        me.capacity_kbps = vec![10_000, 10_000, 1_000_000];
        me.heard.insert(SWITCH_PORTS[0], (TRAFFIC_LOGGER, 0));
        me
    }

    #[test]
    #[cfg(feature = "traffic")]
    fn traffic_s2_and_s8_send_only_traffic_every_second() {
        for switch in TRAFFIC_SWITCHES {
            let sent = traffic_sent_over(&mut traffic_switch(switch), 3);
            assert!(sent.iter().all(|r| matches!(r, Record::Traffic { .. })), "{sent:?}");
            let secs: Vec<u16> = sent.iter().filter_map(|r| { if let Record::Traffic { sec, .. } = r { Some(*sec) } else { None
                    } }).collect();
            assert_eq!(secs, [0, 1, 2], "S{switch}");
        }
    }

    #[test]
    #[cfg(feature = "traffic")]
    fn traffic_a_switch_off_s2_and_s8_sends_nothing() {
        for switch in [0, 1, 4, 7, 9, 13] {
            assert_eq!(traffic_sent_over(&mut traffic_switch(switch), 3), vec![], "S{switch}");
        }
    }

    #[test]
    #[cfg(feature = "traffic")]
    fn traffic_s2_counts_a_flood_by_class() {
        let mut me = traffic_switch(2);
        let mut c = counters([0, 0]);
        // 2,000 UDP packets of 64 B from no range: block 0, class 2.
        c.iter_mut().find(|c| c.id.0 == C_PKTS).unwrap().values[2] = 2_000;
        c.iter_mut().find(|c| c.id.0 == C_BYTES).unwrap().values[2] = 128_000;
        let sent = sent_at(&mut me, SECOND_NS, c, vec![]);
        let cells = vec![Cell { cust: 0, class: 2, pkts: 2_000, bytes: 128_000 }];
        assert_eq!(sent, [Record::Traffic { switch: 2, sec: 0, cells }]);
    }

    #[test]
    #[cfg(feature = "traffic")]
    fn traffic_s3_logs_with_login_pinned_first_and_sends_nothing() {
        let contract = [0x0a03_a400, 0x0a0b_5c00, 0x0a05_b200].map(|prefix_addr| Customer { prefix_addr, prefix_len: 24, cca: Cca::Withheld, ask_bps: None });
        let mut me = OurLogger::new(TRAFFIC_LOGGER, vec![SWITCH_PORTS[0]], &contract).0;
        me.capacity_kbps = vec![10_000];
        me.heard.insert(SWITCH_PORTS[0], (2, 0));
        let actions: Vec<Action> = (0..30).flat_map(|t| me.on_timer(timer(t * TICK_NS, counters([0, 0]), vec![]))).collect();
        assert!(matches!(actions[0], Action::NameLoggingSwitch), "{:?}", actions[0]);
        let written: Vec<Record> =
            actions.iter().filter_map(|a| { if let Action::LogWrite { bytes } = a { Some(Record::decode(bytes)) } else { None
                } }).flatten().collect();
        assert_eq!(written, [Record::Customers(vec![(0x0a0b_5c00, 24), (0x0a03_a400, 24), (0x0a05_b200, 24)])]);
        assert!(!actions.iter().any(|a| matches!(a, Action::InjectPacket { .. })), "{actions:?}");
    }

    #[test]
    #[cfg(feature = "traffic")]
    fn traffic_pins_login_even_past_fifteen_contract_ranges() {
        let contract: Vec<Customer> =
            (0..20).map(|k| Customer { prefix_addr: 0x0a00_0000 + (k << 8), prefix_len: 24, cca: Cca::Withheld, ask_bps: None }).collect();
        let ranges = counted_ranges(&contract);
        assert_eq!((ranges.len(), ranges[0], ranges[1]), (MAX_CUSTOMERS, TRAFFIC_PINNED[0], (0x0a00_0000, 24)));
    }
    #[test]
    fn link_timestamps_use_two_bytes_and_legacy_logs_still_decode() {
        for silent in [false, true] {
            for at_ms in [0, 40_000, 65_535, 65_536] {
                let record = Record::Link { silent, switch: 1, neighbour: 2, port: 300, at_ms };
                let encoded = record.encode();
                assert_eq!(encoded.len(), if at_ms <= 65_535 { 7 } else { 9 });
                assert_eq!(Record::decode(&encoded), [record.clone()]);
                for cut in 0..encoded.len() {
                    assert_eq!(Record::decode_with_consumed(&encoded[..cut]), (vec![], 0));
                }
                let mut old = vec![if silent { TAG_SILENT } else { TAG_HEARD }, 1, 2];
                old.extend_from_slice(&300u16.to_le_bytes());
                old.extend_from_slice(&at_ms.to_le_bytes());
                let mixed = [old, encoded].concat();
                assert_eq!(Record::decode_with_consumed(&mixed), (vec![record.clone(), record], mixed.len()));
            }
        }
    }

    #[test]
    fn customer_delta_ids_are_full_bytes_on_reports_and_in_the_log() {
        let record = Record::CustomerDelta { switch: 7, sec: 1, cells: vec![
            Cell { cust: 0, class: 1, pkts: 2, bytes: 2000 },
            Cell { cust: 64, class: CLASS_ACK, pkts: 2, bytes: 80 },
            Cell { cust: 255, class: 1 | EGRESS_BIT, pkts: 2, bytes: 2000 },
        ] };
        let encoded = record.encode();
        assert_eq!(encoded.len(), 5 + 7 * 3);
        assert_eq!([encoded[5], encoded[12], encoded[19]], [0, 64, 255]);
        assert_eq!(Record::decode(&encoded), [record.clone()]);
        let mut logger = OurLogger::new(LOGGER, vec![], &[]).0;
        let mut actions = vec![];
        logger.write(&record, &mut actions);
        assert!(matches!(&actions[0], Action::LogWrite { bytes } if bytes == &encoded));
        for cut in 0..encoded.len() {
            assert_eq!(Record::decode_with_consumed(&encoded[..cut]), (vec![], 0));
        }
        assert_eq!(Record::decode_with_consumed(&encoded).1, encoded.len());
    }

    #[test]
    #[cfg(feature = "routes")]
    #[cfg(not(feature = "run3"))]
    fn the_customer_map_and_lookup_ids_agree_above_sixty_three() {
        let (me, setup) = OurLogger::new(3, vec![0, 100], &contract(70));
        assert_eq!(me.customers.len(), 70);
        assert_eq!(me.blocks, 71);
        let wire = setup.into_wire();
        let table = wire.tables.iter().find(|t| t.id.0 == T_CUST).unwrap();
        for (i, entry) in table.initial_entries.iter().enumerate() {
            assert_eq!(entry.key, me.customers[i].0 as u64);
            assert!(matches!(entry.action, wire::TableActionW::SetMeta { value, .. } if value == i as u64 + 1));
        }
    }

    #[test]
    #[cfg(feature = "login")]
    fn login_only_s8_writes_local_traffic_under_claim_cap() {
        assert_eq!(LOGGER, 8);
        assert!(NO_PAIRS);
        assert_eq!(LOG_LIMIT_BYTES, 24575);
        for sw in 0..15 {
            let mut me = OurLogger::new(sw, vec![SWITCH_PORTS[0], APP_PORT], &[Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None }]).0;
            assert!(me.address_dictionary.is_empty());
            let mut records = Vec::new();
            for t in 0..=30 {
                let cs = counters_for(&me, [0,0]);
                let actions = me.on_timer(timer(t*TICK_NS, cs, vec![]));
                records.extend(reports(&actions).concat());
                for a in actions {
                    if let Action::LogWrite { bytes } = a { records.extend(Record::decode(&bytes)); }
                }
            }
            if sw == 8 {
                assert!(records.iter().any(|r| matches!(r, Record::LocalTraffic { .. })));
                assert!(records.iter().all(|r| matches!(r, Record::LocalTraffic { .. } | Record::AddressMap { .. })));
            } else { assert!(records.is_empty(), "S{sw}: {records:?}"); }
        }
    }

    #[test]
    #[cfg(feature = "login")]
    fn login_first_known_endpoint_is_decodable_without_customer_header() {
        let customer = Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None };
        let mut me = OurLogger::new(8, vec![APP_PORT], &[customer]).0;
        let mut actions = Vec::new();
        me.log(&Record::AddressTraffic { switch: 8, sec: 0, cells: vec![addressed::AddressCell {
            addr: 0x0a00_0000, prefix: 24, class: 1, pkts: 1, bytes: 100,
        }] }, &mut actions);
        let bytes: Vec<u8> = actions.into_iter().flat_map(|a| match a {
            Action::LogWrite { bytes } => bytes, _ => vec![],
        }).collect();
        let records = resolve::by_customer(Record::decode(&bytes)).unwrap();
        assert!(records.iter().any(|r| matches!(r, Record::Traffic { cells, .. } if cells.iter().any(|c| c.cust == 1 && c.pkts == 1))));
    }

    #[test]
    #[cfg(feature = "delay1314")]
    fn delay1314_s14_logs_and_only_s13_and_s14_send() {
        assert_eq!(LOGGER, 14);
        assert_eq!(DELAY_SWITCHES, [13, 14]);
        assert_eq!(LOG_LIMIT_BYTES, 24 * 1024 - 1);
        // S1 and S2 too: egg 24's ends are not this build's.
        for off in [1, 2, 3, 7, 8, 9, 12] {
            let mut me = OurLogger::new(off, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
            me.capacity_kbps = vec![10_000, 10_000, 1_000_000];
            me.heard.insert(SWITCH_PORTS[0], (off + 1, 0));
            assert_eq!(sent_over(&mut me, 3), vec![], "S{off}");
        }
    }

    #[test]
    #[cfg(feature = "delay1314")]
    fn delay1314_s13_sends_only_latency_links_and_capacity() {
        let mut me = OurLogger::new(13, vec![SWITCH_PORTS[0], SWITCH_PORTS[1], APP_PORT], &[]).0;
        me.capacity_kbps = vec![10_000, 10_000, 1_000_000];
        me.heard.insert(SWITCH_PORTS[0], (14, 0));
        let sent = sent_over(&mut me, 3);
        let has = |f: fn(&Record) -> bool| sent.iter().any(f);
        assert!(has(|r| matches!(r, Record::Latency { switch: 13, .. })), "{sent:?}");
        assert!(has(|r| matches!(r, Record::Links { switch: 13, .. })), "{sent:?}");
        assert!(has(|r| matches!(r, Record::Capacity { switch: 13, .. })), "{sent:?}");
        assert!(sent.iter().all(|r| matches!(r, Record::Latency { .. } | Record::Links { .. } | Record::Capacity { .. })), "{sent:?}");
    }

    #[test]
    #[cfg(feature = "delay1314")]
    fn delay1314_the_logging_switch_writes_no_customer_list() {
        let cust = Customer { prefix_addr: 0x0a00_0000, prefix_len: 24, cca: Cca::Withheld, ask_bps: None };
        let mut me = OurLogger::new(14, vec![SWITCH_PORTS[0]], &[cust]).0;
        let writes: Vec<Action> = (1..=3).flat_map(|t| me.on_timer(timer(t * TICK_NS, counters([0, 0]), vec![]))).collect();
        assert!(!writes.iter().any(|a| matches!(a, Action::LogWrite { .. })), "{writes:?}");
    }
}
