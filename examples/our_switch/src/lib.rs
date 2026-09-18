//! # our_switch — link-state routing (OSPF, cut down to what this simulator gives us)
//!
//! Every switch floods a description of *its own links* — who its live
//! neighbours are and which customer prefixes hang off it. Every switch ends
//! up holding the same graph, runs a shortest-path search over it rooted at
//! itself, and installs only which of its own cables to use. The route table
//! is a derived view of that database and nothing else writes to it.
//!
//! See DESIGN.md next to this file for the full reasoning. The short version
//! of the parts that are easy to get wrong:
//!
//! - **The bidirectional check is the whole design.** An edge A–B is only
//!   traversable if A's advertisement lists B *and* B's lists A. That one
//!   rule covers the window where one end has noticed a failure and the other
//!   has not, and it makes a partition come out right for free: when A–B is
//!   cut, A's own advertisement drops B, so A's search refuses to cross A–B
//!   even though A still holds B's stale advertisement forever. Everything
//!   past B leaves the tree and is withdrawn. No ageing, no MaxAge.
//! - **Unreachable prefixes are withdrawn.** The search is rerun from
//!   scratch, so a prefix whose origin has gone is simply absent from the
//!   answer and the diff deletes it. The packet then punts and is dropped
//!   rather than being forwarded into a dead cable, which is the difference
//!   between traffic the scorer excuses and traffic it charges to us.
//! - The controller cannot read register arrays back, and the data plane has
//!   neither an ingress-port field nor a clock. All per-port state therefore
//!   lives here, in ordinary Rust memory, fed by `PuntEvent`.
//! - An advertisement is re-flooded only when it carries a strictly newer
//!   sequence number. That is what makes the flood terminate: one origination
//!   crosses each link at most once, whatever the diameter.
//! - A link dying is noticed here, by a neighbour that stops greeting —
//!   `on_link_event` exists but the simulator never calls it.
//! - Nothing is known at t=0, so advertisements fire on change, not only on
//!   the timer. A purely periodic schedule converges after the scoring window
//!   has already opened.

use std::collections::BTreeMap;
use switch_program_sdk::*;

/// Table ids. These are ours to choose; the numbers just have to match
/// between `declare_table`, the pipeline text, and the installs.
const T_PROTO: u32 = 1;
const T_ROUTE: u32 = 2;

/// The declared size of the route table, and the ceiling the simulator
/// enforces per table. `compute_desired` trims to this, because a full table
/// refuses installs silently (`let _ = t.install(entry)` in src/switch.rs).
const ROUTE_TABLE_MAX: usize = 1024;

/// The IP protocol numbers our control traffic rides on. Customer traffic
/// uses proto 0, so anything else is ours.
const PROTO_GREETING: u8 = 89;
const PROTO_LSA: u8 = 90;

/// Where to address control packets. Nothing routes either of these; the
/// proto table catches the packets and punts them before the route lookup.
const CTRL_IP: u32 = 0xe000_0005; // 224.0.0.5
const LSA_DST_IP: u32 = 0x0000_0000;

/// The clock, which is also the greeting cadence and therefore the
/// granularity of both failure detection and link-restore detection.
const TICK_NS: u64 = 20_000_000; // 20 ms

/// How many greeting periods a neighbour may miss before we call its port
/// dead. Measured from the cut this is 40-80 ms, not a flat 60: the last
/// greeting landed somewhere in the 20 ms before the break, and the tick
/// that reaps is itself on a 20 ms grid. A false death would need a greeting
/// gap above 60 ms, against a worst-case queueing delay on a full 64 KB
/// queue of about half a millisecond, so there is no realistic false
/// positive here.
const DEAD_AFTER_TICKS: u64 = 3;

/// Periodic re-origination, as a number of ticks. This is not ageing and not
/// liveness — the bidirectional check does all the correctness work. It only
/// has to cover an advertisement lost to a queue drop, and resynchronise two
/// sides of a partition that has healed. The phase is offset per switch so a
/// hub never takes every neighbour's refresh in the same tick.
const LSA_REFRESH_TICKS: u32 = 50; // 50 * 20 ms = 1 s

/// Advertisements are no longer a distance metric — the sequence number
/// bounds the flood, not the TTL — so this only has to exceed the diameter.
const LSA_TTL: u8 = 255;

/// A source address tells us an address, not a mask. Every practice world
/// hands each app a /24, so that is the assumption.
const CUSTOMER_PREFIX_LEN: u8 = 24;

/// Clamp customer traffic to TTL 64 in the data plane. Off, because the
/// simulator already starts app traffic at 64 (`Packet::new`), so the stage
/// would never fire. Flip it to true to get the stage back.
const CLAMP_TTL_IN_DATAPLANE: bool = false;

/// Wire version. Version 2 was the distance-vector prefix advertisement;
/// version 3 describes links instead of routes.
const LSA_VERSION: u8 = 3;

/// Entry ids in T_PROTO. A table miss leaves the result metadata untouched,
/// so 0 is indistinguishable from a miss and is never used.
const ENTRY_GREETING: u64 = 1;
const ENTRY_LSA: u64 = 2;

/// The per-call ceiling on returned actions, and what we hold back from it.
/// Overrunning it is not an error that is reported and retried — the call is
/// rejected and the program is dead for the rest of the run, so the route
/// diff is sized against the real encoder before it is emitted.
const OUT_BUDGET: usize = 4096;
const OUT_RESERVE: usize = 64;

/// What we have heard on one port. A port that has carried traffic but has
/// never carried a greeting faces a customer, not a switch.
#[derive(Default, Clone)]
struct PortInfo {
    last_greeting_ns: Option<u64>,
    last_src_ip: Option<u32>,
    /// The switch id on the far side, from the greeting payload. The
    /// distance-vector version decoded this and never read it; it is now the
    /// only thing that maps a switch id back to a cable, which is what makes
    /// a shortest-path tree installable.
    neighbour: Option<u32>,
    /// Set once the neighbour has missed `DEAD_AFTER_TICKS` greetings, and
    /// cleared by the next greeting to arrive. `last_greeting_ns` is left
    /// alone, because clearing it would make the port look customer-facing
    /// and we would start advertising the dead neighbour's subnet as ours.
    down: bool,
}

/// One remote switch's advertisement, as it arrived. Never our own: our own
/// adjacency is derived live from `ports`, so that it cannot go stale
/// between a change and the tick that re-originates it.
struct Lsa {
    seq: u32,
    neighbours: Vec<u32>,
    prefixes: Vec<(u32, u8)>,
    /// The bytes exactly as they arrived. Re-flooding forwards these rather
    /// than re-encoding, so every switch in the network stores the same
    /// advertisement byte for byte.
    raw: Vec<u8>,
}

/// A prefix we originate. Unlike the distance-vector version this carries
/// its port, because `reconcile` is now the only installer and it has to
/// know which cable a directly attached customer hangs off.
struct MyPrefix {
    addr: u32,
    len: u8,
    port: u16,
}

pub struct OurSwitch {
    switch_id: u32,
    local_ports: Vec<u16>,

    /// Per-port observations, keyed by port id.
    ports: BTreeMap<u16, PortInfo>,

    /// The link-state database, keyed by the switch that originated each
    /// advertisement. Our own id never appears in here.
    lsdb: BTreeMap<u32, Lsa>,

    /// What the data plane's route table currently holds: prefix address to
    /// (prefix length, egress port). The single record of data-plane state,
    /// written only by `reconcile` and only for actions actually emitted.
    installed: BTreeMap<u32, (u8, u16)>,

    /// The prefixes we originate, one per customer-facing port.
    my_prefixes: Vec<MyPrefix>,
    my_seq: u32,

    /// Our own advertisement no longer describes reality. Set by anything
    /// that changes our adjacency or our prefixes; cleared by `originate`.
    lsa_dirty: bool,

    /// The route table no longer follows from the database. Set by anything
    /// that changes the graph; cleared by a `reconcile` that ran to the end.
    spf_dirty: bool,

    tick: u32,
}

impl SwitchProgram for OurSwitch {
    fn init(switch_id: u32, local_ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();

        // T_PROTO is an exact match on the IP protocol number, catching our
        // own control traffic before it reaches the route lookup. T_ROUTE is
        // the real forwarding table and starts empty.
        setup.declare_table(T_PROTO, MatchKind::Exact, 8);
        setup.declare_table(T_ROUTE, MatchKind::Lpm, ROUTE_TABLE_MAX as u32);
        setup.set_program(text::parse_tiny_program(&pipeline_text()).unwrap());

        for (id, proto) in [(ENTRY_GREETING, PROTO_GREETING), (ENTRY_LSA, PROTO_LSA)] {
            setup.add_entry(
                T_PROTO,
                TableEntry {
                    id: wire::EntryIdW(id),
                    key: proto as u64,
                    prefix_len: 8,
                    priority: 0,
                    action: TableAction::Punt {
                        reason: PuntReason::Custom(proto as u32),
                    },
                },
            );
        }

        let me = Self {
            switch_id,
            local_ports,
            ports: BTreeMap::new(),
            lsdb: BTreeMap::new(),
            installed: BTreeMap::new(),
            my_prefixes: Vec::new(),
            my_seq: 0,
            // Nothing is known yet, and an advertisement with no neighbours
            // and no prefixes teaches nobody anything. Real news -- a first
            // greeting, a first customer packet -- sets this before tick 1.
            lsa_dirty: false,
            spf_dirty: false,
            tick: 0,
        };
        (me, setup)
    }

    /// The only way we ever see a packet. Three kinds arrive: a greeting, an
    /// advertisement, and a customer packet the route table had no answer
    /// for.
    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = Vec::new();
        match ev.ip_proto {
            PROTO_GREETING => self.on_greeting(&ev, &mut out),
            PROTO_LSA => self.on_lsa(&ev, &mut out),
            _ => self.on_data(&ev, &mut out),
        }
        // Here as well as on the tick, and that is deliberate: detection has
        // already spent 40-80 ms of a 100 ms recovery budget, and the
        // advertisement that changes the answer arrives on a punt. Deferring
        // the install to the next tick would add up to 20 ms for nothing.
        self.reconcile(&mut out);
        out
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = Vec::new();

        // First, so that the advertisement we are about to flood already
        // omits the dead neighbour and so that this same call stops routing
        // across it. Detection and repair land in one wake-up, not two.
        if self.reap_dead_ports(ev.now_ns) {
            self.lsa_dirty = true;
            self.spf_dirty = true;
        }

        // Say hello on every cable, forever, the dead ones included: a
        // greeting arriving is the only way we ever find out a link is back.
        let payload = self.switch_id.to_le_bytes().to_vec();
        for port in &self.local_ports {
            out.push(actions::inject_packet(
                *port,
                self.control_src_ip(),
                CTRL_IP,
                PROTO_GREETING,
                1, // for the neighbour, not the network
                payload.clone(),
            ));
        }

        self.tick = self.tick.wrapping_add(1);
        // At most one origination per tick. At t=0 every neighbour's first
        // greeting lands within microseconds of every other, and originating
        // on each would make a hub flood once per cable in a row.
        let refresh_due = self.tick.wrapping_add(self.switch_id) % LSA_REFRESH_TICKS == 0;
        if self.lsa_dirty || refresh_due {
            self.originate(&mut out);
        }

        self.reconcile(&mut out);

        // Forget this and we get exactly one wake-up for the whole run.
        out.push(actions::schedule_timer(TICK_NS));
        out
    }
}

impl OurSwitch {
    /// A source address nobody routes, distinct per switch.
    fn control_src_ip(&self) -> u32 {
        0xa9fe_0000 | (self.switch_id & 0xffff)
    }

    /// True once a port has carried traffic but still no greeting.
    fn is_customer_port(&self, port: u16) -> bool {
        match self.ports.get(&port) {
            Some(i) => i.last_src_ip.is_some() && i.last_greeting_ns.is_none(),
            None => false,
        }
    }

    fn is_down(&self, port: u16) -> bool {
        self.ports.get(&port).is_some_and(|i| i.down)
    }

    /// True for a port an advertisement should leave by: a live cable with a
    /// switch on the far side. A port nothing has ever been heard on counts,
    /// since at t=0 that is every port we have.
    fn floods_to(&self, port: u16) -> bool {
        !self.is_customer_port(port) && !self.is_down(port)
    }

    /// Our own adjacency, computed rather than stored.
    ///
    /// Keeping ourselves out of the database and deriving this on demand is
    /// what stops the two disagreeing: a greeting that restores a port sets
    /// `lsa_dirty` but defers the re-origination to the next tick, so a
    /// stored self-entry would be wrong for up to 20 ms — exactly while
    /// `reconcile` is running. `encode_lsa` uses this same helper, so what we
    /// flood and what we compute with cannot drift apart.
    fn live_neighbours(&self) -> Vec<u32> {
        let mut v: Vec<u32> = Vec::new();
        for (&port, info) in &self.ports {
            if info.down || self.is_customer_port(port) {
                continue;
            }
            if let Some(n) = info.neighbour {
                v.push(n);
            }
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Which cable leads to `id`. `ports` is ordered, so if a world ever
    /// wires two links to the same neighbour this answers with the lower
    /// port — a function of the topology rather than of arrival order.
    fn neighbour_port(&self, id: u32) -> Option<u16> {
        for (&port, info) in &self.ports {
            if info.down || self.is_customer_port(port) {
                continue;
            }
            if info.neighbour == Some(id) {
                return Some(port);
            }
        }
        None
    }

    /// Mark every port whose neighbour has gone quiet, and say whether any
    /// changed. A port that has never heard a greeting has no neighbour to
    /// lose, so it is never reaped -- that is the customer's port.
    fn reap_dead_ports(&mut self, now_ns: u64) -> bool {
        let deadline = now_ns.saturating_sub(DEAD_AFTER_TICKS * TICK_NS);
        let mut changed = false;
        for info in self.ports.values_mut() {
            if info.down {
                continue;
            }
            if info.last_greeting_ns.is_some_and(|t| t < deadline) {
                info.down = true;
                changed = true;
            }
        }
        changed
    }

    /// Send our own advertisement. The single path that originates one, so
    /// the sequence number cannot be bumped anywhere else.
    ///
    /// Note what is *not* here: nothing re-originates on hearing somebody
    /// else's advertisement. The distance-vector version had to, because the
    /// switch that noticed a failure was rarely the one that had to reroute,
    /// and only a fresh sequence number from the prefix's *origin* moved
    /// anything — that is what the epoch counter was for. A link-state flood
    /// already reaches everyone, so there is nothing for a second
    /// origination to add.
    fn originate(&mut self, out: &mut Vec<Action>) {
        self.my_seq = self.my_seq.wrapping_add(1);
        let payload = self.encode_lsa();
        let src = self.control_src_ip();
        for port in &self.local_ports {
            if !self.floods_to(*port) {
                continue;
            }
            out.push(actions::inject_packet(
                *port,
                src,
                LSA_DST_IP,
                PROTO_LSA,
                LSA_TTL,
                payload.clone(),
            ));
        }
        self.lsa_dirty = false;
    }

    fn encode_lsa(&self) -> Vec<u8> {
        let nbrs = self.live_neighbours();
        let n = nbrs.len().min(255);
        let p_count = self.my_prefixes.len().min(255);
        let mut p = Vec::with_capacity(11 + 4 * n + 5 * p_count);
        p.push(LSA_VERSION);
        p.extend_from_slice(&self.switch_id.to_le_bytes());
        p.extend_from_slice(&self.my_seq.to_le_bytes());
        p.push(n as u8);
        for id in nbrs.iter().take(n) {
            p.extend_from_slice(&id.to_le_bytes());
        }
        p.push(p_count as u8);
        for pref in self.my_prefixes.iter().take(p_count) {
            p.extend_from_slice(&pref.addr.to_le_bytes());
            p.push(pref.len);
        }
        p
    }

    fn on_greeting(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        let was_customer = self.is_customer_port(ev.ingress_port);

        let info = self.ports.entry(ev.ingress_port).or_default();
        let was_down = info.down;
        let old_neighbour = info.neighbour;
        info.down = false;
        info.last_greeting_ns = Some(ev.now_ns);
        if ev.payload.len() >= 4 {
            info.neighbour = Some(u32::from_le_bytes([
                ev.payload[0],
                ev.payload[1],
                ev.payload[2],
                ev.payload[3],
            ]));
        }
        let neighbour_changed = info.neighbour != old_neighbour;
        let stale_src = info.last_src_ip;

        // A greeting on a port we had written down as customer-facing means
        // we guessed wrong: it is a switch whose greeting merely arrived
        // late. Take the prefix back before we advertise it to anyone else.
        //
        // Unlike the distance-vector version this does not delete the route
        // itself. `installed` belongs to `reconcile` alone, and the prefix we
        // are giving up may well be reachable through somebody else's
        // advertisement -- only the shortest-path search knows which, and it
        // runs a few lines later in this same call.
        if was_customer {
            if let Some(src) = stale_src {
                let addr = mask_addr(src, CUSTOMER_PREFIX_LEN);
                self.my_prefixes.retain(|p| p.addr != addr);
                self.lsa_dirty = true;
                self.spf_dirty = true;
            }
        }

        if neighbour_changed {
            // First greeting ever on this cable, which at t=0 is how a
            // switch with no customer of its own learns it has anything to
            // say at all. Its advertisement will carry neighbours and no
            // prefixes, and that is the transit topology everyone needs.
            self.lsa_dirty = true;
            self.spf_dirty = true;
        }

        if was_down {
            // The cable is back. Originate at once rather than waiting for
            // the tick: this call carries no greetings and no other flood, so
            // the whole output budget is free, and a restore is rare enough
            // that it cannot storm the way the t=0 first-greeting burst
            // would. Every 20 ms saved here is delivery, because traffic to
            // the far side is currently being dropped, not black-holed.
            self.lsa_dirty = true;
            self.spf_dirty = true;
            self.originate(out);
        }
    }

    /// Someone else's advertisement.
    fn on_lsa(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        let lsa = match decode_lsa(&ev.payload) {
            Some(l) => l,
            None => return,
        };
        let origin = lsa.origin;
        // Our own, come back around a ring.
        if origin == self.switch_id {
            return;
        }
        // Strictly newer, or nothing at all. Anything else is a copy we have
        // already seen and re-flooded, and stopping here is what makes the
        // flood terminate: one origination crosses each link at most once,
        // whatever the diameter and whatever the TTL.
        if let Some(old) = self.lsdb.get(&origin) {
            if lsa.seq <= old.seq {
                return;
            }
        }

        self.lsdb.insert(
            origin,
            Lsa {
                seq: lsa.seq,
                neighbours: lsa.neighbours,
                prefixes: lsa.prefixes,
                raw: ev.payload.clone(),
            },
        );
        self.spf_dirty = true;

        // Forward the bytes unchanged, everywhere but back where they came
        // from. Pushed before the route diff and deliberately outside its
        // budget guard: a route action that does not fit costs 20 ms and is
        // retried next tick, but a flood copy that does not fit means a
        // neighbour never hears this advertisement at all, and the only
        // backstop for that is the refresh a second later.
        if ev.ip_ttl > 0 {
            for port in &self.local_ports {
                if *port == ev.ingress_port || !self.floods_to(*port) {
                    continue;
                }
                out.push(actions::inject_packet(
                    *port,
                    ev.ip_src,
                    LSA_DST_IP,
                    PROTO_LSA,
                    ev.ip_ttl,
                    ev.payload.clone(),
                ));
            }
        }
    }

    /// A customer packet the route table had no answer for. Its source
    /// address is the only thing that ever tells us a customer exists.
    fn on_data(&mut self, ev: &PuntEvent, _out: &mut Vec<Action>) {
        if !matches!(ev.reason, PuntReason::NoRoute) {
            return;
        }

        let info = self.ports.entry(ev.ingress_port).or_default();
        info.last_src_ip = Some(ev.ip_src);
        if info.last_greeting_ns.is_some() {
            // A switch is on this port. Whoever sent this lives further away
            // -- and during convergence, or to a destination we have
            // withdrawn, transit switches punt here too. Without this guard
            // every switch along the path would claim the source's /24.
            return;
        }

        let addr = mask_addr(ev.ip_src, CUSTOMER_PREFIX_LEN);
        if addr == 0 || self.my_prefixes.iter().any(|p| p.addr == addr) {
            return;
        }

        self.my_prefixes.push(MyPrefix {
            addr,
            len: CUSTOMER_PREFIX_LEN,
            port: ev.ingress_port,
        });
        self.lsa_dirty = true;
        // `reconcile` runs at the end of this same call, so the customer's
        // own prefix reaches the data plane before we return -- no slower
        // than the old direct install, and via the one path that owns it.
        self.spf_dirty = true;
    }

    /// Shortest paths from here over the whole database, and the prefix
    /// table that follows from them.
    ///
    /// Every link in every world has the same 100 us latency and 1 Gbps
    /// capacity, nothing in a `PuntEvent` exposes queue depth, and the
    /// scorer counts packets that revisit a switch — so the metric is one
    /// per hop, which makes this a breadth-first search rather than a
    /// heap-driven Dijkstra. Simpler, cheaper, and far easier to keep
    /// deterministic.
    fn compute_desired(&self) -> BTreeMap<u32, (u8, u16)> {
        let my_adj = self.live_neighbours();
        let adj = |id: u32| -> &[u32] {
            if id == self.switch_id {
                &my_adj
            } else {
                self.lsdb
                    .get(&id)
                    .map(|l| l.neighbours.as_slice())
                    .unwrap_or(&[])
            }
        };

        // node -> hops, and node -> the (neighbour id, port) pair naming the
        // first cable on the way there.
        let mut dist: BTreeMap<u32, u32> = BTreeMap::new();
        let mut first_hop: BTreeMap<u32, (u32, u16)> = BTreeMap::new();
        dist.insert(self.switch_id, 0);
        let mut frontier: Vec<u32> = vec![self.switch_id];
        let mut level: u32 = 0;

        while !frontier.is_empty() {
            level += 1;
            // Collected for the whole level and reduced to the minimum
            // before anything is committed, so which parent happened to be
            // walked first cannot change the answer.
            let mut cand: BTreeMap<u32, (u32, u16)> = BTreeMap::new();
            for &u in &frontier {
                for &v in adj(u) {
                    if dist.contains_key(&v) {
                        continue;
                    }
                    // The bidirectional check. Both ends have to name each
                    // other, so a half-edge -- from an asymmetric detection,
                    // or from a stale advertisement held across a partition
                    // -- is inert.
                    if !adj(v).contains(&u) {
                        continue;
                    }
                    let hop = if u == self.switch_id {
                        match self.neighbour_port(v) {
                            Some(p) => (v, p),
                            None => continue,
                        }
                    } else {
                        match first_hop.get(&u) {
                            Some(h) => *h,
                            None => continue,
                        }
                    };
                    cand.entry(v)
                        .and_modify(|best| {
                            if hop < *best {
                                *best = hop;
                            }
                        })
                        .or_insert(hop);
                }
            }
            for (&v, &hop) in cand.iter() {
                dist.insert(v, level);
                first_hop.insert(v, hop);
            }
            // BTreeMap keys come out ascending, so the next frontier is
            // ordered and the whole search is a function of switch and port
            // ids alone -- never of arrival order or timer phase.
            frontier = cand.keys().copied().collect();
        }

        let mut desired: BTreeMap<u32, (u8, u16)> = BTreeMap::new();
        // Ours first, and they always win: a customer on our own cable can
        // never be taken away by somebody else's advertisement.
        for p in &self.my_prefixes {
            desired.insert(p.addr, (p.len, p.port));
        }
        // Then everyone else's, closest first and lowest id to break a tie.
        // Both claimants of a duplicated prefix apply the same rule, so
        // nothing oscillates.
        let mut claim: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        for (&origin, lsa) in &self.lsdb {
            let d = match dist.get(&origin) {
                Some(d) => *d,
                None => continue, // not reachable: its prefixes are withdrawn
            };
            let port = match first_hop.get(&origin) {
                Some(h) => h.1,
                None => continue,
            };
            for &(addr, len) in &lsa.prefixes {
                if self.my_prefixes.iter().any(|p| p.addr == addr) {
                    continue;
                }
                if let Some(&(bd, bo)) = claim.get(&addr) {
                    if (bd, bo) <= (d, origin) {
                        continue;
                    }
                }
                claim.insert(addr, (d, origin));
                desired.insert(addr, (len, port));
            }
        }

        // A full table refuses installs without saying so, so trim here
        // rather than discover it as a black hole. One /24 per switch over
        // 24 switches cannot reach this; it is a guarantee, not a mechanism.
        while desired.len() > ROUTE_TABLE_MAX {
            desired.pop_last();
        }
        desired
    }

    /// Make the data plane agree with the database, in as few actions as it
    /// takes. The only writer of `installed`, and the only installer.
    fn reconcile(&mut self, out: &mut Vec<Action>) {
        if !self.spf_dirty {
            return;
        }
        let desired = self.compute_desired();
        let mut used: usize = out.iter().map(action_len).sum::<usize>() + OUT_RESERVE;
        let mut truncated = false;

        // Withdrawals first. Each stands alone, and each turns a route that
        // now points into a dead cable into an honest `NoRoute` punt.
        let gone: Vec<u32> = self
            .installed
            .keys()
            .filter(|a| !desired.contains_key(a))
            .copied()
            .collect();
        for addr in gone {
            let act = actions::delete_entry(T_ROUTE, addr as u64);
            let n = action_len(&act);
            if used + n > OUT_BUDGET {
                truncated = true;
                break;
            }
            used += n;
            out.push(act);
            self.installed.remove(&addr);
        }

        if !truncated {
            for (&addr, &(len, port)) in desired.iter() {
                if self.installed.get(&addr) == Some(&(len, port)) {
                    continue;
                }
                // `MatchActionTable::install` pushes without checking the
                // entry id, so re-installing accumulates duplicates until
                // the table silently fills. Delete first, always, and in the
                // same returned vector so the order is guaranteed.
                let mut pair: Vec<Action> = Vec::new();
                if self.installed.contains_key(&addr) {
                    pair.push(actions::delete_entry(T_ROUTE, addr as u64));
                }
                pair.push(actions::install_route(
                    T_ROUTE, addr as u64, addr as u64, len, port,
                ));
                let n: usize = pair.iter().map(action_len).sum();
                // Only ever at a pair boundary: splitting a delete from its
                // install would leave the prefix a black hole until the next
                // reconcile.
                if used + n > OUT_BUDGET {
                    truncated = true;
                    break;
                }
                used += n;
                out.extend(pair);
                self.installed.insert(addr, (len, port));
            }
        }

        // If anything was left over, stay dirty and finish next call. That
        // is 20 ms late; overrunning the budget would be fatal for the rest
        // of the run.
        self.spf_dirty = truncated;
    }
}

/// The encoded size of one action, from the same encoder the host uses to
/// read our output back. Cheap enough to call per action, and exact, which
/// an estimate would not be.
fn action_len(a: &Action) -> usize {
    __export::postcard::to_allocvec(a)
        .map(|v| v.len())
        .unwrap_or(64)
}

fn mask_addr(ip: u32, len: u8) -> u32 {
    if len == 0 {
        0
    } else if len >= 32 {
        ip
    } else {
        ip & (!0u32 << (32 - len))
    }
}

/// A decoded advertisement.
struct DecodedLsa {
    origin: u32,
    seq: u32,
    neighbours: Vec<u32>,
    prefixes: Vec<(u32, u8)>,
}

/// Parse an advertisement. Every read is length-checked: a panic in here
/// kills the program for the rest of the run.
///
/// The prefix checks are not paranoia. A zero-length prefix would install a
/// route that matches every address, because LPM treats `prefix_len == 0` as
/// "match all", and it would outrank nothing but would swallow anything the
/// table had no better answer for. A zero address collides with the entry id
/// that is indistinguishable from a table miss.
fn decode_lsa(b: &[u8]) -> Option<DecodedLsa> {
    if b.len() < 10 || b[0] != LSA_VERSION {
        return None;
    }
    let origin = u32::from_le_bytes([b[1], b[2], b[3], b[4]]);
    let seq = u32::from_le_bytes([b[5], b[6], b[7], b[8]]);
    let n = b[9] as usize;
    let pcount_at = 10 + 4 * n;
    if b.len() < pcount_at + 1 {
        return None;
    }
    let mut neighbours = Vec::with_capacity(n);
    for i in 0..n {
        let o = 10 + 4 * i;
        neighbours.push(u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
    }
    let p = b[pcount_at] as usize;
    let end = pcount_at + 1 + 5 * p;
    if b.len() < end {
        return None;
    }
    let mut prefixes = Vec::with_capacity(p);
    for i in 0..p {
        let o = pcount_at + 1 + 5 * i;
        let addr = u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let len = b[o + 4];
        if addr == 0 || len == 0 || len > 32 {
            continue;
        }
        prefixes.push((addr, len));
    }
    Some(DecodedLsa {
        origin,
        seq,
        neighbours,
        prefixes,
    })
}

/// Stage 0 classifies the protocol and punts our control traffic. Stage 1 is
/// the forwarding lookup: LPM masks from the MSB of the low 32 bits, so the
/// key is the plain address and `prefix_len` is the mask length.
///
/// The optional clamp stage runs first. Its branch lands on a trailing
/// `noop` because the validator rejects a target past the last instruction.
fn pipeline_text() -> String {
    let mut src = String::new();
    if CLAMP_TTL_IN_DATAPLANE {
        src.push_str(
            "
            stage alu=4 mem=0
                load    r0, ttl
                const   r1, 64
                const   r4, 0
                lt      r2, r1, r0      # 64 < ttl
                eq      r3, r2, r4      # ttl <= 64
                bif     r3 -> 7         # already in range, leave it alone
                store   ttl, r1
                noop
            ",
        );
    }
    src.push_str(
        "
        stage alu=4 mem=1
            load    r0, ip_proto
            table   t1, r0 -> m0
        stage alu=4 mem=1
            load    r1, ip_dst
            table   t2, r1 -> m1
        ",
    );
    src
}

switch_program!(OurSwitch);

#[cfg(test)]
mod tests {
    use super::*;

    fn lsa_bytes(origin: u32, seq: u32, nbrs: &[u32], prefixes: &[(u32, u8)]) -> Vec<u8> {
        let mut p = vec![LSA_VERSION];
        p.extend_from_slice(&origin.to_le_bytes());
        p.extend_from_slice(&seq.to_le_bytes());
        p.push(nbrs.len() as u8);
        for n in nbrs {
            p.extend_from_slice(&n.to_le_bytes());
        }
        p.push(prefixes.len() as u8);
        for (a, l) in prefixes {
            p.extend_from_slice(&a.to_le_bytes());
            p.push(*l);
        }
        p
    }

    #[test]
    fn a_round_trip_survives() {
        let b = lsa_bytes(7, 42, &[1, 2, 3], &[(0x0a00_0100, 24), (0x0a00_0200, 24)]);
        let d = decode_lsa(&b).expect("valid");
        assert_eq!(d.origin, 7);
        assert_eq!(d.seq, 42);
        assert_eq!(d.neighbours, vec![1, 2, 3]);
        assert_eq!(d.prefixes, vec![(0x0a00_0100, 24), (0x0a00_0200, 24)]);
    }

    /// Every truncation of a valid advertisement has to be refused rather
    /// than panic: a panic in the decoder kills the program for the whole
    /// run, so a single corrupted packet would take a switch off the network.
    #[test]
    fn every_truncation_is_refused_without_panicking() {
        let b = lsa_bytes(7, 42, &[1, 2, 3], &[(0x0a00_0100, 24)]);
        for i in 0..b.len() {
            assert!(decode_lsa(&b[..i]).is_none(), "prefix of length {i} decoded");
        }
        assert!(decode_lsa(&b).is_some());
    }

    #[test]
    fn a_wrong_version_is_refused() {
        let mut b = lsa_bytes(7, 1, &[1], &[]);
        b[0] = 2; // the distance-vector format
        assert!(decode_lsa(&b).is_none());
    }

    /// A zero-length prefix would match every address; a zero address
    /// collides with the entry id that reads as a table miss. Both are
    /// dropped, and the rest of the advertisement still counts.
    #[test]
    fn unusable_prefixes_are_dropped_not_trusted() {
        let b = lsa_bytes(
            7,
            1,
            &[1],
            &[(0x0a00_0100, 0), (0, 24), (0x0a00_0200, 33), (0x0a00_0300, 24)],
        );
        let d = decode_lsa(&b).expect("valid");
        assert_eq!(d.prefixes, vec![(0x0a00_0300, 24)]);
    }

    fn switch_with(id: u32, ports: &[(u16, u32)]) -> OurSwitch {
        let mut s = OurSwitch {
            switch_id: id,
            local_ports: ports.iter().map(|(p, _)| *p).collect(),
            ports: BTreeMap::new(),
            lsdb: BTreeMap::new(),
            installed: BTreeMap::new(),
            my_prefixes: Vec::new(),
            my_seq: 0,
            lsa_dirty: false,
            spf_dirty: false,
            tick: 0,
        };
        for &(port, nbr) in ports {
            s.ports.insert(
                port,
                PortInfo {
                    last_greeting_ns: Some(1),
                    last_src_ip: None,
                    neighbour: Some(nbr),
                    down: false,
                },
            );
        }
        s
    }

    fn put(s: &mut OurSwitch, origin: u32, nbrs: &[u32], prefixes: &[(u32, u8)]) {
        s.lsdb.insert(
            origin,
            Lsa {
                seq: 1,
                neighbours: nbrs.to_vec(),
                prefixes: prefixes.to_vec(),
                raw: Vec::new(),
            },
        );
    }

    /// The square 0-1-2-3-0. From 0, prefix on 2 is two hops either way; the
    /// tie breaks on the lower neighbour id, so it leaves by the cable to 1.
    #[test]
    fn an_equal_cost_tie_breaks_on_the_lower_neighbour() {
        let mut s = switch_with(0, &[(1, 1), (2, 3)]);
        put(&mut s, 1, &[0, 2], &[]);
        put(&mut s, 2, &[1, 3], &[(0x0a00_0200, 24)]);
        put(&mut s, 3, &[2, 0], &[]);
        let d = s.compute_desired();
        assert_eq!(d.get(&0x0a00_0200), Some(&(24u8, 1u16)));
    }

    /// The same square, but 1 has not yet named 0 back. That edge is a
    /// half-edge and must not be crossed, so 2 is reached the long way round.
    #[test]
    fn a_half_edge_is_never_crossed() {
        let mut s = switch_with(0, &[(1, 1), (2, 3)]);
        put(&mut s, 1, &[2], &[]); // does not list 0
        put(&mut s, 2, &[1, 3], &[(0x0a00_0200, 24)]);
        put(&mut s, 3, &[2, 0], &[]);
        let d = s.compute_desired();
        assert_eq!(d.get(&0x0a00_0200), Some(&(24u8, 2u16)));
    }

    /// The whole point of the rewrite: when our own side of a link is down,
    /// nothing beyond it is routed, even though we still hold the
    /// neighbour's advertisement saying the link is fine.
    #[test]
    fn a_prefix_behind_a_dead_link_is_withdrawn() {
        let mut s = switch_with(0, &[(1, 1)]);
        put(&mut s, 1, &[0], &[(0x0a00_0100, 24)]);
        assert!(s.compute_desired().contains_key(&0x0a00_0100));

        s.ports.get_mut(&1).unwrap().down = true;
        assert!(!s.compute_desired().contains_key(&0x0a00_0100));
    }

    /// Insertion order must not reach the answer.
    #[test]
    fn the_answer_does_not_depend_on_insertion_order() {
        let mut a = switch_with(0, &[(1, 1), (2, 3)]);
        put(&mut a, 1, &[0, 2], &[]);
        put(&mut a, 2, &[1, 3], &[(0x0a00_0200, 24)]);
        put(&mut a, 3, &[2, 0], &[]);

        let mut b = switch_with(0, &[(1, 1), (2, 3)]);
        put(&mut b, 3, &[2, 0], &[]);
        put(&mut b, 2, &[1, 3], &[(0x0a00_0200, 24)]);
        put(&mut b, 1, &[0, 2], &[]);

        assert_eq!(a.compute_desired(), b.compute_desired());
    }

    /// Our own customer outranks anyone else claiming the same /24.
    #[test]
    fn our_own_prefix_cannot_be_taken_from_us() {
        let mut s = switch_with(0, &[(1, 1)]);
        s.my_prefixes.push(MyPrefix {
            addr: 0x0a00_0100,
            len: 24,
            port: 9,
        });
        put(&mut s, 1, &[0], &[(0x0a00_0100, 24)]);
        assert_eq!(s.compute_desired().get(&0x0a00_0100), Some(&(24u8, 9u16)));
    }

    /// A reconcile against a table that already agrees emits nothing.
    #[test]
    fn an_agreeing_table_costs_no_actions() {
        let mut s = switch_with(0, &[(1, 1)]);
        put(&mut s, 1, &[0], &[(0x0a00_0100, 24)]);
        s.spf_dirty = true;
        let mut out = Vec::new();
        s.reconcile(&mut out);
        assert_eq!(out.len(), 1); // one install
        s.spf_dirty = true;
        let mut again = Vec::new();
        s.reconcile(&mut again);
        assert!(again.is_empty());
    }
}
