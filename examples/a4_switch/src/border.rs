//! One-hop border diagnostics. An internal neighbour sends a small probe
//! into this switch; the pipeline marks it, forces TTL=0 and transmits it
//! on the named border. It expires before the peer's pipeline executes.
//! Only the adjacent border switch is visited, never a foreign internal path.
use std::collections::{BTreeMap, BTreeSet};
use switch_program_sdk::*;

pub const PROTO_PROBE: u8 = 91;
pub const PROTO_STATUS: u8 = 92;
pub const DEAD_NS: u64 = 750_000_000;
const PERIOD_NS: u64 = 100_000_000;
const REFRESH_NS: u64 = 500_000_000;
const MAX_PROBES_PER_TICK: usize = 8;
pub const T_PROBE: u32 = 4;

/// Only probe links for which the platform supplied an advertised prefix.
/// Tier-1 never fails under the rules, and probing it incurs unnecessary fees.
fn targets(info: &wire::A4InfoW, switch: u32) -> BTreeMap<u16, u32> {
    let mut out = BTreeMap::new();
    for r in &info.routes {
        if r.switch == switch && r.rel != wire::A4_TIER1 && r.len > 0 {
            out.entry(r.port)
                .or_insert(if r.len == 32 { r.addr } else { r.addr | 1 });
        }
    }
    out
}

pub fn configure(setup: &mut ProgramSetup, info: &wire::A4InfoW, me: u32, ports: &[u16]) {
    let internal = crate::router::internal_ports(info, me);
    let peers = crate::heartbeat::ports(info, me);
    crate::heartbeat::configure(setup, peers.len());
    // Reject lookalike control traffic at foreign/customer ingress before it
    // can occupy the punt pipe. Protocol key includes the actual ingress port.
    for &port in ports {
        for proto in [
            crate::router::PROTO_HELLO,
            crate::control::PROTO_LSA,
            PROTO_PROBE,
            PROTO_STATUS,
        ] {
            let key = ((port as u64) << 8) | proto as u64;
            let action = if proto == crate::router::PROTO_HELLO && peers.contains_key(&port) {
                TableAction::SetMeta {
                    key: wire::MetaKeyW(crate::heartbeat::META),
                    value: (1 << 16) | (peers.keys().position(|p| *p == port).unwrap() as u64 + 1),
                }
            } else if !internal.contains(&port) {
                TableAction::Drop
            } else if proto == PROTO_PROBE {
                TableAction::SetMeta {
                    key: wire::MetaKeyW(10),
                    value: 1,
                }
            } else {
                TableAction::Punt {
                    reason: PuntReason::Custom(proto as u32),
                }
            };
            setup.add_entry(
                crate::router::T_PROTO,
                TableEntry {
                    id: wire::EntryIdW(1 + key),
                    key,
                    prefix_len: 64,
                    priority: 0,
                    action,
                },
            );
        }
    }
    let mut id = 1;
    for ingress in internal {
        for port in targets(info, me).keys() {
            setup.add_entry(
                T_PROBE,
                TableEntry {
                    id: wire::EntryIdW(id),
                    key: ((*port as u64) << 16) | ingress as u64,
                    prefix_len: 64,
                    priority: 0,
                    action: TableAction::SetEgress {
                        port: wire::PortIdW(*port),
                    },
                },
            );
            id += 1;
        }
    }
}

struct Job {
    via: u16,
    far: (u32, u16),
    target_port: u16,
    destination: u32,
    last_sent: Option<u64>,
}
pub struct Border {
    last_seen: BTreeMap<u16, u64>,
    local_down: BTreeSet<u16>,
    remote: BTreeMap<u32, (u64, BTreeSet<u16>)>,
    jobs: Vec<Job>,
    cursor: usize,
    seq: u64,
    last_advertised: Option<u64>,
    helper_dead: BTreeMap<u16, u64>,
    helper_since: Option<u64>,
    refresh_ns: u64,
    rejected_replies: u32,
    rejected_statuses: u32,
    rtts: crate::border_rtt::BorderRtts,
    heartbeats: BTreeMap<u16, u64>,
    down_since: BTreeMap<u16, u64>,
    admissions: BTreeMap<u16, (u64, u64)>,
    fast_down: BTreeSet<u16>,
}

impl Border {
    pub fn new(info: &wire::A4InfoW, me: u32) -> Self {
        let mut jobs = Vec::new();
        let mut helper_dead = BTreeMap::new();
        for link in &info.internal {
            let (via, neighbour, far_port) = if link.a == me {
                (link.a_port, link.b, link.b_port)
            } else if link.b == me {
                (link.b_port, link.a, link.a_port)
            } else {
                continue;
            };
            // Four complete probe sweeps plus the baseline network allowance.
            // A busy helper serving several purchased far switches must not
            // make healthy borders flap merely because its round-robin grew.
            let load: usize = info
                .internal
                .iter()
                .filter_map(|l| {
                    if l.a == neighbour {
                        Some(l.b)
                    } else if l.b == neighbour {
                        Some(l.a)
                    } else {
                        None
                    }
                })
                .map(|s| targets(info, s).len())
                .sum();
            let sweep = load.div_ceil(MAX_PROBES_PER_TICK) as u64 * crate::control::TICK_NS;
            helper_dead.insert(via, DEAD_NS.max(sweep.saturating_mul(4)));
            for (target_port, destination) in targets(info, neighbour) {
                jobs.push(Job {
                    via,
                    far: (neighbour, far_port),
                    target_port,
                    destination,
                    last_sent: None,
                });
            }
        }
        Self {
            last_seen: targets(info, me).keys().map(|&p| (p, 0)).collect(),
            local_down: BTreeSet::new(),
            remote: BTreeMap::new(),
            jobs,
            cursor: 0,
            seq: 0,
            last_advertised: None,
            helper_dead,
            helper_since: Some(0),
            refresh_ns: crate::control::refresh_period(info).max(REFRESH_NS),
            rejected_replies: 0,
            rejected_statuses: 0,
            rtts: Default::default(),
            heartbeats: BTreeMap::new(),
            down_since: BTreeMap::new(),
            admissions: BTreeMap::new(),
            fast_down: BTreeSet::new(),
        }
    }

    /// Record actual local-budget admissions, and tell the adjacent border
    /// switch that its helper really admitted a probe. This is not wire delivery.
    pub fn admitted(&mut self, actions: &[Action], now: u64) -> Vec<Action> {
        let mut out = vec![];
        for action in actions {
            if let Action::InjectPacket { port, ip_src, ip_dst, ip_proto, .. } = action {
                if *ip_proto != PROTO_PROBE {
                    continue;
                }
                if let Some(job) = self
                    .jobs
                    .iter()
                    .find(|j| j.via == port.0 && (j.target_port as u32) << 16 == *ip_src && j.destination == *ip_dst)
                {
                    self.rtts.probe_sent(job.far.0, job.target_port);
                    let mut payload = vec![2];
                    payload.extend(job.target_port.to_le_bytes());
                    payload.extend(now.to_le_bytes());
                    out.push(actions::inject_packet(job.via, 0, crate::router::CTRL_IP, PROTO_STATUS, 1, payload));
                }
            }
        }
        out
    }

    fn recover(&mut self, port: u16, now: u64) -> bool {
        if !self.local_down.contains(&port) {
            return false;
        }
        let since = self.down_since.get(&port).copied().unwrap_or(0);
        let probe = self.last_seen.get(&port).copied().unwrap_or(0);
        if probe < since
            || (self.heartbeats.contains_key(&port) && now.saturating_sub(probe) >= crate::heartbeat::DEAD_NS)
        {
            return false;
        }
        if self.heartbeats.get(&port).is_some_and(|h| *h < since || now.saturating_sub(*h) >= crate::heartbeat::DEAD_NS)
        {
            return false;
        }
        self.down_since.remove(&port);
        self.fast_down.remove(&port);
        self.local_down.remove(&port)
    }

    pub fn heartbeat_update(
        &mut self,
        info: &wire::A4InfoW,
        me: u32,
        now: u64,
        heartbeats: BTreeMap<u16, u64>,
    ) -> (Vec<Action>, bool) {
        self.heartbeats = heartbeats;
        let mut out = vec![];
        let ports: Vec<_> = self.local_down.iter().copied().collect();
        for port in ports {
            if self.recover(port, now) {
                out.push(actions::link_up(port));
            }
        }
        let changed = !out.is_empty();
        if changed {
            out.extend(self.advertise(info, me, now));
        }
        (out, changed)
    }

    pub fn evidence(&self, now: u64) -> Vec<crate::snapshot::Entry> {
        self.last_seen
            .iter()
            .map(|(&port, &probe)| {
                let (prev, last) = self.admissions.get(&port).copied().unwrap_or_default();
                crate::snapshot::Entry {
                    key: vec![port as u64],
                    cumulative: vec![
                        probe / 1_000_000,
                        prev / 1_000_000,
                        last / 1_000_000,
                        self.local_down.contains(&port) as u64,
                        self.fast_down.contains(&port) as u64,
                        self.helper_since.is_some() as u64,
                        self.down_since.get(&port).copied().unwrap_or(0) / 1_000_000,
                        now.saturating_sub(probe) / 1_000_000,
                    ],
                    extra: vec![],
                }
            })
            .collect()
    }

    pub fn down(&self, me: u32) -> BTreeSet<(u32, u16)> {
        self.local_down
            .iter()
            .map(|&p| (me, p))
            .chain(
                self.remote
                    .iter()
                    .flat_map(|(&s, (_, ports))| ports.iter().map(move |&p| (s, p))),
            )
            .collect()
    }

    /// False while this switch has borders to probe but no live helper.
    pub fn measured(&self) -> bool {
        self.last_seen.is_empty() || self.helper_since.is_some()
    }

    /// Invalid trace replies and statuses since the last call.
    pub fn take_rejected(&mut self) -> (u32, u32) {
        let taken = (self.rejected_replies, self.rejected_statuses);
        (self.rejected_replies, self.rejected_statuses) = (0, 0);
        taken
    }

    /// The diary's border_rtt record, restarting the per-snapshot max.
    pub fn take_rtt(&mut self) -> Vec<crate::snapshot::Entry> {
        self.rtts.snapshot()
    }

    fn flood(info: &wire::A4InfoW, me: u32, payload: Vec<u8>, except: Option<u16>) -> Vec<Action> {
        crate::router::internal_ports(info, me)
            .into_iter()
            .filter(|p| Some(*p) != except)
            .map(|p| actions::inject_packet(
                    p,
                    me,
                    crate::router::CTRL_IP,
                    PROTO_STATUS,
                    1,
                    payload.clone(),
                ))
            .collect()
    }

    fn advertise(&mut self, info: &wire::A4InfoW, me: u32, now: u64) -> Vec<Action> {
        self.seq += 1;
        self.last_advertised = Some(now);
        let mut bytes = vec![1];
        bytes.extend(me.to_le_bytes());
        bytes.extend(self.seq.to_le_bytes());
        for port in &self.local_down {
            bytes.extend(port.to_le_bytes());
        }
        Self::flood(info, me, bytes, None)
    }

    pub fn tick(
        &mut self,
        info: &wire::A4InfoW,
        me: u32,
        now: u64,
        internal_down: &BTreeSet<(u32, u16)>,
    ) -> (Vec<Action>, bool) {
        // A hub with no live internal helper cannot measure its borders.
        // Silence then is unknown, not evidence that all borders failed.
        let timeout = info
            .internal
            .iter()
            .filter(|l| {
                (l.a == me || l.b == me)
                    && !internal_down.contains(&(l.a, l.a_port))
                    && !internal_down.contains(&(l.b, l.b_port))
            })
            .filter_map(|l| self.helper_dead
                    .get(&if l.a == me { l.a_port } else { l.b_port })
                    .copied())
            .min();
        let mut changed = false;
        if let Some(timeout) = timeout {
            let since = *self.helper_since.get_or_insert(now);
            for (&port, &seen) in &self.last_seen {
                if now.saturating_sub(seen.max(since)) > timeout {
                    if self.local_down.insert(port) {
                        self.down_since.insert(port, now);
                        changed = true;
                    }
                }
            }
        } else {
            self.helper_since = None;
        }
        if let Some(timeout) = timeout {
            // Large helper sweeps retain their sweep-aware timeout. Receipt of
            // two actual budget admissions is needed; scheduled probes are not evidence.
            if timeout <= DEAD_NS
                && self.helper_since.is_some_and(|t| now.saturating_sub(t) >= crate::heartbeat::DEAD_NS)
            {
                for (&port, &seen) in &self.last_seen {
                    let silent =
                        self.heartbeats.get(&port).is_some_and(|h| now.saturating_sub(*h) >= crate::heartbeat::DEAD_NS);
                    let measured = self.admissions.get(&port).is_some_and(|&(prev, last)| {
                        prev > seen && last > prev && now.saturating_sub(last) <= crate::heartbeat::PERIOD_NS
                    });
                    if silent
                        && seen > 0
                        && now.saturating_sub(seen) >= crate::heartbeat::DEAD_NS
                        && measured
                        && self.local_down.insert(port)
                    {
                        self.down_since.insert(port, now);
                        self.fast_down.insert(port);
                        changed = true;
                    }
                }
            }
        }
        let mut out = Vec::new();
        if !self.last_seen.is_empty()
            && (changed
                || self
                    .last_advertised
                    .is_none_or(|t| now.saturating_sub(t) >= self.refresh_ns))
        {
            out.extend(self.advertise(info, me, now));
        }
        let mut sent = 0;
        for _ in 0..self.jobs.len() {
            let at = self.cursor;
            self.cursor = (self.cursor + 1) % self.jobs.len();
            let job = &mut self.jobs[at];
            if internal_down.contains(&(me, job.via))
                || internal_down.contains(&job.far)
                || job
                    .last_sent
                    .is_some_and(|t| now.saturating_sub(t) < PERIOD_NS)
            {
                continue;
            }
            out.push(actions::inject_packet(
                job.via,
                (job.target_port as u32) << 16,
                job.destination,
                PROTO_PROBE,
                1,
                vec![],
            ));
            job.last_sent = Some(now);
            sent += 1;
            if sent == MAX_PROBES_PER_TICK {
                break;
            }
        }
        (out, changed)
    }

    pub fn receive(
        &mut self,
        info: &wire::A4InfoW,
        me: u32,
        ev: &PuntEvent,
    ) -> (Vec<Action>, bool) {
        if ev.reason == PuntReason::Custom(0xffff_fffe) && ev.ip_proto == 254 {
            let Ok(reply) = postcard::from_bytes::<wire::TraceReplyW>(&ev.payload) else {
                self.rejected_replies += 1;
                return (vec![], false);
            };
            // Only our one-hop probe shape confirms adjacency. Never inspect
            // or use a foreign internal path from an unsolicited trace.
            if reply.mark_switch != me
                || reply.mark_port != ev.ingress_port
                || reply.delivered
                || reply.drop_reason != 1
                || reply.hops.len() != 2
                || reply.hops[0].switch_id != me
                || info.switches.contains(&reply.hops[1].switch_id)
                || reply.hops[0].arrived_at_ns > reply.hops[1].arrived_at_ns
                || reply.hops[1].arrived_at_ns > ev.now_ns
                || ev.now_ns.saturating_sub(reply.hops[0].arrived_at_ns) > DEAD_NS
            {
                self.rejected_replies += 1;
                return (vec![], false);
            }
            let Some(seen) = self.last_seen.get_mut(&ev.ingress_port) else {
                self.rejected_replies += 1;
                return (vec![], false);
            };
            *seen = (*seen).max(reply.hops[0].arrived_at_ns);
            self.rtts.reply(
                me,
                ev.ingress_port,
                ev.arrived_ns.saturating_sub(reply.hops[0].arrived_at_ns),
            );
            let changed = self.recover(ev.ingress_port, ev.now_ns);
            let mut out = if changed {
                vec![actions::link_up(ev.ingress_port)]
            } else {
                vec![]
            };
            if changed {
                out.extend(self.advertise(info, me, ev.now_ns));
            }
            return (out, changed);
        }
        if ev.ip_proto != PROTO_STATUS {
            return (vec![], false);
        }
        let b = &ev.payload;
        if b.first() == Some(&2) {
            if b.len() != 11 || !crate::router::internal_ports(info, me).contains(&ev.ingress_port) {
                self.rejected_statuses += 1;
                return (vec![], false);
            }
            let port = u16::from_le_bytes(b[1..3].try_into().unwrap());
            let sent = u64::from_le_bytes(b[3..11].try_into().unwrap());
            if !self.last_seen.contains_key(&port)
                || sent > ev.now_ns
                || ev.now_ns.saturating_sub(sent) >= crate::heartbeat::DEAD_NS
            {
                self.rejected_statuses += 1;
                return (vec![], false);
            }
            let pair = self.admissions.entry(port).or_default();
            if sent > pair.1 {
                *pair = (pair.1, sent);
            }
            return (vec![], false);
        }
        if !crate::router::internal_ports(info, me).contains(&ev.ingress_port)
            || b.len() < 13
            || b[0] != 1
            || (b.len() - 13) % 2 != 0
        {
            self.rejected_statuses += 1;
            return (vec![], false);
        }
        let origin = u32::from_le_bytes(b[1..5].try_into().unwrap());
        let seq = u64::from_le_bytes(b[5..13].try_into().unwrap());
        if !info.switches.contains(&origin) {
            self.rejected_statuses += 1;
            return (vec![], false);
        }
        // Our own echo and flooded duplicates are expected, not rejections.
        if origin == me || self.remote.get(&origin).is_some_and(|(old, _)| *old >= seq) {
            return (vec![], false);
        }
        let ports: BTreeSet<_> = b[13..]
            .chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect();
        let eligible = targets(info, origin);
        if ports.iter().any(|p| !eligible.contains_key(p)) {
            self.rejected_statuses += 1;
            return (vec![], false);
        }
        let changed = self
            .remote
            .get(&origin)
            .is_none_or(|(_, old)| old != &ports);
        self.remote.insert(origin, (seq, ports));
        (
            Self::flood(info, me, b.clone(), Some(ev.ingress_port)),
            changed,
        )
    }
}
