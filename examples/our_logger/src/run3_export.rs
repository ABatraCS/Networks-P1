//! Retain report copies until the published export bucket and callback output
//! budget can fund them. Funding happens at callback time, before config-pipe
//! delay, matching the simulator. This is pacing, not delivery acknowledgment.
use std::collections::VecDeque;
use switch_program_sdk::__export::postcard;
use switch_program_sdk::{Action, wire};

pub const OUTPUT_BYTES: usize = 4096;
pub const MAX_PENDING_PACKETS: usize = 4096;
/// Retained payload capacity plus the in-queue entry size. VecDeque backing
/// allocation adds a bounded allocation overhead (at most4096 entries).
pub const MAX_PENDING_BYTES: usize = 1024 * 1024;
const SECOND_NS: u128 = 1_000_000_000;
const HEADER_BYTES: u64 = 40;

struct Queued {
    action: Action,
    charge: u64,
    encoded: usize,
    retained: usize,
}
struct Bucket {
    rate: u64,
    cap: u128,
    tokens: u128,
    last_ns: u64,
}
impl Bucket {
    fn advance(&mut self, now_ns: u64) {
        let elapsed = now_ns.saturating_sub(self.last_ns);
        self.last_ns = self.last_ns.max(now_ns);
        self.tokens = self
            .tokens
            .saturating_add(u128::from(elapsed) * u128::from(self.rate))
            .min(self.cap);
    }
}

pub struct State {
    bucket: Option<Bucket>,
    pending: VecDeque<Queued>,
    queued_charge: u64,
    retained: usize,
    pub overflow_packets: u64,
    pub unfundable_packets: u64,
    rejected_charge: u64,
}
impl Default for State {
    fn default() -> Self {
        Self::new(None)
    }
}
impl State {
    pub fn new(observe: Option<wire::ObserveLimitsW>) -> Self {
        Self {
            bucket: observe.map(|o| {
                let cap = u128::from(o.export_burst_bytes) * SECOND_NS;
                Bucket {
                    rate: o.export_bytes_per_s,
                    cap,
                    tokens: cap,
                    last_ns: 0,
                }
            }),
            pending: VecDeque::new(),
            queued_charge: 0,
            retained: 0,
            overflow_packets: 0,
            unfundable_packets: 0,
            rejected_charge: 0,
        }
    }
    pub fn pending_packets(&self) -> usize {
        self.pending.len()
    }
    /// Sum of the harness export charge of pending copies, not encoded ABI size.
    pub fn pending_bytes(&self) -> u64 {
        self.queued_charge
    }
    pub fn retained_bytes(&self) -> usize {
        self.retained
    }
    pub fn rejected_packets(&self) -> u64 {
        self.overflow_packets
            .saturating_add(self.unfundable_packets)
    }
    pub fn rejected_bytes(&self) -> u64 {
        self.rejected_charge
    }

    /// Preserve every non-injection action immediately, in its original relative
    /// order. Report copies retain FIFO order across callbacks. Caller must keep
    /// non-injection actions alone within the4096-byte ABI limit; this method
    /// cannot discard native installs/log writes/timer scheduling to make space.
    pub fn pace(&mut self, now_ns: u64, actions: Vec<Action>) -> Vec<Action> {
        if let Some(bucket) = &mut self.bucket {
            bucket.advance(now_ns);
        }
        let mut out = Vec::new();
        for action in actions {
            let Some((charge, payload_capacity)) = injection(&action) else {
                out.push(action);
                continue;
            };
            let encoded = postcard::to_allocvec(&action)
                .expect("serializable injection")
                .len();
            if encoded + 1 > OUTPUT_BYTES
                || self
                    .bucket
                    .as_ref()
                    .is_some_and(|b| u128::from(charge) * SECOND_NS > b.cap)
            {
                self.unfundable_packets = self.unfundable_packets.saturating_add(1);
                self.rejected_charge = self.rejected_charge.saturating_add(charge);
                continue;
            }
            let retained = payload_capacity.saturating_add(std::mem::size_of::<Queued>());
            if self.pending.len() >= MAX_PENDING_PACKETS
                || retained > MAX_PENDING_BYTES.saturating_sub(self.retained)
            {
                self.overflow_packets = self.overflow_packets.saturating_add(1);
                self.rejected_charge = self.rejected_charge.saturating_add(charge);
                continue;
            }
            self.retained += retained;
            self.queued_charge = self.queued_charge.saturating_add(charge);
            self.pending.push_back(Queued {
                action,
                charge,
                encoded,
                retained,
            });
        }
        // Vec's postcard length prefix can grow when injections are appended.
        // Add each action's cached encoded size; no quadratic reserialization.
        let mut encoded = postcard::to_allocvec(&out)
            .expect("serializable callback")
            .len();
        assert!(
            encoded <= OUTPUT_BYTES,
            "non-injection callback already exceeds ABI budget"
        );
        while let Some(next) = self.pending.front() {
            let size = encoded + next.encoded + varint_len(out.len() + 1) - varint_len(out.len());
            if size > OUTPUT_BYTES {
                break;
            }
            let need = u128::from(next.charge) * SECOND_NS;
            if self.bucket.as_ref().is_some_and(|b| b.tokens < need) {
                break;
            }
            if let Some(bucket) = &mut self.bucket {
                bucket.tokens -= need;
            }
            let next = self.pending.pop_front().unwrap();
            self.retained -= next.retained;
            self.queued_charge -= next.charge;
            out.push(next.action);
            encoded = size;
        }
        out
    }
}
fn varint_len(mut n: usize) -> usize {
    let mut size = 1;
    while n >= 128 {
        n >>= 7;
        size += 1;
    }
    size
}
fn injection(action: &Action) -> Option<(u64, usize)> {
    match action {
        Action::InjectPacket {
            size_bytes,
            payload,
            ..
        }
        | Action::InjectPacketQueued {
            size_bytes,
            payload,
            ..
        } => Some((
            (*size_bytes).max(HEADER_BYTES.saturating_add(payload.len() as u64)),
            payload.capacity(),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use competitive_net_sim::observe::ExportBucket;
    use std::time::Duration;
    use switch_program_sdk::actions;
    fn limits(rate: u64, burst: u64) -> wire::ObserveLimitsW {
        wire::ObserveLimitsW {
            punt_events_per_s: 80,
            punt_backlog: 64,
            export_bytes_per_s: rate,
            export_burst_bytes: burst,
        }
    }
    fn packet(id: u64, port: u16, payload_size: usize) -> Action {
        let mut payload = vec![0; payload_size];
        payload[..8].copy_from_slice(&id.to_le_bytes());
        actions::inject_packet(port, 1, 2, 93, 1, payload)
    }
    fn key(action: &Action) -> Option<(u64, u16)> {
        match action {
            Action::InjectPacket { port, payload, .. }
            | Action::InjectPacketQueued { port, payload, .. } => {
                Some((u64::from_le_bytes(payload[..8].try_into().unwrap()), port.0))
            }
            _ => None,
        }
    }
    fn verify(now: u64, out: &[Action], actual: &mut ExportBucket, received: &mut Vec<(u64, u16)>) {
        assert!(postcard::to_allocvec(out).unwrap().len() <= OUTPUT_BYTES);
        for a in out {
            if let Some((charge, _)) = injection(a) {
                assert!(
                    actual.take(Duration::from_nanos(now), charge),
                    "harness would reject paced action at{now}ns"
                );
                received.push(key(a).unwrap());
            }
        }
    }
    #[test]
    fn published_budget_preserves_all_flood_copies_and_drains_fifo_under_punt_and_timer_load() {
        let config = limits(16000, 8000);
        let mut state = State::new(Some(config));
        let mut actual = ExportBucket::new(16000, 8000);
        let mut expected = vec![];
        let mut received = vec![];
        // Ten busy punt callbacks each produce four reports, each flooded onto
        // all four ports. Timer callbacks continue after the production burst.
        for call in 0..10u64 {
            let now = call * 12_500_000;
            let mut input = vec![];
            for report in 0..4 {
                for port in 0..4 {
                    let id = call * 4 + report;
                    input.push(packet(id, port, 700));
                    expected.push((id, port));
                }
            }
            input.push(actions::schedule_timer(100_000_000));
            let out = state.pace(now, input);
            verify(now, &out, &mut actual, &mut received);
        }
        assert!(state.pending_packets() > 0);
        for tick in 2..200u64 {
            let now = tick * 100_000_000;
            let out = state.pace(now, vec![actions::schedule_timer(100_000_000)]);
            verify(now, &out, &mut actual, &mut received);
            if state.pending_packets() == 0 {
                break;
            }
        }
        assert_eq!(received, expected);
        assert_eq!(state.pending_packets(), 0);
        assert_eq!(state.pending_bytes(), 0);
        assert_eq!(state.retained_bytes(), 0);
        assert_eq!(state.rejected_packets(), 0);
    }
    #[test]
    fn both_injection_variants_use_maximum_declared_or_header_size_and_fractional_refill() {
        let config = limits(999, 1500);
        let mut state = State::new(Some(config));
        let mut actual = ExportBucket::new(999, 1500);
        let mut a = packet(1, 0, 100);
        if let Action::InjectPacket { size_bytes, .. } = &mut a {
            *size_bytes = 1000;
        }
        let b = Action::InjectPacketQueued {
            port: wire::PortIdW(1),
            queue: wire::QueueIdW(3),
            ip_src: 1,
            ip_dst: 2,
            ip_proto: 93,
            ip_ttl: 1,
            kind: 0,
            size_bytes: 1,
            payload: vec![2; 700],
        };
        let mut received = vec![];
        let out = state.pace(0, vec![a, b]);
        verify(0, &out, &mut actual, &mut received);
        assert_eq!(out.len(), 1);
        assert_eq!(state.pending_bytes(), 740);
        //240 bytes short:239ms at999B/s is insufficient;241ms is enough.
        let out = state.pace(239_000_000, vec![]);
        verify(239_000_000, &out, &mut actual, &mut received);
        assert!(out.is_empty());
        let out = state.pace(241_000_000, vec![]);
        verify(241_000_000, &out, &mut actual, &mut received);
        assert_eq!(out.len(), 1);
        assert_eq!(state.pending_packets(), 0);
    }
    #[test]
    fn native_controls_logs_and_timer_remain_immediate_when_reports_wait() {
        let mut state = State::new(Some(limits(1, 1000)));
        assert_eq!(state.pace(0, vec![packet(1, 0, 960)]).len(), 1);
        let controls = vec![
            Action::NameLoggingSwitch,
            actions::log_write(vec![7; 100]),
            actions::schedule_timer(100_000_000),
        ];
        let mut mixed = vec![packet(2, 0, 200)];
        mixed.extend(controls.clone());
        mixed.push(packet(2, 1, 200));
        let out = state.pace(0, mixed);
        assert_eq!(
            postcard::to_allocvec(&out).unwrap(),
            postcard::to_allocvec(&controls).unwrap()
        );
        assert_eq!(state.pending_packets(), 2);
        assert_eq!(state.rejected_packets(), 0);
    }
    #[test]
    fn callback_space_and_vec_prefix_growth_do_not_spend_tokens_before_emission() {
        let mut state = State::new(Some(limits(1000, 1000)));
        let mut actual = ExportBucket::new(1000, 1000);
        let mut received = vec![];
        let mut actions = vec![actions::log_write(vec![0; 4000])];
        actions.push(packet(1, 0, 200));
        let out = state.pace(0, actions);
        verify(0, &out, &mut actual, &mut received);
        assert_eq!(state.pending_packets(), 1);
        let out = state.pace(0, vec![]);
        verify(0, &out, &mut actual, &mut received);
        assert_eq!(state.pending_packets(), 0);
        let mut unlimited = State::new(None);
        let mut actions = vec![Action::NameLoggingSwitch; 127];
        actions.extend((0..100).map(|id| packet(id, 0, 8)));
        let out = unlimited.pace(0, actions);
        assert!(postcard::to_allocvec(&out).unwrap().len() <= 4096);
        assert!(out.len() > 128);
    }
    #[test]
    fn bounded_backlog_reports_overflow_and_unfundable_copies_without_head_blocking() {
        let mut state = State::new(Some(limits(0, 1000)));
        let mut impossible = packet(1, 0, 8);
        if let Action::InjectPacket { size_bytes, .. } = &mut impossible {
            *size_bytes = 1001;
        }
        let out = state.pace(0, vec![impossible, packet(2, 1, 8)]);
        assert_eq!(key(&out[0]), Some((2, 1)));
        assert_eq!(state.unfundable_packets, 1);
        assert_eq!(state.rejected_bytes(), 1001);
        let input = (0..3000).map(|id| packet(id, 0, 512)).collect();
        state.pace(0, input);
        assert!(state.overflow_packets > 0);
        assert!(state.retained_bytes() <= MAX_PENDING_BYTES);
        assert!(state.pending_packets() <= MAX_PENDING_PACKETS);
        assert_eq!(
            state.rejected_packets(),
            state.overflow_packets + state.unfundable_packets
        );
        let mut count_bound = State::new(None);
        count_bound.pace(
            0,
            (0..MAX_PENDING_PACKETS + 1)
                .map(|id| packet(id as u64, 0, 8))
                .collect(),
        );
        assert_eq!(count_bound.overflow_packets, 1);
    }
    #[test]
    fn regressed_or_identical_callback_time_cannot_mint_tokens() {
        let mut state = State::new(Some(limits(1000, 1000)));
        assert_eq!(state.pace(1_000_000_000, vec![packet(1, 0, 960)]).len(), 1);
        assert!(state.pace(500_000_000, vec![packet(2, 0, 960)]).is_empty());
        assert!(state.pace(1_000_000_000, vec![]).is_empty());
        assert_eq!(state.pace(2_000_000_000, vec![]).len(), 1);
    }
}
