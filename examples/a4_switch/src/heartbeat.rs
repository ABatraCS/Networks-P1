//! Peer cooperation signals, never internal hellos or authenticated service evidence.
use std::collections::BTreeMap;
use switch_program_sdk::*;

pub const PERIOD_NS: u64 = 200_000_000; // Partner's proposed sending interval.
pub const DEAD_NS: u64 = 400_000_000; // Team-selected corroborated timeout.
pub const KIND: u8 = 22;
pub const ARRAY: u32 = 8;
pub const META: u32 = 14;

#[derive(Default)]
struct Peer {
    peer_as: u32,
    received: u64,
    malformed: u64,
    attempted: u64,
    admitted: u64,
    last_rx: Option<u64>,
    max_gap: u64,
}

pub struct Heartbeats {
    peers: BTreeMap<u16, Peer>,
    last_tx: Option<u64>,
    epoch: u64,
}

pub fn ports(info: &wire::A4InfoW, me: u32) -> BTreeMap<u16, u32> {
    // The experimental fairness pipeline already uses all eight stages.
    if cfg!(feature = "source-fairness") {
        return BTreeMap::new();
    }
    info.borders.iter().filter(|b| b.switch == me && b.rel == wire::A4_PEER).map(|b| (b.port, b.peer_as)).collect()
}

fn epoch_entry(port: u16, slot: usize, epoch: u64) -> TableEntry {
    let key = ((port as u64) << 8) | crate::router::PROTO_HELLO as u64;
    TableEntry {
        id: wire::EntryIdW(1 + key),
        key,
        prefix_len: 64,
        priority: 0,
        action: TableAction::SetMeta { key: wire::MetaKeyW(META), value: (epoch << 16) | (slot as u64 + 1) },
    }
}

pub fn configure(setup: &mut ProgramSetup, count: usize) {
    // One observation per port per 50 ms controller tick (20/s vs 5/s expected).
    // A register gate runs BEFORE punt. A silent controller stops replenishment.
    setup.declare_register_array(ARRAY, count.max(1) as u32);
}

impl Heartbeats {
    pub fn new(info: &wire::A4InfoW, me: u32) -> Self {
        Self {
            peers: ports(info, me)
                .into_iter()
                .map(|(p, peer_as)| (p, Peer { peer_as, ..Default::default() }))
                .collect(),
            last_tx: None,
            epoch: 1,
        }
    }

    pub fn tick(&mut self, me: u32, now: u64) -> Vec<Action> {
        if self.peers.is_empty() {
            return vec![];
        }
        let epoch = (now / crate::control::TICK_NS + 1).min(u64::MAX >> 16);
        let mut out = vec![];
        if epoch > self.epoch {
            self.epoch = epoch;
            for (slot, &port) in self.peers.keys().enumerate() {
                let entry = epoch_entry(port, slot, epoch);
                out.push(actions::delete_entry(crate::router::T_PROTO, entry.id.0));
                out.push(actions::install_entry(crate::router::T_PROTO, entry));
            }
        }
        if self.last_tx.is_none_or(|t| now.saturating_sub(t) >= PERIOD_NS) {
            self.last_tx = Some(now);
            for (&port, peer) in &mut self.peers {
                peer.attempted = peer.attempted.saturating_add(1);
                out.push(actions::inject_packet(
                    port,
                    me,
                    crate::router::CTRL_IP,
                    crate::router::PROTO_HELLO,
                    1,
                    vec![],
                ));
            }
        }
        out
    }

    pub fn note_admitted(&mut self, actions: &[Action]) {
        for a in actions {
            if let Action::InjectPacket { port, ip_proto, .. } = a {
                if *ip_proto == crate::router::PROTO_HELLO {
                    if let Some(p) = self.peers.get_mut(&port.0) {
                        p.admitted = p.admitted.saturating_add(1);
                    }
                }
            }
        }
    }

    /// Consume only a peer-port hello; never echo and never pass it to Control.
    pub fn receive(&mut self, ev: &PuntEvent) -> bool {
        if ev.ip_proto != crate::router::PROTO_HELLO {
            return false;
        }
        let Some(p) = self.peers.get_mut(&ev.ingress_port) else {
            return false;
        };
        // The simulator decrements wire TTL=1 BEFORE calling the pipeline.
        if ev.reason != PuntReason::Custom(89)
            || ev.ip_ttl != 0
            || ev.packet_size != 20
            || !ev.payload.is_empty()
            || ev.arrived_ns > ev.now_ns
            || ev.now_ns.saturating_sub(ev.arrived_ns) >= DEAD_NS
            || p.last_rx.is_some_and(|t| ev.arrived_ns <= t)
        {
            p.malformed = p.malformed.saturating_add(1);
            return true;
        }
        if let Some(last) = p.last_rx {
            p.max_gap = p.max_gap.max(ev.arrived_ns - last);
        }
        p.last_rx = Some(ev.arrived_ns);
        p.received = p.received.saturating_add(1);
        true
    }

    /// Two valid, distinct arrivals demonstrate participation; enrollment lasts this run.
    pub fn enrolled(&self) -> BTreeMap<u16, u64> {
        self.peers.iter().filter(|(_, p)| p.received >= 2).map(|(&port, p)| (port, p.last_rx.unwrap())).collect()
    }

    pub fn snapshot(&self, now: u64) -> Vec<crate::snapshot::Entry> {
        self.peers
            .iter()
            .map(|(&port, p)| crate::snapshot::Entry {
                key: vec![port as u64, p.peer_as as u64],
                cumulative: vec![
                    p.received,
                    p.malformed,
                    p.attempted,
                    p.admitted,
                    p.last_rx.map_or(0, |t| t / 1_000_000 + 1),
                    p.max_gap.max(now.saturating_sub(p.last_rx.unwrap_or(0))) / 1_000_000,
                ],
                extra: vec![],
            })
            .collect()
    }
}

#[cfg(all(test, not(feature = "source-fairness")))]
mod tests {
    use super::*;
    fn info() -> wire::A4InfoW {
        wire::A4InfoW {
            borders: vec![
                wire::A4BorderW { switch: 11, port: 3, peer_as: 2, rel: wire::A4_PEER },
                wire::A4BorderW { switch: 11, port: 4, peer_as: 99, rel: wire::A4_TIER1 },
                wire::A4BorderW { switch: 11, port: 5, peer_as: 4, rel: wire::A4_CUSTOMER },
            ],
            ..Default::default()
        }
    }
    fn event(t: u64) -> PuntEvent {
        PuntEvent {
            now_ns: t,
            arrived_ns: t,
            switch_id: 11,
            ingress_port: 3,
            reason: PuntReason::Custom(89),
            packet_size: 20,
            ip_src: 0,
            ip_dst: 0,
            ip_proto: 89,
            ip_ttl: 0,
            payload: vec![],
            seq: 0,
            harness_egress: None,
        }
    }
    #[test]
    fn heartbeat_participation_needs_two_distinct_valid_arrivals() {
        let mut h = Heartbeats::new(&info(), 11);
        h.receive(&event(1));
        assert!(h.enrolled().is_empty());
        h.receive(&event(1));
        assert!(h.enrolled().is_empty());
        let mut wrong = event(2);
        wrong.ip_ttl = 1;
        h.receive(&wrong);
        assert!(h.enrolled().is_empty());
        wrong = event(3);
        wrong.payload.push(0);
        h.receive(&wrong);
        assert!(h.enrolled().is_empty());
        h.receive(&event(PERIOD_NS));
        assert_eq!(h.enrolled(), [(3, PERIOD_NS)].into());
        assert_eq!(h.peers[&3].malformed, 3);
    }
    #[test]
    fn sends_are_periodic_peer_only_and_attempts_are_not_admissions() {
        let mut h = Heartbeats::new(&info(), 11);
        let first = h.tick(11, 0);
        assert_eq!(first.len(), 1);
        assert!(
            matches!(&first[0], Action::InjectPacket { port, ip_ttl:1, payload, .. } if port.0==3 && payload.is_empty())
        );
        assert_eq!(h.peers[&3].admitted, 0);
        h.note_admitted(&first);
        assert_eq!(h.peers[&3].admitted, 1);
        assert!(!h.tick(11, PERIOD_NS - 1).iter().any(|a| matches!(a, Action::InjectPacket { .. })));
        assert!(h.tick(11, PERIOD_NS).iter().any(|a| matches!(a, Action::InjectPacket { .. })));
        assert_eq!(h.peers[&3].attempted, 2);
        let mut foreign = event(PERIOD_NS);
        foreign.ingress_port = 4;
        assert!(!h.receive(&foreign));
    }
    #[test]
    fn delayed_controller_events_cannot_revive_heartbeats() {
        let mut h = Heartbeats::new(&info(), 11);
        let mut e = event(1);
        e.now_ns = DEAD_NS + 1;
        h.receive(&e);
        assert!(h.enrolled().is_empty());
        assert_eq!(h.peers[&3].received, 0);
    }
}
