//! The fair rate of every local port, and the line the policer holds each
//! customer to.
//!
//! One number per port, alpha: what one big customer may send through it.
//! The data plane (`dataplane.rs` stage 6) holds every customer to a token
//! bucket that refills at alpha, by comparing the bytes it has sent through
//! the port with the port's *line*: what a customer sending at alpha since
//! the start would have sent. This module moves alpha and advances the line.
//!
//! alpha is steered by two signals. Drops in a big queue mean the admitted
//! load is over the link. A link the policer let 9/10 of its rate or more
//! into, over a window, is full even without drops: rate-matching senders
//! keep fewer bytes in flight than a queue holds (`flow.rs`), so they fill
//! a link without overflowing it. Either way alpha is too high: cut it by
//! a quarter. A port quiet for long enough may have room: probe up by a
//! sixteenth of the link. The two hold alpha where the admitted load just
//! fills the link, which is the max-min water level over whoever is
//! actually sending -- without knowing who that is. Small customers are
//! never held back: alpha never goes below the port's level over the
//! whole contract, which is at least their ask.
//!
//! Each port also has a *green line*, at 3/4 of that floor. What a customer
//! sends within it goes to a queue that drains on every visit, so the
//! shared big queues never drop it. A rate-matching sender that loses most
//! of one window can settle at a few packets per window for good, losses
//! or not (`flow.rs` counts its own acks); the green line keeps any sender
//! from being dropped that far. All customers' green traffic together is
//! at most 3/4 of the link, by the floor's definition.
//!
//! The admitted bytes per port are counted in the data plane and read back
//! on every neighbour greeting, as the per-customer byte counts are; a
//! port with no neighbour switch (a customer's, the app port) has only the
//! drops.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use crate::classes::{Q_BIG_AIMD, Q_BIG_RM, water_level};
use crate::control::TICK_NS;
use crate::dataplane::{
    T_LINE, green_entry, green_entry_id, line_entry, port_key, readout_entry, readout_entry_id,
};

/// After a cut, drops for this long are the same episode and do not cut
/// again: the queue still drains what was admitted before the cut, and an
/// AIMD sender takes a round trip or two to back off.
pub(crate) const CUT_HOLD_NS: u64 = 100_000_000;

/// A port with no big-queue drops for this long probes alpha up.
pub(crate) const PROBE_EVERY_NS: u64 = 100_000_000;

/// The window a port's admitted bytes are judged over, and the share of
/// its link that counts as full.
pub(crate) const MEASURE_NS: u64 = 100_000_000;
const FULL_SHARE: (u64, u64) = (9, 10);

/// The green line runs at this share of the floor, so all customers' green
/// traffic together fills at most that share of the link.
const GREEN_SHARE: (u64, u64) = (3, 4);

/// The cut keeps 3/4 of alpha; the probe adds 1/16 of the link.
const CUT_KEEP: (u64, u64) = (3, 4);
const PROBE_DIVISOR: u64 = 16;

/// T_LINE ids run 1..=15: the policer's token slot is `slot * 16 + line`,
/// and a miss (0) must stay distinct. Ports past the 15th go unpoliced.
pub(crate) const MAX_LINES: usize = 15;

/// Room in the bucket on top of one timer's refill: two full-size packets.
const BURST_PACKETS_BYTES: u64 = 2 * 1000;

const NS_PER_BYTE_SECOND: u128 = 8 * 1_000_000_000;

pub(crate) struct PortRate {
    /// This port's T_LINE entry id, 1..=MAX_LINES.
    pub(crate) line_index: u64,
    pub(crate) capacity_bps: u64,
    /// The water level of the whole contract over this link: alpha's floor.
    pub(crate) floor_bps: u64,
    pub(crate) alpha_bps: u64,
    /// Bytes one customer at alpha would have sent through this port.
    pub(crate) line_bytes: u64,
    /// What no customer is dropped below: 3/4 of the floor.
    pub(crate) green_bps: u64,
    /// Bytes one customer at the green rate would have sent: the green line.
    pub(crate) green_bytes: u64,
    last_cut_ns: Option<u64>,
    /// The last big-queue drop, or the last probe, whichever is later.
    calm_since_ns: u64,
    /// The first and the latest reading of the admitted bytes since the
    /// last window was judged.
    window_start: Option<Reading>,
    last_reading: Option<Reading>,
}

/// One greeting's readout of a port's admitted bytes: the running total,
/// truncated to u32, so differences use `wrapping_sub`.
#[derive(Clone, Copy)]
struct Reading {
    at_ns: u64,
    bytes: u32,
}

pub(crate) struct FairRate {
    pub(crate) ports: BTreeMap<u16, PortRate>,
    last_tick_ns: Option<u64>,
}

impl FairRate {
    /// `ports` and `capacities_bps` pair up as in `InitInput`; `asks` is the
    /// whole contract's. Every port starts unpoliced in effect: alpha at the
    /// link rate, until its first drops.
    pub(crate) fn new(ports: &[u16], capacities_bps: &[u64], asks: &[Option<u64>]) -> Self {
        let ports = ports
            .iter()
            .zip(capacities_bps)
            .filter(|&(&port, _)| port_key(port) != 0)
            .take(MAX_LINES)
            .enumerate()
            .map(|(i, (&port, &capacity_bps))| {
                let floor_bps = water_level(asks, capacity_bps);
                let rate = PortRate {
                    line_index: i as u64 + 1,
                    capacity_bps,
                    floor_bps,
                    green_bps: green_rate(floor_bps),
                    alpha_bps: capacity_bps,
                    line_bytes: 0,
                    green_bytes: 0,
                    last_cut_ns: None,
                    calm_since_ns: 0,
                    window_start: None,
                    last_reading: None,
                };
                (port, rate)
            })
            .collect();
        Self { ports, last_tick_ns: None }
    }

    /// One timer: advance every line at the alpha in force since the last
    /// timer, then move alpha on this timer's drops and the readings since.
    pub(crate) fn tick(&mut self, now_ns: u64, port_drops: &[PortDrops]) {
        let elapsed_ns = self.last_tick_ns.map_or(0, |last| now_ns.saturating_sub(last));
        self.last_tick_ns = Some(now_ns);
        for (port, rate) in &mut self.ports {
            rate.line_bytes += bytes_at(rate.alpha_bps, elapsed_ns);
            rate.green_bytes += bytes_at(rate.green_bps, elapsed_ns);
            let dropped = port_drops.iter().filter(|d| d.port == *port).any(big_queue_dropped);
            let full = rate.full();
            rate.adjust(now_ns, dropped || full);
        }
    }

    /// Every port's line and green line, each as a delete then an install
    /// of its T_LINE entry. A delete of an entry not there yet does nothing.
    pub(crate) fn line_actions(&self) -> Vec<Action> {
        self.ports
            .iter()
            .flat_map(|(&port, rate)| {
                [
                    actions::delete_entry(T_LINE, rate.line_index),
                    actions::install_entry(T_LINE, line_entry(rate.line_index, port, rate.line_bytes)),
                    actions::delete_entry(T_LINE, green_entry_id(rate.line_index)),
                    actions::install_entry(T_LINE, green_entry(rate.line_index, port, rate.green_bytes)),
                ]
            })
            .collect()
    }

    /// Keep one greeting's readout of the bytes admitted to `port`. A zero
    /// is a greeting the data plane could not map to a line (no readout
    /// entry yet), or a port nothing was sent through: no reading.
    pub(crate) fn record_sent(&mut self, port: u16, now_ns: u64, bytes: u32) {
        let Some(rate) = self.ports.get_mut(&port) else { return };
        if bytes == 0 {
            return;
        }
        let reading = Reading { at_ns: now_ns, bytes };
        rate.window_start.get_or_insert(reading);
        rate.last_reading = Some(reading);
    }

    /// Every port's readout entry, as a delete, then an install wherever a
    /// live neighbour switch is on the port (`neighbours`: port to id). The
    /// entry maps the neighbour's greetings to the port's line, whatever
    /// neighbour the port had before.
    pub(crate) fn readout_actions(&self, neighbours: &BTreeMap<u16, u32>) -> Vec<Action> {
        self.ports
            .iter()
            .flat_map(|(port, rate)| {
                let delete = actions::delete_entry(T_LINE, readout_entry_id(rate.line_index));
                let install = neighbours
                    .get(port)
                    .map(|&neighbour| actions::install_entry(T_LINE, readout_entry(rate.line_index, neighbour)));
                std::iter::once(delete).chain(install)
            })
            .collect()
    }
}

impl PortRate {
    /// Whether the window that ends at the latest reading admitted 9/10 of
    /// the link or more. A window shorter than `MEASURE_NS` decides nothing
    /// and keeps its start; a judged one starts the next.
    fn full(&mut self) -> bool {
        let (Some(start), Some(last)) = (self.window_start, self.last_reading) else { return false };
        let elapsed_ns = last.at_ns.saturating_sub(start.at_ns);
        if elapsed_ns < MEASURE_NS {
            return false;
        }
        self.window_start = Some(last);
        let sent = last.bytes.wrapping_sub(start.bytes) as u64;
        sent >= bytes_at(self.capacity_bps * FULL_SHARE.0 / FULL_SHARE.1, elapsed_ns)
    }

    fn adjust(&mut self, now_ns: u64, congested: bool) {
        if congested {
            self.calm_since_ns = now_ns;
            if self.last_cut_ns.is_none_or(|cut| now_ns - cut >= CUT_HOLD_NS) {
                self.alpha_bps = (self.alpha_bps * CUT_KEEP.0 / CUT_KEEP.1).max(self.floor_bps);
                self.last_cut_ns = Some(now_ns);
            }
        } else if now_ns - self.calm_since_ns >= PROBE_EVERY_NS {
            self.alpha_bps = (self.alpha_bps + self.capacity_bps / PROBE_DIVISOR).min(self.capacity_bps);
            self.calm_since_ns = now_ns;
        }
    }
}

/// Whether this report shows drops in q3 or q4. Drops elsewhere are not
/// alpha's doing: q0..q2 only overflow when the pool runs out.
fn big_queue_dropped(d: &PortDrops) -> bool {
    [Q_BIG_AIMD, Q_BIG_RM].iter().any(|&q| d.queues.get(q as usize).is_some_and(|&n| n > 0))
}

fn bytes_at(rate_bps: u64, elapsed_ns: u64) -> u64 {
    (rate_bps as u128 * elapsed_ns as u128 / NS_PER_BYTE_SECOND) as u64
}

/// The bucket depth B, the same on every port: one timer's refill at the
/// fastest port, or the policer would cap a customer below alpha, plus two
/// packets of slack.
pub(crate) fn burst_bytes(capacities_bps: &[u64]) -> u64 {
    bytes_at(capacities_bps.iter().copied().max().unwrap_or(0), TICK_NS) + BURST_PACKETS_BYTES
}

fn green_rate(floor_bps: u64) -> u64 {
    floor_bps * GREEN_SHARE.0 / GREEN_SHARE.1
}

/// The green bucket depth, the same on every port: one timer's refill at
/// the highest green rate, plus two packets of slack.
pub(crate) fn green_burst_bytes(capacities_bps: &[u64], asks: &[Option<u64>]) -> u64 {
    let top_green = capacities_bps.iter().map(|&c| green_rate(water_level(asks, c))).max().unwrap_or(0);
    bytes_at(top_green, TICK_NS) + BURST_PACKETS_BYTES
}
