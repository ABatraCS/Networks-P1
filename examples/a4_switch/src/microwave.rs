//! W1 microwave queueing: how customers share our link across the ring when
//! it is full.
//!
//! **Pick the mode here** (one line), then `make test && make program`:
//!
//! ```text
//! pub const DEFAULT_MODE: Mode = Mode::Price;    // Off | Equal | Price
//! ```
//!
//! `A4_MW_QUEUEING=off|equal|price make program` overrides it for one build
//! without editing the file (variant builds for local measurement).
//!
//! - `Off`: nothing changes anywhere; the build is the one before this file.
//! - `Equal`: one DRR queue per customer at the far IXP (the AS on the far
//!   side of the link: `ip_dst` leaving our hub, `ip_src` leaving the far
//!   switch), so a full link is split equally between them.
//! - `Price`: strict priority by what the packet earns us: the per-Mb price
//!   of its source AS plus that of its destination AS (`PRICES`), highest
//!   first ($1.40 a $0.70 near buyer <-> jknetwork, down to $0.20 for
//!   bevo_baddies alone), then everything else.
//!
//! In every mode Control, Trading and Calls keep their own drain-first queues
//! (0, 1, 2 as on every other port), and our own homes' and companies'
//! Web/Video (`10.5.x.x` at either end) gets queue 3, also drain-first.
//!
//! Gating. A plan exists only when our AS is `W1_AS` (AS5 is our seat in
//! World 1 alone), the mode is not `Off`, and this switch is one end of the
//! link across the ring (hub `10a+2` or cross-ring switch `10a+5` in the
//! game's numbering; found from `internal`, not assumed). Only those two
//! switches get the longer stage three and the extra class entries, and only
//! the one port on each that faces the link gets the new queues. Every other
//! switch, port and world runs the byte-identical pipeline and tables.
//!
//! How (no stage is added): a route entry whose egress is the microwave port
//! carries `FLAG` in its entry id, which the route lookup leaves in m1 (the
//! same trick as `tier1::FLAG`). Stage three on the two link switches, after
//! the DSCP lookup and the cache-gate key, looks up
//! `KEY | dst AS << 24 | src AS << 16 | dscp` in the class table for flagged
//! packets only; an entry sets the queue. Entries exist only for Web and
//! Video (DSCP 1, 2), so Calls and Trading miss and keep queues 2 and 1.
//!
//! Limits. A port has at most 16 queues: 4 fixed, 1 "other", so at most 11
//! customer or price queues; extra customers share a queue (index modulo 11).
//! Entries cover AS octets 1-32 and 250 (external content) at both ends:
//! 33 x 33 x 2 = 2,178 entries in the class table on each link switch. A
//! packet outside that set keeps its class queue (Web 3 = our own queue).
//! Caps: `CAP` packets per new queue, which borrows from the switch's shared
//! buffer pool (12,500 B per port, pooled): the link port asks for 26 (price)
//! to 32 (equal) packets, not 12.
use std::collections::BTreeSet;
use switch_program_sdk::wire::{self, A4InfoW};
use switch_program_sdk::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    Equal,
    Price,
}

/// THE SWITCH: `Mode::Off`, `Mode::Equal` or `Mode::Price`.
pub const DEFAULT_MODE: Mode = Mode::Price;

/// `DEFAULT_MODE`, unless `A4_MW_QUEUEING` was set at build time.
pub const MODE: Mode = match option_env!("A4_MW_QUEUEING") {
    Some(s) => parse(s.as_bytes()),
    None => DEFAULT_MODE,
};

/// Our seat in World 1. AS5 is someone else's seat in Worlds 2-4.
pub const W1_AS: u32 = 5;

/// What each W1 customer pays us per on-time Mb, in millionths of a dollar.
/// Near neighbours pay only above a free allowance; counted at full price.
/// Signed files, plus the Round 8 far-side offers. network (AS8) is left
/// out: #1614 is at its $400 cap, so one more Mb earns nothing.
pub const PRICES: &[(u32, u64)] = &[
    (23, 700_000), // #2008 jknetwork
    // Round 8 offers at $0.75 for every Mb; ranked level with jknetwork, as simulated.
    (21, 700_000), // #2046 Jumbo Comets
    (22, 700_000), // #2048 Packet Lanterns
    (24, 700_000), // #2045 dinnyrob19
    (26, 700_000), // #2047 Lucky Comets
    (25, 500_000), // #1848 GPT 1
    (28, 200_000), // #1815 bevo_baddies
    (1, 700_000),  // #1826 Claude 1
    (4, 700_000),  // #1825 boneless
    (6, 500_000),  // #1531 Bmobile
];

/// Bit of a route entry id set when that route leaves on the microwave port
/// (Tier-1 uses bit 32).
pub const FLAG: u64 = 1 << 36;
/// Key space of the queue entries in the class table (DSCP keys are 0-63).
pub const KEY: u64 = 1 << 35;

pub const Q_OWN: u16 = 3;
const FIXED: usize = 4;
const MAX_SLOTS: usize = 16 - FIXED - 1;
/// Packets per new queue (own, each customer or price tier, other).
pub const CAP: u32 = 3;
/// DSCPs whose queue is chosen here: Web and Video.
pub const BULK: [u8; 2] = [wire::A4_WEB, wire::A4_VIDEO];
/// AS octets the entries cover: every seat, and external content.
pub fn ases() -> impl Iterator<Item = u32> {
    (1..=32).chain([250])
}

const fn parse(s: &[u8]) -> Mode {
    match s {
        b"off" => Mode::Off,
        b"equal" => Mode::Equal,
        b"price" => Mode::Price,
        _ => panic!("A4_MW_QUEUEING: use off, equal or price"),
    }
}

/// Which end of the link this switch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Our hub: the port sends toward the far IXP; the far AS is `ip_dst`.
    Hub,
    /// The cross-ring switch: the port sends toward our hub; the far AS is `ip_src`.
    Far,
}

/// What one link switch installs.
#[derive(Clone, Debug)]
pub struct Plan {
    pub mode: Mode,
    pub side: Side,
    /// The port on this switch that faces the link.
    pub port: u16,
    /// Customer AS (equal) or price in millionths (price) of each slot,
    /// in queue order from queue 4.
    pub slots: Vec<u64>,
    pub as_id: u32,
}

/// The cross-ring switch of `info`'s AS and the internal link to it:
/// (hub, hub port, cross-ring switch, its port).
pub fn link(info: &A4InfoW) -> Option<(u32, u16, u32, u16)> {
    let standard: BTreeSet<u32> = (1..=4).map(|k| 10 * info.as_id + k).collect();
    info.internal.iter().find_map(|l| {
        if standard.contains(&l.a) && !standard.contains(&l.b) {
            Some((l.a, l.a_port, l.b, l.b_port))
        } else if standard.contains(&l.b) && !standard.contains(&l.a) {
            Some((l.b, l.b_port, l.a, l.a_port))
        } else {
            None
        }
    })
}

/// Senders whose file bills every Mb as it crosses: already earned when the
/// packet reaches the link, so delivering it adds nothing for the sender's end.
const SUNK_SENDERS: &[u32] = &[3, 6, 21, 22, 24, 26];

/// What delivering one more Mb from `src` to `dst` earns.
fn marginal(src: u32, dst: u32) -> u64 {
    let sender = if crate::through::on("queue") && SUNK_SENDERS.contains(&src) { 0 } else { price(src) };
    sender + price(dst)
}

fn price(as_id: u32) -> u64 {
    PRICES.iter().find(|&&(a, _)| a == as_id).map_or(0, |&(_, p)| p)
}

/// The plan for switch `me`, or None (every other switch, AS, world or mode).
pub fn plan(mode: Mode, info: &A4InfoW, me: u32) -> Option<Plan> {
    if mode == Mode::Off || info.as_id != W1_AS {
        return None;
    }
    let (hub, hub_port, far, far_port) = link(info)?;
    let (side, port) = if me == hub {
        (Side::Hub, hub_port)
    } else if me == far {
        (Side::Far, far_port)
    } else {
        return None;
    };
    let slots: Vec<u64> = match mode {
        Mode::Off => unreachable!(),
        // The far IXP's customers, as the platform shows them on the far switch.
        Mode::Equal => info
            .borders
            .iter()
            .filter(|b| b.switch == far && price(b.peer_as) > 0)
            .map(|b| b.peer_as as u64)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        // Every positive price a packet can carry, highest first.
        Mode::Price => {
            let mut sums: Vec<u64> = ases()
                .flat_map(|a| ases().map(move |b| marginal(a, b)))
                .filter(|&p| p > 0)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            sums.reverse();
            sums
        }
    };
    Some(Plan { mode, side, port, slots, as_id: info.as_id })
}

impl Plan {
    fn slot_count(&self) -> usize {
        self.slots.len().clamp(1, MAX_SLOTS)
    }

    /// The last queue: neither ours nor a known customer / positive price.
    pub fn q_other(&self) -> u16 {
        (FIXED + self.slot_count()) as u16
    }

    /// The queue for a Web/Video packet between `near` (our side) and `far`.
    pub fn queue(&self, near: u32, far: u32) -> u16 {
        if near == self.as_id || far == self.as_id {
            return Q_OWN;
        }
        let n = self.slot_count();
        let at = match self.mode {
            Mode::Off => None,
            Mode::Equal => self.slots.iter().position(|&a| a == far as u64).map(|i| i % n),
            Mode::Price => {
                let p = match self.side {
                    Side::Hub => marginal(near, far),
                    Side::Far => marginal(far, near),
                };
                self.slots.iter().position(|&s| s == p).map(|i| i.min(n - 1))
            }
        };
        at.map_or(self.q_other(), |i| (FIXED + i) as u16)
    }

    /// The class-table key stage three builds for a packet.
    pub fn key(src: u32, dst: u32, dscp: u8) -> u64 {
        KEY | ((dst as u64 & 0x00FF_0000) << 8) | (src as u64 & 0x00FF_0000) | dscp as u64
    }

    /// The class-table entries for this switch's port.
    pub fn entries(&self) -> Vec<TableEntry> {
        let mut out = Vec::new();
        for near in ases() {
            for far in ases() {
                let (src, dst) = match self.side {
                    Side::Hub => (near, far),
                    Side::Far => (far, near),
                };
                let queue = self.queue(near, far);
                for dscp in BULK {
                    let key = Self::key(0x0a00_0000 | src << 16, 0x0a00_0000 | dst << 16, dscp);
                    out.push(TableEntry {
                        id: wire::EntryIdW(key),
                        key,
                        prefix_len: 64,
                        priority: 0,
                        action: TableAction::SetQueue { queue: wire::QueueIdW(queue) },
                    });
                }
            }
        }
        out
    }

    pub fn discipline(&self) -> Discipline {
        match self.mode {
            Mode::Price => Discipline::StrictPriority,
            _ => Discipline::Drr,
        }
    }

    /// The port's queues: Control, Trading, Calls at the usual static caps,
    /// our own traffic, the slots, then other. Under DRR the first four
    /// drain each visit and the rest share equally; under strict priority
    /// the order is the priority.
    pub fn specs(&self, queue_bytes: u64) -> Vec<QueueSpec> {
        let prior = crate::queues::prior(queue_bytes);
        let mut caps = vec![prior[0], prior[1], prior[2], CAP];
        caps.extend(std::iter::repeat_n(CAP, self.slot_count() + 1));
        caps.iter()
            .enumerate()
            .map(|(q, &cap)| QueueSpec::new(cap.max(1)).weight(if q < FIXED { u32::MAX } else { 1 }))
            .collect()
    }
}

/// A route entry's id with `FLAG` when its port is the microwave port.
pub fn flag(id: u64, port: u16, mw: Option<u16>) -> u64 {
    if mw == Some(port) { id | FLAG } else { id }
}
