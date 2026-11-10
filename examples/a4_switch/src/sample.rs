//! Aggregates the trace replies of sampled customer packets into
//! cumulative delivery counts and drop causes (diary records 16 and 17).
use crate::sampler::{class_index_at, WINDOW_NS};
use std::collections::BTreeMap;
use switch_program_sdk::*;

pub const DIR_OUT: u8 = 0;
pub const DIR_IN: u8 = 1;
pub const DIR_TRANSIT: u8 = 2;
/// The reply to a trace marked this soon after a window change is dropped:
/// the controller swaps the sampled class on its next timer, so the class
/// is not known. Covers a timer tick and the control delay.
const GUARD_NS: u64 = 150_000_000;
/// Latency targets by class index, as in `sampler::CLASSES`.
pub const TARGET_NS: [u64; 4] = [200_000_000, 400_000_000, 80_000_000, 30_000_000];
const DROP_REASON_TTL: u8 = 1;

/// (class index, direction, our port, remote switch; 0 if none).
pub type Key = (u8, u8, u16, u32);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Delivery {
    pub samples: u64,
    pub on_time: u64,
    pub late: u64,
    pub dropped: u64,
    /// Delivered delay: at most half the target, the target, twice it, more.
    pub bins: [u64; 4],
}

/// Cumulative since start-up.
#[derive(Debug, Default)]
pub struct Samples {
    pub delivery: BTreeMap<Key, Delivery>,
    /// (class index, dropping switch, drop reason) -> count.
    pub causes: BTreeMap<(u8, u32, u8), u64>,
    pub discarded: u64,
}

fn is_probe_shape(info: &wire::A4InfoW, me: u32, ingress: u16, r: &wire::TraceReplyW) -> bool {
    r.mark_port == ingress
        && !r.delivered
        && r.drop_reason == DROP_REASON_TTL
        && r.hops.len() == 2
        && r.hops[0].switch_id == me
        && !info.switches.contains(&r.hops[1].switch_id)
}

fn bin(delay_ns: u64, target_ns: u64) -> usize {
    match delay_ns {
        d if d <= target_ns / 2 => 0,
        d if d <= target_ns => 1,
        d if d <= target_ns * 2 => 2,
        _ => 3,
    }
}

impl Samples {
    /// Takes a trace reply of a sampled packet. False leaves the event to
    /// the border code: not a trace reply, not decodable, not ours, or our
    /// own one-hop probe.
    pub fn on_punt(&mut self, info: &wire::A4InfoW, me: u32, ev: &PuntEvent) -> bool {
        if ev.reason != PuntReason::Custom(0xffff_fffe) || ev.ip_proto != 254 {
            return false;
        }
        let Ok(reply) = postcard::from_bytes::<wire::TraceReplyW>(&ev.payload) else {
            return false;
        };
        let Some(marked) = reply.hops.iter().find(|h| h.switch_id == me) else {
            return false;
        };
        if reply.mark_switch != me || is_probe_shape(info, me, ev.ingress_port, &reply) {
            return false;
        }
        let marked_ns = marked.arrived_at_ns;
        if marked_ns >= WINDOW_NS && marked_ns % WINDOW_NS < GUARD_NS {
            self.discarded += 1;
            return true;
        }
        self.record(info, &reply, class_index_at(marked_ns));
        true
    }

    fn record(&mut self, info: &wire::A4InfoW, reply: &wire::TraceReplyW, class: usize) {
        let ours = |h: &wire::TraceHopW| info.switches.contains(&h.switch_id);
        let (first, last) = (&reply.hops[0], &reply.hops[reply.hops.len() - 1]);
        let (direction, remote) = if ours(first) {
            let left = reply.hops.iter().find(|h| !ours(h));
            (DIR_OUT, left.map_or(0, |h| h.switch_id))
        } else if ours(last) {
            (DIR_IN, first.switch_id)
        } else {
            (DIR_TRANSIT, first.switch_id)
        };
        let entry = self.delivery.entry((class as u8, direction, reply.mark_port, remote)).or_default();
        entry.samples += 1;
        if reply.delivered {
            let target = TARGET_NS[class];
            let delay = last.arrived_at_ns.saturating_sub(first.arrived_at_ns);
            entry.bins[bin(delay, target)] += 1;
            if delay <= target {
                entry.on_time += 1;
            } else {
                entry.late += 1;
            }
        } else {
            entry.dropped += 1;
            *self.causes.entry((class as u8, last.switch_id, reply.drop_reason)).or_default() += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::WINDOW_NS;

    const MS: u64 = 1_000_000;

    fn info() -> wire::A4InfoW {
        wire::A4InfoW { switches: vec![11, 12, 13, 14], ..Default::default() }
    }

    fn hop(switch_id: u32, ms: u64) -> wire::TraceHopW {
        wire::TraceHopW { switch_id, arrived_at_ns: ms * MS }
    }

    fn reply(mark_switch: u32, mark_port: u16, delivered: bool, drop_reason: u8, hops: Vec<wire::TraceHopW>) -> wire::TraceReplyW {
        wire::TraceReplyW { mark_switch, mark_port, delivered, drop_reason, hops }
    }

    fn event(r: &wire::TraceReplyW, now_ms: u64) -> PuntEvent {
        PuntEvent {
            now_ns: now_ms * MS,
            arrived_ns: now_ms * MS,
            switch_id: 11,
            ingress_port: 1,
            reason: PuntReason::Custom(0xffff_fffe),
            packet_size: 100,
            ip_src: 0,
            ip_dst: 0,
            ip_proto: 254,
            ip_ttl: 1,
            payload: postcard::to_allocvec(r).unwrap(),
            seq: 0,
            harness_egress: None,
        }
    }

    /// Marked at 11 at `start_ms` (web is sampled in window 0, video in 1).
    fn outbound(delivered: bool, reason: u8, end_ms: u64) -> wire::TraceReplyW {
        reply(11, 7, delivered, reason, vec![hop(11, 100), hop(12, 105), hop(21, 110), hop(22, end_ms)])
    }

    fn take(samples: &mut Samples, r: &wire::TraceReplyW) -> bool {
        samples.on_punt(&info(), 11, &event(r, 5000))
    }

    #[test]
    fn a_delivered_outbound_trace_counts_on_time_for_the_class_sampled_then() {
        let mut samples = Samples::default();
        assert!(take(&mut samples, &outbound(true, 0, 160)));
        let d = samples.delivery[&(0, DIR_OUT, 7, 21)];
        assert_eq!((d.samples, d.on_time, d.late, d.dropped), (1, 1, 0, 0));
    }

    #[test]
    fn delay_over_the_class_target_is_late_and_lands_in_its_histogram_bin() {
        let mut samples = Samples::default();
        // Web target 200 ms: 60 ms is <= half, 250 ms is <= 2x, 700 ms is > 2x.
        for end in [160, 350, 800] {
            take(&mut samples, &outbound(true, 0, end));
        }
        let d = samples.delivery[&(0, DIR_OUT, 7, 21)];
        assert_eq!((d.samples, d.on_time, d.late), (3, 1, 2));
        assert_eq!(d.bins, [1, 0, 1, 1]);
    }

    #[test]
    fn a_dropped_trace_counts_dropped_and_names_the_dropping_switch_and_reason() {
        let mut samples = Samples::default();
        take(&mut samples, &outbound(false, 7, 160));
        take(&mut samples, &outbound(false, 7, 160));
        let d = samples.delivery[&(0, DIR_OUT, 7, 21)];
        assert_eq!((d.samples, d.dropped, d.on_time, d.late), (2, 2, 0, 0));
        assert_eq!(samples.causes[&(0, 22, 7)], 2);
    }

    #[test]
    fn an_inbound_trace_is_filed_under_its_origin_switch() {
        let mut samples = Samples::default();
        let r = reply(11, 3, true, 0, vec![hop(31, 90), hop(21, 95), hop(11, 100), hop(13, 110)]);
        take(&mut samples, &r);
        assert_eq!(samples.delivery[&(0, DIR_IN, 3, 31)].samples, 1);
    }

    #[test]
    fn a_trace_that_neither_starts_nor_ends_with_us_is_transit() {
        let mut samples = Samples::default();
        let r = reply(11, 3, true, 0, vec![hop(31, 90), hop(11, 100), hop(12, 105), hop(21, 110)]);
        take(&mut samples, &r);
        assert_eq!(samples.delivery[&(0, DIR_TRANSIT, 3, 31)].samples, 1);
    }

    #[test]
    fn an_outbound_trace_dropped_before_leaving_has_no_remote() {
        let mut samples = Samples::default();
        let r = reply(11, 7, false, 7, vec![hop(11, 100), hop(12, 105)]);
        take(&mut samples, &r);
        assert_eq!(samples.delivery[&(0, DIR_OUT, 7, 0)].dropped, 1);
        assert_eq!(samples.causes[&(0, 12, 7)], 1);
    }

    #[test]
    fn the_class_is_the_one_sampled_when_the_packet_reached_our_switch() {
        let mut samples = Samples::default();
        // Marked in window 2 (calls, target 80 ms); the reply arrives later.
        let start = 2 * WINDOW_NS / MS + 500;
        let r = reply(11, 7, true, 0, vec![hop(11, start), hop(21, start + 20)]);
        take(&mut samples, &r);
        let d = samples.delivery[&(2, DIR_OUT, 7, 21)];
        assert_eq!((d.samples, d.on_time), (1, 1));
    }

    #[test]
    fn a_trace_marked_just_after_a_window_change_is_discarded() {
        let mut samples = Samples::default();
        let start = WINDOW_NS / MS + 10;
        let r = reply(11, 7, true, 0, vec![hop(11, start), hop(21, start + 20)]);
        assert!(take(&mut samples, &r), "consumed, not left for the border code");
        assert!(samples.delivery.is_empty());
        assert_eq!(samples.discarded, 1);
    }

    #[test]
    fn replies_that_are_not_ours_to_aggregate_are_left_alone() {
        let mut samples = Samples::default();
        let mut not_trace = event(&outbound(true, 0, 160), 5000);
        not_trace.ip_proto = 17;
        assert!(!samples.on_punt(&info(), 11, &not_trace));
        let mut garbage = event(&outbound(true, 0, 160), 5000);
        garbage.payload = vec![0xff; 3];
        assert!(!samples.on_punt(&info(), 11, &garbage));
        let foreign = reply(12, 7, true, 0, vec![hop(12, 100), hop(21, 110)]);
        assert!(!take(&mut samples, &foreign));
        let empty = reply(11, 7, true, 0, vec![]);
        assert!(!take(&mut samples, &empty));
        let unmarked = reply(11, 7, true, 0, vec![hop(12, 100), hop(21, 110)]);
        assert!(!take(&mut samples, &unmarked), "our switch is not on the path");
        assert!(samples.delivery.is_empty());
    }

    #[test]
    fn our_one_hop_border_probe_reply_is_left_to_the_border_code() {
        let mut samples = Samples::default();
        let probe = reply(11, 1, false, 1, vec![hop(11, 100), hop(21, 101)]);
        assert!(!take(&mut samples, &probe));
        assert!(samples.delivery.is_empty());
    }
}
