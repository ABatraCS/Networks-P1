//! Keep generated control traffic below A4's 10,000 B/s injection limit.
//! Reserves prevent probe traffic from using the last hello/LSA credits.
use std::collections::BTreeMap;
use switch_program_sdk::*;

const RATE: u128 = 8_000;
const SECOND: u128 = 1_000_000_000;
// These keys come only from our own finite probe jobs, never received packets.
// Bound bookkeeping even for oversized custom hardware configurations. Fair
// admission remembers up to this many destinations; older history is evicted.
const MAX_PROBE_HISTORY: usize = 4096;
type ProbeKey = (u16, u32, u32);

fn probe_key(action: &Action) -> Option<ProbeKey> {
    match action {
        Action::InjectPacket {
            port,
            ip_src,
            ip_dst,
            ip_proto,
            ..
        }
        | Action::InjectPacketQueued {
            port,
            ip_src,
            ip_dst,
            ip_proto,
            ..
        } if *ip_proto == crate::border::PROTO_PROBE => Some((port.0, *ip_src, *ip_dst)),
        _ => None,
    }
}

pub struct Budget {
    credit: u128,
    last_ns: u64,
    probe_age: BTreeMap<ProbeKey, u64>,
    admitted_probes: u64,
    refused: BTreeMap<u8, u32>,
    low: u128,
    sent: BTreeMap<u8, u64>,
}
impl Budget {
    pub fn new() -> Self {
        Self {
            credit: RATE * SECOND,
            last_ns: 0,
            probe_age: BTreeMap::new(),
            admitted_probes: 0,
            refused: BTreeMap::new(),
            low: RATE * SECOND,
            sent: BTreeMap::new(),
        }
    }

    pub fn admit(&mut self, now: u64, mut actions: Vec<Action>) -> Vec<Action> {
        self.credit =
            (self.credit + now.saturating_sub(self.last_ns) as u128 * RATE).min(RATE * SECOND);
        self.last_ns = self.last_ns.max(now);
        // Keep controls first. Among the scheduled probes, serve the least
        // recently admitted job first: a partial batch must not always lose
        // the same tail when Border advances its round-robin cursor.
        actions.sort_by_key(|a| match probe_key(a) {
            Some(key) => (true, self.probe_age.get(&key).copied().unwrap_or(0)),
            None => (false, 0),
        });
        actions.retain(|action| {
            let (bytes, proto) = match action {
                Action::InjectPacket {
                    size_bytes,
                    ip_proto,
                    ..
                }
                | Action::InjectPacketQueued {
                    size_bytes,
                    ip_proto,
                    ..
                } => (*size_bytes, *ip_proto),
                _ => return true, // Never discard routes, timers or queue configuration.
            };
            let reserve = if proto == crate::router::PROTO_HELLO {
                0
            } else if proto == crate::border::PROTO_PROBE {
                1000
            } else {
                500
            };
            let cost = bytes as u128 * SECOND;
            if self.credit < cost + reserve * SECOND {
                *self.refused.entry(proto).or_default() += 1;
                return false;
            }
            self.credit -= cost;
            *self.sent.entry(proto).or_default() += bytes;
            if let Some(key) = probe_key(action) {
                if !self.probe_age.contains_key(&key) && self.probe_age.len() == MAX_PROBE_HISTORY {
                    if let Some(oldest) = self
                        .probe_age
                        .iter()
                        .min_by_key(|(_, age)| *age)
                        .map(|(key, _)| *key)
                    {
                        self.probe_age.remove(&oldest);
                    }
                }
                // Count actual admissions, not attempts or timestamps (many
                // successful admissions can share a callback timestamp).
                self.admitted_probes = self.admitted_probes.saturating_add(1);
                self.probe_age.insert(key, self.admitted_probes);
            }
            true
        });
        self.low = self.low.min(self.credit);
        actions
    }

    /// Lowest credit in bytes and admitted bytes by IP protocol since the
    /// last call.
    pub fn take_usage(&mut self) -> (u64, BTreeMap<u8, u64>) {
        let low = std::mem::replace(&mut self.low, self.credit);
        ((low / SECOND) as u64, std::mem::take(&mut self.sent))
    }

    /// Refused injections by IP protocol since the last call.
    pub fn take_refused(&mut self) -> BTreeMap<u8, u32> {
        std::mem::take(&mut self.refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refused_injections_are_counted_by_protocol_until_taken() {
        let mut b = Budget::new();
        let batch = |proto, n| {
            (0..n)
                .map(|_| actions::inject_packet(1, 0, 0, proto, 1, vec![]))
                .collect()
        };
        // 7,000 B above the probe reserve admit 350 probes; the last
        // 1,000 B admit 50 hellos.
        b.admit(0, batch(crate::border::PROTO_PROBE, 1000));
        b.admit(0, batch(crate::router::PROTO_HELLO, 100));
        assert_eq!(
            b.take_refused(),
            BTreeMap::from([(crate::router::PROTO_HELLO, 50), (crate::border::PROTO_PROBE, 650)])
        );
        assert!(b.take_refused().is_empty());
    }

    #[test]
    fn usage_reports_the_lowest_credit_and_admitted_bytes_per_protocol_until_taken() {
        use crate::{border::PROTO_PROBE, control::PROTO_LSA, router::PROTO_HELLO};
        let mut b = Budget::new();
        // inject_packet sizes are a 20 B header plus the payload.
        let inject = |proto, size: usize| actions::inject_packet(1, 0, 0, proto, 1, vec![0; size - 20]);
        b.admit(0, vec![inject(PROTO_HELLO, 100), inject(PROTO_LSA, 300)]);
        // Refills to the 8,000 B cap, then spends 2,000; the 7,000 B probe is refused.
        b.admit(500_000_000, vec![inject(PROTO_PROBE, 2_000), inject(PROTO_PROBE, 7_000)]);
        assert_eq!(
            b.take_usage(),
            (6_000, BTreeMap::from([(PROTO_HELLO, 100), (PROTO_LSA, 300), (PROTO_PROBE, 2_000)]))
        );
        // A new period starts from the credit left, even before it refills.
        b.admit(1_000_000_000, vec![]);
        assert_eq!(b.take_usage(), (6_000, BTreeMap::new()));
        assert_eq!(b.take_usage(), (8_000, BTreeMap::new()));
    }

    #[test]
    fn probes_cannot_starve_hellos_or_discard_route_and_timer_actions() {
        let mut b = Budget::new();
        let batch = |proto| {
            (0..1000)
                .map(|_| actions::inject_packet(1, 0, 0, proto, 1, vec![]))
                .collect()
        };
        let probes = b.admit(0, batch(crate::border::PROTO_PROBE));
        assert_eq!(probes.len() * 20, 7000);
        let mut hello_batch = batch(crate::router::PROTO_HELLO);
        hello_batch.push(actions::schedule_timer(1));
        hello_batch.push(actions::install_route(1, 1, 0, 0, 1));
        let remaining = b.admit(0, hello_batch);
        assert_eq!(remaining.len(), 52);
        assert!(matches!(
            remaining.last(),
            Some(Action::InstallTableEntry { .. })
        ));
        assert!(b.admit(0, batch(crate::router::PROTO_HELLO)).is_empty());
        assert_eq!(
            b.admit(500_000_000, batch(crate::router::PROTO_HELLO))
                .len()
                * 20,
            4000
        );
    }

    #[test]
    fn every_probe_gets_service_when_only_one_of_each_repeated_batch_fits() {
        let mut budget = Budget::new();
        // Drain startup credit, leaving exactly the diagnostic reserve.
        budget.admit(
            0,
            vec![actions::inject_packet(
                1,
                0,
                0,
                crate::router::PROTO_HELLO,
                1,
                vec![0; 6980],
            )],
        );
        let mut admitted = BTreeMap::<ProbeKey, usize>::new();
        for tick in 1..=256u64 {
            let first = ((tick - 1) % 16) * 8;
            let mut batch: Vec<_> = (first..first + 8)
                .map(|job| {
                    let port = (job / 32 + 1) as u16;
                    let src = ((job % 32 + 2) as u32) << 16;
                    let dst = 0x0a00_0001 + job as u32 * 256;
                    if job % 2 == 0 {
                        actions::inject_packet(
                            port,
                            src,
                            dst,
                            crate::border::PROTO_PROBE,
                            1,
                            vec![],
                        )
                    } else {
                        Action::InjectPacketQueued {
                            port: wire::PortIdW(port),
                            queue: wire::QueueIdW(0),
                            ip_src: src,
                            ip_dst: dst,
                            ip_proto: crate::border::PROTO_PROBE,
                            ip_ttl: 1,
                            kind: 0,
                            size_bytes: 20,
                            payload: vec![],
                        }
                    }
                })
                .collect();
            // Each 50ms refills 400B. A 380B control packet leaves one 20B
            // probe; putting it last also tests control priority over probes.
            batch.push(actions::inject_packet(
                1,
                0,
                0,
                crate::border::PROTO_STATUS,
                1,
                vec![0; 360],
            ));
            let output = budget.admit(tick * 50_000_000, batch);
            assert_eq!(output.len(), 2);
            assert!(
                probe_key(&output[0]).is_none(),
                "control must precede probes"
            );
            let key = probe_key(&output[1]).expect("one probe fits");
            *admitted.entry(key).or_default() += 1;
        }
        assert_eq!(admitted.len(), 128, "fixed batch positions must not starve");
        assert!(
            admitted.values().all(|&count| count == 2),
            "each job gets two turns"
        );
    }

    #[test]
    fn rejected_probes_do_not_create_history_and_accepted_history_is_bounded() {
        let mut budget = Budget::new();
        budget.admit(
            0,
            vec![actions::inject_packet(
                1,
                0,
                0,
                crate::router::PROTO_HELLO,
                1,
                vec![0; 7980],
            )],
        );
        for job in 0..5000u32 {
            budget.admit(
                0,
                vec![actions::inject_packet(
                    1,
                    job,
                    1,
                    crate::border::PROTO_PROBE,
                    1,
                    vec![],
                )],
            );
        }
        assert!(budget.probe_age.is_empty());
        for job in 0..5000u32 {
            let output = budget.admit(
                (u64::from(job) + 1) * 1_000_000_000,
                vec![actions::inject_packet(
                    1,
                    job,
                    1,
                    crate::border::PROTO_PROBE,
                    1,
                    vec![],
                )],
            );
            assert_eq!(output.len(), 1);
        }
        assert_eq!(budget.probe_age.len(), MAX_PROBE_HISTORY);
    }
}
