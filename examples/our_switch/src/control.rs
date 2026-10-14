//! The control plane's view of its own ports: greetings, liveness, link
//! declarations, customer discovery, and the advertisement flood; and the
//! traffic-engineering handshake that rides on it (PLAN_TE.md T4c): where
//! our own customers' paths go, when to start tagging them, and which
//! paths through us have landed.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use crate::OurSwitch;
use crate::dataplane::{
    DEST_SLOT_OFFSET, PROTO_BYTES, PROTO_GREETING, PROTO_LSA, T_CUST, TAGGABLE_SLOTS, cust_entry, tag_id,
};
use crate::lsa::{self, Lsa, Row};
use crate::routes;
use crate::te;

/// The clock, which is also the greeting cadence. The real period is about
/// 12 ms: re-arming the timer is itself an action and lands 2 ms late.
pub(crate) const TICK_NS: u64 = 10_000_000;

/// How many greeting periods a neighbour may miss before we call its port
/// dead -- and declare it dead with `link_down`, which on a world where no
/// link fails is a floor failure by itself. A greeting now waits behind up
/// to one DRR round (about 20 ms on a 2 Mbit/s link), so the A1 value of 3
/// is too tight; 10 leaves room for several rounds and a lost greeting.
pub(crate) const DEAD_AFTER_TICKS: u64 = 10;

/// Periodic re-origination. Not ageing and not liveness: it only covers an
/// advertisement lost to a drop, and resynchronises the two sides of a
/// healed partition. Phase-offset per switch so a hub never takes every
/// neighbour's refresh in the same tick.
const LSA_REFRESH_TICKS: u32 = 100;

/// The sequence number bounds the flood, not the TTL, so this only has to
/// exceed the diameter.
const LSA_TTL: u8 = 255;

/// Where advertisements are addressed. Nothing routes it; the protocol
/// table punts it before the route lookup.
const LSA_DST_IP: u32 = 0x0000_0000;

/// A source address gives an address, not a mask. Every world hands each
/// customer a /24.
const CUSTOMER_PREFIX_LEN: u8 = 24;

/// How long an action takes to land in the data plane after the call that
/// returned it (docs/a2-floors.md:186). A path is acknowledged only once
/// its entries are older than this.
const ACTION_LATENCY_NS: u64 = 2_000_000;

/// How often every switch floods its per-customer byte totals: every 30
/// ticks, nominally 300 ms and about 360 ms in practice (see `TICK_NS`).
/// Phase-offset per switch like the LSA refresh.
const BYTES_REPORT_TICKS: u32 = 30;

/// A byte report carries everything in its header, so the simlog's ingress
/// frames (which omit payloads) show it: `ip_src` is the customer prefix
/// with the origin switch id in the host byte, `ip_dst` is the running
/// total, TTL is 1 and each hop's controller re-floods it. The host byte
/// is free because every prefix is a /24 and switch ids stay below 256
/// (109 is the largest in any practice world).
const ORIGIN_MASK: u32 = 0xff;
const _: () = assert!(CUSTOMER_PREFIX_LEN == 24);

/// What is on the far side of a port, as far as we can tell. A port we
/// have heard nothing on yet is simply absent from `ports`.
pub(crate) enum Port {
    /// Customer traffic has arrived here and no greeting ever has.
    Customer,
    /// A switch greets us on this port.
    Switch(Link),
}

/// A switch-facing port.
pub(crate) struct Link {
    /// The switch id on the far side, from the greeting payload.
    pub(crate) neighbour: u32,
    pub(crate) last_greeting_ns: u64,
    /// The neighbour has missed `DEAD_AFTER_TICKS` greetings and we have
    /// declared the link down. Cleared, and declared up, by the next greeting.
    pub(crate) down: bool,
}

/// The path of one of our own customers, as we advertise it. Generations
/// are serial: a new one is advertised only once the data plane tags with
/// the last (PLAN_TE.md C21, without its drain timer).
#[derive(Default)]
pub(crate) struct OwnPath {
    pub(crate) gen_tagged: u8,
    pub(crate) gen_advertised: u8,
    pub(crate) path: Vec<u32>,
}

/// The generation after `g`, skipping 0, which means "none".
fn next_gen(g: u8) -> u8 {
    g.checked_add(1).unwrap_or(1)
}

/// A prefix we originate, and the cable its customer hangs off.
pub(crate) struct MyPrefix {
    pub(crate) addr: u32,
    pub(crate) len: u8,
    pub(crate) port: u16,
}

pub(crate) fn mask_addr(ip: u32, len: u8) -> u32 {
    match len {
        0 => 0,
        32.. => ip,
        _ => ip & (!0u32 << (32 - len)),
    }
}

impl OurSwitch {
    /// A source address nobody routes, distinct per switch.
    fn control_src_ip(&self) -> u32 {
        0xa9fe_0000 | (self.switch_id & 0xffff)
    }

    /// A port an advertisement leaves by: anything but a customer's port or
    /// a dead link. A port nothing has been heard on counts, since at t=0
    /// that is every port we have.
    fn floods_to(&self, port: u16) -> bool {
        match self.ports.get(&port) {
            Some(Port::Customer) => false,
            Some(Port::Switch(link)) => !link.down,
            None => true,
        }
    }

    /// Live switch-facing ports and the neighbour on each, in port order.
    fn live_links(&self) -> impl Iterator<Item = (u16, u32)> + '_ {
        self.ports.iter().filter_map(|(&port, p)| match p {
            Port::Switch(link) if !link.down => Some((port, link.neighbour)),
            _ => None,
        })
    }

    /// Our own adjacency, computed rather than stored, so what we flood and
    /// what we route with cannot drift apart.
    pub(crate) fn live_neighbours(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.live_links().map(|(_, n)| n).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Which cable leads to `id`: the lowest such port, so the answer is a
    /// function of the topology rather than of arrival order.
    pub(crate) fn neighbour_port(&self, id: u32) -> Option<u16> {
        self.live_links().find(|&(_, n)| n == id).map(|(port, _)| port)
    }

    /// Mark every port whose neighbour has gone quiet, declare it down, and
    /// say whether any changed. A port that never greeted (a customer's) is
    /// never reaped, so it can never be declared down either.
    pub(crate) fn reap_dead_ports(&mut self, now_ns: u64, out: &mut Vec<Action>) -> bool {
        let deadline = now_ns.saturating_sub(DEAD_AFTER_TICKS * TICK_NS);
        let mut changed = false;
        for (&port, p) in self.ports.iter_mut() {
            let Port::Switch(link) = p else { continue };
            if !link.down && link.last_greeting_ns < deadline {
                link.down = true;
                // No link fails in A2, so every one of these fails F3. It is
                // here because it is what the control plane concluded.
                out.push(actions::link_down(port));
                changed = true;
            }
        }
        if changed {
            self.lsa_dirty = true;
            self.spf_dirty = true;
            self.te_dirty = true;
        }
        changed
    }

    /// Say hello on every cable, forever, dead ones included: a greeting
    /// arriving is the only way we find out a link is back. Its `ip_dst`
    /// names the `A_BYTES` slot the neighbour's data plane should send back,
    /// one slot per tick in rotation: the byte counts 0..=customers (0 is
    /// the T_CUST miss bucket), then the destinations at
    /// `DEST_SLOT_OFFSET`.., so each is read every `2 (customers + 1)` ticks.
    pub(crate) fn greet(&self, out: &mut Vec<Action>) {
        let payload = self.switch_id.to_le_bytes().to_vec();
        let n = self.customers.len() as u32 + 1;
        let i = self.tick % (2 * n);
        let slot = if i < n { i } else { DEST_SLOT_OFFSET + i - n };
        for &port in &self.local_ports {
            out.push(actions::inject_packet(port, self.control_src_ip(), slot, PROTO_GREETING, 1, payload.clone()));
        }
    }

    /// At most one origination per tick: when something changed, or when the
    /// refresh is due. At t=0 every first greeting lands within microseconds
    /// of the others, and originating on each would flood once per cable.
    pub(crate) fn advertise_if_due(&mut self, out: &mut Vec<Action>) {
        self.tick = self.tick.wrapping_add(1);
        let refresh_due = self.tick.wrapping_add(self.switch_id) % LSA_REFRESH_TICKS == 0;
        if self.lsa_dirty || refresh_due {
            self.originate(out);
        } else {
            self.flush_owed_lsa(out);
        }
    }

    /// Every `BYTES_REPORT_TICKS`, flood what the data plane has counted
    /// for each customer: one header-only packet per customer per port.
    /// The totals come from `Load::bytes`, so each is as old as the last
    /// greeting that read its slot (up to one rotation). Slot 0, the
    /// T_CUST miss bucket, has no prefix and is not reported. At most
    /// 64 x 20 bytes per port, which q0 (4 x 1000 bytes) absorbs.
    pub(crate) fn broadcast_bytes_if_due(&mut self, now_ns: u64, out: &mut Vec<Action>) {
        if self.tick.wrapping_add(self.switch_id) % BYTES_REPORT_TICKS != 0 {
            return;
        }
        let me = self.switch_id;
        let reports: Vec<(u32, u32)> = self
            .load
            .bytes
            .iter()
            .filter_map(|(&slot, &(_, total))| {
                let c = self.customers.get(slot.checked_sub(1)? as usize)?;
                Some((c.prefix_addr & !ORIGIN_MASK, total))
            })
            .collect();
        for (prefix, total) in reports {
            self.load.record_report(me, prefix, now_ns, total);
            for &port in &self.local_ports {
                if self.floods_to(port) {
                    out.push(bytes_report(port, me, prefix, total));
                }
            }
        }
    }

    /// Someone's byte report about one customer. Kept if it says more than
    /// we have from that switch, and then re-flooded everywhere but back
    /// where it came from; a repeat, or our own come around a ring, stops.
    pub(crate) fn on_bytes_report(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        let origin = ev.ip_src & ORIGIN_MASK;
        let prefix = ev.ip_src & !ORIGIN_MASK;
        if origin == self.switch_id || !self.load.record_report(origin, prefix, ev.now_ns, ev.ip_dst) {
            return;
        }
        for &port in &self.local_ports {
            if port != ev.ingress_port && self.floods_to(port) {
                out.push(bytes_report(port, origin, prefix, ev.ip_dst));
            }
        }
    }

    /// Send our own advertisement. The only place the sequence number moves.
    fn originate(&mut self, out: &mut Vec<Action>) {
        self.my_seq = self.my_seq.wrapping_add(1);
        self.lsa_dirty = false;
        // A fresh origination supersedes whatever copies were still owed.
        self.lsa_owed = self.local_ports.iter().copied().filter(|&p| self.floods_to(p)).collect();
        self.flush_owed_lsa(out);
    }

    /// Send our current advertisement on every port still owed one, as far
    /// as this call's output budget allows; the rest wait for the next tick.
    /// A 23-port hub's advertisement with capacities no longer fits in one
    /// call (C25). A late copy is covered by the strictly-newer rule and the
    /// refresh, unlike a copy the host would reject the whole call over.
    pub(crate) fn flush_owed_lsa(&mut self, out: &mut Vec<Action>) {
        if self.lsa_owed.is_empty() {
            return;
        }
        let me = Lsa {
            seq: self.my_seq,
            neighbours: self.live_capacities().into_iter().collect(),
            prefixes: self.my_prefixes.iter().map(|p| (p.addr, p.len)).collect(),
            rows: self.own_rows(),
            placed: self.placed.iter().copied().collect(),
        };
        let payload = lsa::encode(self.switch_id, &me);
        let mut used: usize = out.iter().map(routes::action_len).sum::<usize>() + routes::OUT_RESERVE;
        let owed: Vec<u16> = self.lsa_owed.iter().copied().collect();
        for port in owed {
            let copy = actions::inject_packet(port, self.control_src_ip(), LSA_DST_IP, PROTO_LSA, LSA_TTL, payload.clone());
            let n = routes::action_len(&copy);
            if used + n > routes::OUT_BUDGET {
                return;
            }
            used += n;
            out.push(copy);
            self.lsa_owed.remove(&port);
        }
    }

    pub(crate) fn on_greeting(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        // Our data plane stored slot `ip_dst` of `A_BYTES` in `ip_src`: a
        // byte count, or a customer's last destination. Out of range means
        // the sender asked for nothing we keep.
        let customers = self.customers.len() as u32;
        if ev.ip_dst <= customers {
            self.load.record_bytes(ev.ip_dst, ev.now_ns, ev.ip_src);
        } else if let Some(slot @ 1..) = ev.ip_dst.checked_sub(DEST_SLOT_OFFSET).filter(|&s| s <= customers) {
            self.record_dest(slot, mask_addr(ev.ip_src, CUSTOMER_PREFIX_LEN));
        }
        let Some(b) = ev.payload.get(..4) else { return };
        let neighbour = u32::from_le_bytes(b.try_into().unwrap());
        let port = ev.ingress_port;
        let link = Link { neighbour, last_greeting_ns: ev.now_ns, down: false };

        let old = match self.ports.insert(port, Port::Switch(link)) {
            Some(Port::Switch(old)) => Some(old),
            // We took this for a customer's port, but a switch is on it whose
            // greeting arrived late. Give back what we claimed from it before
            // we advertise it; `reconcile`, later in this call, fixes routes.
            Some(Port::Customer) => {
                self.my_prefixes.retain(|p| p.port != port);
                None
            }
            None => None,
        };
        let was_down = old.as_ref().is_some_and(|l| l.down);

        // The first greeting ever, or the first after a reap: say so, once.
        if old.as_ref().is_none_or(|l| l.down) {
            out.push(actions::link_up(port));
        }
        if was_down || old.map(|l| l.neighbour) != Some(neighbour) {
            self.lsa_dirty = true;
            self.spf_dirty = true;
            self.te_dirty = true;
        }
        if was_down {
            // The cable is back. Originate now rather than on the tick: this
            // call carries no other flood, and traffic to the far side is
            // being dropped until we do.
            self.originate(out);
        }
    }

    /// Someone else's advertisement.
    pub(crate) fn on_lsa(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        let Some((origin, lsa)) = lsa::decode(&ev.payload) else { return };
        // Our own, come back around a ring.
        if origin == self.switch_id {
            return;
        }
        // Strictly newer, or nothing. This is what makes the flood
        // terminate: one origination crosses each link at most once.
        if self.lsdb.get(&origin).is_some_and(|old| lsa.seq <= old.seq) {
            return;
        }
        self.lsdb.insert(origin, lsa);
        self.spf_dirty = true;
        self.te_dirty = true;

        // Forward the bytes unchanged, everywhere but back where they came
        // from. Deliberately outside the route diff's budget guard: a route
        // that does not fit is retried next tick, but a flood copy that does
        // not fit is a neighbour that never hears this advertisement.
        if ev.ip_ttl > 0 {
            for &port in &self.local_ports {
                if port != ev.ingress_port && self.floods_to(port) {
                    out.push(actions::inject_packet(port, ev.ip_src, LSA_DST_IP, PROTO_LSA, ev.ip_ttl, ev.payload.clone()));
                }
            }
        }
    }

    /// A customer packet the route table had no answer for. Its source
    /// address is the only thing that ever tells us a customer exists.
    pub(crate) fn on_data(&mut self, ev: &PuntEvent) {
        if !matches!(ev.reason, PuntReason::NoRoute) {
            return;
        }
        let port = ev.ingress_port;
        // A switch is on this port, so the sender lives further away. Without
        // this, every switch on the path would claim the source's /24.
        if let Some(Port::Switch(_)) = self.ports.get(&port) {
            return;
        }
        self.ports.insert(port, Port::Customer);
        let addr = mask_addr(ev.ip_src, CUSTOMER_PREFIX_LEN);
        if addr == 0 || self.my_prefixes.iter().any(|p| p.addr == addr) {
            return;
        }
        self.my_prefixes.push(MyPrefix { addr, len: CUSTOMER_PREFIX_LEN, port });
        self.lsa_dirty = true;
        self.spf_dirty = true;
        self.te_dirty = true;
    }
}

/// One byte report on the wire. TTL 1: the next hop's controller carries
/// it on, as with `load_report`'s flood.
fn bytes_report(port: u16, origin: u32, prefix: u32, total: u32) -> Action {
    actions::inject_packet(port, prefix | (origin & ORIGIN_MASK), total, PROTO_BYTES, 1, Vec::new())
}

/// Traffic engineering: the owner's half (place, advertise, confirm, tag)
/// and every switch's half (acknowledge what has landed). PLAN_TE.md T4c.
impl OurSwitch {
    /// Our live neighbours and each link's capacity in whole Mbit/s, as
    /// advertised. Both ends of a link have the same capacity
    /// (src/floors.rs:901-905), and the placement reads ours at the same
    /// rounding as everyone else's, so every switch sees the same graph.
    pub(crate) fn live_capacities(&self) -> BTreeMap<u32, u16> {
        let mut m = BTreeMap::new();
        for (port, nbr) in self.live_links() {
            let bps = self.load.port_capacity.get(&port).copied().unwrap_or(0);
            m.entry(nbr).or_insert((bps / 1_000_000).min(u16::MAX as u64) as u16);
        }
        m
    }

    /// Customer `slot` (contract index + 1) is ours: its prefix is one we
    /// originate.
    fn owns(&self, slot: u32) -> bool {
        let Some(c) = slot.checked_sub(1).and_then(|i| self.customers.get(i as usize)) else { return false };
        let addr = mask_addr(c.prefix_addr, c.prefix_len);
        self.my_prefixes.iter().any(|p| p.addr == addr)
    }

    /// Keep a destination the data plane learned. A new one for our own
    /// customer is news for every switch's placement.
    fn record_dest(&mut self, slot: u32, dest: u32) {
        if dest == 0 || self.load.dest.insert(slot, dest) == Some(dest) {
            return;
        }
        if self.owns(slot) {
            self.lsa_dirty = true;
            self.te_dirty = true;
        }
    }

    /// The rows we advertise: one per customer of ours that can be tagged,
    /// with what we know of its destination and path.
    pub(crate) fn own_rows(&self) -> Vec<Row> {
        (1..=self.customers.len().min(TAGGABLE_SLOTS as usize) as u8)
            .filter(|&slot| self.owns(slot as u32))
            .map(|slot| {
                let p = self.own_paths.get(&slot);
                Row {
                    slot,
                    dest: self.load.dest.get(&(slot as u32)).copied().unwrap_or(0),
                    gen_tagged: p.map_or(0, |p| p.gen_tagged),
                    gen_advertised: p.map_or(0, |p| p.gen_advertised),
                    path: p.map_or(Vec::new(), |p| p.path.clone()),
                }
            })
            .collect()
    }

    /// Every row anyone advertises, ours included, with its owner.
    pub(crate) fn all_rows(&self) -> Vec<(u32, Row)> {
        let mut rows: Vec<(u32, Row)> = self.own_rows().into_iter().map(|r| (self.switch_id, r)).collect();
        for (&origin, l) in &self.lsdb {
            rows.extend(l.rows.iter().map(|r| (origin, r.clone())));
        }
        rows
    }

    /// The switch a prefix hangs off: us, or the lowest origin advertising it.
    fn origin_of(&self, prefix: u32) -> Option<u32> {
        if self.my_prefixes.iter().any(|p| p.addr == prefix) {
            return Some(self.switch_id);
        }
        self.lsdb.iter().find(|(_, l)| l.prefixes.iter().any(|&(a, _)| a == prefix)).map(|(&o, _)| o)
    }

    /// Run the grader's placement over what the database says, and move any
    /// of our own customers whose path changed onto a new generation. Only
    /// when something it reads changed; a customer whose last generation is
    /// still unconfirmed waits, and the placement is retried next tick.
    pub(crate) fn place(&mut self) {
        if !self.te_dirty {
            return;
        }
        self.te_dirty = false;
        let me = self.switch_id;

        // Each switch's own account of its neighbours; an edge counts only
        // if both ends name each other, as in the route search.
        let mut named: BTreeMap<u32, BTreeMap<u32, u16>> =
            self.lsdb.iter().map(|(&o, l)| (o, l.neighbours.iter().copied().collect())).collect();
        named.insert(me, self.live_capacities());
        let mut adj: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut cap_bps: BTreeMap<(u32, u32), u64> = BTreeMap::new();
        for (&u, nbrs) in &named {
            for (&v, &mbps) in nbrs {
                if named.get(&v).is_some_and(|back| back.contains_key(&u)) {
                    adj.entry(u).or_default().push(v);
                    cap_bps.insert((u, v), mbps as u64 * 1_000_000);
                }
            }
        }

        // Per contract row: the owner, the destination's switch, the ask.
        let customers: Vec<Option<(u32, u32, Option<u64>)>> = self
            .customers
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let slot = i as u32 + 1;
                let owner = self.origin_of(mask_addr(c.prefix_addr, c.prefix_len))?;
                let dest = if owner == me {
                    self.load.dest.get(&slot).copied()?
                } else {
                    self.lsdb.get(&owner)?.rows.iter().find(|r| r.slot as u32 == slot)?.dest
                };
                Some((owner, self.origin_of(dest)?, c.ask_bps))
            })
            .collect();

        let placed = te::placement(&te::TeInput { adj: &adj, cap_bps: &cap_bps, customers: &customers });
        for (i, path) in placed {
            let slot = i as u32 + 1;
            if slot > TAGGABLE_SLOTS as u32 || !self.owns(slot) || path.len() < 2 || path[0] != me {
                continue;
            }
            let own = self.own_paths.entry(slot as u8).or_default();
            if own.path == path {
                continue;
            }
            if own.gen_tagged != own.gen_advertised {
                self.te_dirty = true; // in flight; try again next tick
                continue;
            }
            own.gen_advertised = next_gen(own.gen_advertised);
            own.path = path;
            self.lsa_dirty = true;
            self.spf_dirty = true;
        }
    }

    /// Start tagging a customer with its advertised generation once every
    /// switch on the path, us included, says that generation's entries have
    /// landed. Re-installs its T_CUST entry under the tagged id; delete and
    /// install go out in the same call, so the classifier never misses.
    pub(crate) fn confirm_tags(&mut self, out: &mut Vec<Action>) {
        let me = self.switch_id;
        let mut confirmed = Vec::new();
        for (&slot, own) in &self.own_paths {
            if own.gen_tagged == own.gen_advertised {
                continue;
            }
            let ack = (me, slot, own.gen_advertised);
            let landed = |s: &u32| {
                if *s == me { self.placed.contains(&ack) } else { self.lsdb.get(s).is_some_and(|l| l.placed.contains(&ack)) }
            };
            if own.path.iter().all(landed) {
                confirmed.push(slot);
            }
        }
        for slot in confirmed {
            let own = self.own_paths.get_mut(&slot).expect("listed above");
            let i = slot as usize - 1;
            out.push(actions::delete_entry(T_CUST, tag_id(slot, own.gen_tagged)));
            out.push(actions::install_entry(T_CUST, cust_entry(i, &self.customers[i], tag_id(slot, own.gen_advertised))));
            own.gen_tagged = own.gen_advertised;
            self.lsa_dirty = true;
            // The previous generation becomes the one we drain.
            self.spf_dirty = true;
        }
    }

    /// Every (owner, slot, generation) whose advertised path runs through
    /// us. Our entries for it are in place whenever the route diff is
    /// clean.
    fn paths_through_me(&self) -> Vec<(u32, u8, u8)> {
        self.all_rows()
            .into_iter()
            .filter(|(_, r)| r.gen_advertised > 0 && r.dest != 0 && r.path.contains(&self.switch_id))
            .map(|(owner, r)| (owner, r.slot, r.gen_advertised))
            .collect()
    }

    /// After a route diff that ran to the end: note each path through us
    /// not yet acknowledged, with the time its actions went out, and forget
    /// acknowledgements for generations nobody advertises any more.
    pub(crate) fn note_placements(&mut self, now_ns: u64) {
        if self.spf_dirty {
            return;
        }
        let current = self.paths_through_me();
        let before = self.placed.len();
        self.placed.retain(|t| current.contains(t));
        self.pending.retain(|t, _| current.contains(t));
        if self.placed.len() != before {
            self.lsa_dirty = true;
        }
        for t in current {
            if !self.placed.contains(&t) {
                self.pending.entry(t).or_insert(now_ns);
            }
        }
    }

    /// Acknowledge, in our next advertisement, every path whose entries
    /// have had time to land.
    pub(crate) fn promote_placed(&mut self, now_ns: u64) {
        let landed: Vec<(u32, u8, u8)> =
            self.pending.iter().filter(|&(_, &t)| now_ns >= t + ACTION_LATENCY_NS).map(|(&k, _)| k).collect();
        for t in landed {
            self.pending.remove(&t);
            self.placed.insert(t);
            self.lsa_dirty = true;
        }
    }
}
