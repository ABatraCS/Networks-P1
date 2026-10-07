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
/// Which egress queue a packet joins, by source prefix. Filled once, in
/// `init_with`, from the customer contract, and never touched again.
const T_CUST: u32 = 3;

/// The declared size of T_CUST. One entry per contract row; the contract is
/// the same at every switch and is not expected to come near this.
const CUST_TABLE_MAX: usize = 64;

/// The queue layout on every port. Queue 0 is ours: greetings and LSAs,
/// because an injected packet without `in_queue` goes to queue 0. Queue 1 is
/// the ack queue: anything whose source is not in the contract, which in
/// practice is the receivers' acks (40 B each). A catch-all T_CUST entry puts
/// them there, so they no longer wait in -- or crowd -- the control queue.
/// Customer `i`, in contract order, gets queue `Q_FIRST_CUSTOMER + i`, so no
/// two customers -- and in particular no AIMD sender and no rate-matching
/// sender -- ever share one.
const Q_CONTROL: u16 = 0;
const Q_ACK: u16 = 1;
const Q_FIRST_CUSTOMER: u16 = 2;
// Queue 0 is where an unqueued inject lands, so the control queue has to be
// queue 0, and `queue_specs` builds the list on the assumption that the ack
// queue and then the customers follow it in order.
const _: () = assert!(Q_CONTROL == 0 && Q_ACK == 1 && Q_FIRST_CUSTOMER == Q_ACK + 1);

/// Entry id of the catch-all T_CUST entry (key 0, prefix_len 0 -> ack
/// queue). Customer entries use their prefix address as the id, and no real
/// prefix address is 1.
const ENTRY_ACK_CATCHALL: u64 = 1;

/// The simulator honours this many queues per port and silently ignores the
/// rest (`MAX_QUEUES_PER_PORT`, src/switch.rs:13). Customers past the 14th
/// share the last queue rather than fall into the control queue.
const MAX_QUEUES: usize = 16;

/// Queue depths, in full-size packets (1000 B; the switch converts to
/// bytes). Drop-tail only, no early-drop line. Four per queue keeps one
/// congested port at 4 + 4 x customers -- 24 packets for five customers --
/// inside the 40-packet switch pool, and caps the wait behind any one
/// customer at 4 kB.
const CTRL_QUEUE_CAP: u32 = 4;
/// The ack queue, in full-size packets: 4 x 1000 B = 100 acks of 40 B.
const ACK_QUEUE_CAP: u32 = 4;
const CUST_QUEUE_CAP: u32 = 4;

/// DRR weight per customer queue. Every customer the same: round robin.
/// The simulator's DRR is byte-fair, not packet-fair -- a weight buys
/// `weight x 1000` bytes of credit per visit (src/egress.rs:156) -- so a
/// 200-byte sender moves five packets in the turn a 1000-byte sender moves
/// one. Equal bits, which is what the floors measure.
const CUST_QUEUE_WEIGHT: u32 = 1;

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
const TICK_NS: u64 = 10_000_000; // 10 ms

/// How many greeting periods a neighbour may miss before we call its port
/// dead -- and, since A2, before we *declare* it dead with `link_down`,
/// which on a world where no link fails is a floor failure by itself.
///
/// The A1 value was 3 (30 ms), justified by half a millisecond of queueing
/// on an idle 1 Gbps link. That premise is gone: links now run at a few
/// Mbit/s and are deliberately overloaded, and a greeting waits in queue 0
/// behind whatever the DRR round serves first. One full round on a port with
/// five busy customer queues is about 5 x 1000 B = 40 kbit, 20 ms on a
/// 2 Mbit/s link, plus 2 ms for the action to land and 0.5 ms of wire. Ten
/// ticks (100 ms) leaves room for several such rounds and a dropped greeting
/// or two before a healthy neighbour is called dead.
const DEAD_AFTER_TICKS: u64 = 10;

/// Periodic re-origination, as a number of ticks. This is not ageing and not
/// liveness — the bidirectional check does all the correctness work. It only
/// has to cover an advertisement lost to a queue drop, and resynchronise two
/// sides of a partition that has healed. The phase is offset per switch so a
/// hub never takes every neighbour's refresh in the same tick.
const LSA_REFRESH_TICKS: u32 = 100; // 100 * 10 ms = 1 s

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
    /// We have told the simulator this link is up and have not since said
    /// otherwise. Keeps `link_up` to one call per transition rather than
    /// one per greeting.
    declared_up: bool,
}

/// One remote switch's advertisement, as it arrived. Never our own: our own
/// adjacency is derived live from `ports`, so that it cannot go stale
/// between a change and the tick that re-originates it.
struct Lsa {
    seq: u32,
    neighbours: Vec<u32>,
    prefixes: Vec<(u32, u8)>,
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

    /// port -> capacity of its link, bits per second, as told at init.
    /// Kept for traffic engineering; nothing reads it yet.
    port_capacity: BTreeMap<u16, u64>,

    /// The customer contract, as told at init, in the order given. A
    /// customer's index here fixes its queue on every port.
    customers: Vec<Customer>,

    /// Whether the first timer has sent `set_queues` yet. `init` returns a
    /// `ProgramSetup`, which has no room for actions, so the queue layout
    /// can only go out from the first call that may return some.
    queues_configured: bool,

    /// Drops reported by every timer since the start: port -> (total, per
    /// queue). Accumulated only; nothing reads it yet.
    drops: BTreeMap<u16, (u64, Vec<u64>)>,
}

impl SwitchProgram for OurSwitch {
    /// `init` plus what the world tells a switch at the start: each port's
    /// capacity (parallel to `local_ports`) and the customer contract. The
    /// contract becomes T_CUST, one LPM entry per customer pointing at that
    /// customer's queue, installed before the first packet moves.
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let port_capacity = input
            .local_ports
            .iter()
            .copied()
            .zip(input.port_capacity_bps.iter().copied())
            .collect();
        let (mut me, mut setup) = Self::init(input.switch_id, input.local_ports);
        me.port_capacity = port_capacity;
        me.customers = input.customers;

        for (i, c) in me.customers.iter().take(CUST_TABLE_MAX - 1).enumerate() {
            setup.add_entry(
                T_CUST,
                TableEntry {
                    // The same convention as T_ROUTE: the prefix address is
                    // the id, unique and nonzero for any real prefix. Ids are
                    // per table (src/tinyvm.rs:192), so sharing a value with
                    // that customer's route entry is harmless.
                    id: wire::EntryIdW(c.prefix_addr as u64),
                    key: c.prefix_addr as u64,
                    prefix_len: c.prefix_len,
                    priority: 0,
                    action: TableAction::SetQueue {
                        queue: wire::QueueIdW(customer_queue(i)),
                    },
                },
            );
        }
        // Everything else -- acks, in practice -- goes to the ack queue.
        // Installed LAST, and that matters: the simulator's LPM returns the
        // first entry that matches in install order, not the longest prefix
        // (src/tinyvm.rs:198-224), so a zero-length entry placed first would
        // swallow every customer.
        setup.add_entry(
            T_CUST,
            TableEntry {
                id: wire::EntryIdW(ENTRY_ACK_CATCHALL),
                key: 0,
                prefix_len: 0,
                priority: 0,
                action: TableAction::SetQueue {
                    queue: wire::QueueIdW(Q_ACK),
                },
            },
        );
        (me, setup)
    }

    fn init(switch_id: u32, local_ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();

        // T_PROTO is an exact match on the IP protocol number, catching our
        // own control traffic before it reaches the route lookup. T_ROUTE is
        // the real forwarding table and starts empty.
        setup.declare_table(T_PROTO, MatchKind::Exact, 8);
        setup.declare_table(T_ROUTE, MatchKind::Lpm, ROUTE_TABLE_MAX as u32);
        // T_CUST picks the egress queue from the source prefix. Declared here
        // so `init_with` can fill it; `add_entry` on an undeclared table is a
        // silent no-op. Left empty when called through plain `init`, and then
        // every packet stays in queue 0.
        setup.declare_table(T_CUST, MatchKind::Lpm, CUST_TABLE_MAX as u32);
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
            port_capacity: BTreeMap::new(),
            customers: Vec::new(),
            queues_configured: false,
            drops: BTreeMap::new(),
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

        self.count_drops(&ev);

        // Once, on the very first tick: give every port its queues. Until
        // this lands (2 ms after the first timer) each port runs the default
        // single FIFO. Every local port, the app port 100 included -- it is
        // in `local_ports`, and the packets leaving on it are customer
        // packets like any others.
        if !self.queues_configured {
            for port in &self.local_ports {
                out.push(actions::set_queues(*port, Discipline::Drr, self.queue_specs()));
            }
            self.queues_configured = true;
        }

        // First, so that the advertisement we are about to flood already
        // omits the dead neighbour and so that this same call stops routing
        // across it. Detection and repair land in one wake-up, not two.
        if self.reap_dead_ports(ev.now_ns, &mut out) {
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

    /// Mark every port whose neighbour has gone quiet, declare it down, and
    /// say whether any changed. A port that has never heard a greeting has
    /// no neighbour to lose, so it is never reaped -- that is the customer's
    /// port -- and so it can never be declared down either.
    fn reap_dead_ports(&mut self, now_ns: u64, out: &mut Vec<Action>) -> bool {
        let deadline = now_ns.saturating_sub(DEAD_AFTER_TICKS * TICK_NS);
        let mut changed = false;
        for (&port, info) in self.ports.iter_mut() {
            if info.down {
                continue;
            }
            if info.last_greeting_ns.is_some_and(|t| t < deadline) {
                info.down = true;
                changed = true;
                // A2 grades this call against the truth, and no link fails
                // in A2: every one of these is a false alarm and fails F3.
                // It is here because it is what the control plane concluded.
                out.push(actions::link_down(port));
                info.declared_up = false;
            }
        }
        changed
    }

    /// The queue list every port gets: control, then acks, then one per customer
    /// in contract order, cut at what the simulator honours.
    fn queue_specs(&self) -> Vec<QueueSpec> {
        let mut specs = vec![
            QueueSpec::new(CTRL_QUEUE_CAP),
            QueueSpec::new(ACK_QUEUE_CAP).weight(CUST_QUEUE_WEIGHT),
        ];
        let n = self.customers.len().min(MAX_QUEUES - Q_FIRST_CUSTOMER as usize);
        for _ in 0..n {
            specs.push(QueueSpec::new(CUST_QUEUE_CAP).weight(CUST_QUEUE_WEIGHT));
        }
        specs
    }

    /// Fold this timer's drop report into the running totals. The same
    /// shape as `load_report`'s `measure` step 1; nothing reads it yet.
    fn count_drops(&mut self, ev: &TimerEvent) {
        for d in &ev.port_drops {
            let a = self.drops.entry(d.port).or_default();
            a.0 += d.dropped as u64;
            if a.1.len() < d.queues.len() {
                a.1.resize(d.queues.len(), 0);
            }
            for (k, n) in d.queues.iter().enumerate() {
                a.1[k] += *n as u64;
            }
        }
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
        // The first greeting ever, or the first after a reap: say so, once.
        // Only switch-facing ports ever greet, so a customer's port is never
        // declared either way.
        if was_down || !info.declared_up {
            out.push(actions::link_up(ev.ingress_port));
            info.declared_up = true;
        }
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

/// The queue customer `i` (contract order) joins. Past the last queue the
/// simulator honours, customers share that last queue -- never queue 0.
fn customer_queue(i: usize) -> u16 {
    (Q_FIRST_CUSTOMER as usize + i).min(MAX_QUEUES - 1) as u16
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
/// key is the plain address and `prefix_len` is the mask length. Stage 2
/// picks the egress queue from the source prefix; `SetQueue`, like
/// `SetEgress`, records a decision without ending the pipeline
/// (docs/tinyvm.md:106), so it can follow the route stage. A miss leaves
/// queue 0.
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
        stage alu=4 mem=1
            load    r2, ip_src
            table   t3, r2 -> m2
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
            port_capacity: BTreeMap::new(),
            customers: Vec::new(),
            queues_configured: false,
            drops: BTreeMap::new(),
        };
        for &(port, nbr) in ports {
            s.ports.insert(
                port,
                PortInfo {
                    last_greeting_ns: Some(1),
                    last_src_ip: None,
                    neighbour: Some(nbr),
                    down: false,
                    declared_up: true,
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

    fn timer(now_ns: u64) -> TimerEvent {
        TimerEvent {
            now_ns,
            port_drops: Vec::new(),
        }
    }

    fn greeting(port: u16, from: u32, now_ns: u64) -> PuntEvent {
        PuntEvent {
            now_ns,
            switch_id: 0,
            ingress_port: port,
            reason: PuntReason::Custom(PROTO_GREETING as u32),
            packet_size: 24,
            ip_src: 0xa9fe_0000 | from,
            ip_dst: CTRL_IP,
            ip_proto: PROTO_GREETING,
            ip_ttl: 0,
            payload: from.to_le_bytes().to_vec(),
        }
    }

    /// The (port, up) of every link declaration in `out`, in order.
    fn declarations(out: &[Action]) -> Vec<(u16, bool)> {
        out.iter()
            .filter_map(|a| match a {
                Action::DeclareLink { port, up } => Some((port.0, *up)),
                _ => None,
            })
            .collect()
    }

    /// The contract becomes T_CUST: one LPM entry per customer, keyed on
    /// its source prefix, sending it to queue 2 + its index, then one
    /// catch-all, last, sending everything else to the ack queue.
    #[test]
    fn init_with_puts_each_customer_in_its_own_queue() {
        let customers = vec![
            Customer { prefix_addr: 0x0a00_0500, prefix_len: 24, cca: Cca::Aimd, ask_bps: Some(4_000_000) },
            Customer { prefix_addr: 0x0a00_0900, prefix_len: 24, cca: Cca::RateMatch, ask_bps: None },
            Customer { prefix_addr: 0x0a00_0a00, prefix_len: 24, cca: Cca::RateMatch, ask_bps: Some(200_000) },
        ];
        let (me, setup) = OurSwitch::init_with(InitInput {
            switch_id: 3,
            local_ports: vec![0, 1, 100],
            port_capacity_bps: vec![10_000_000, 2_000_000, 1_000_000_000],
            customers: customers.clone(),
        });
        assert_eq!(me.port_capacity[&1], 2_000_000);
        assert_eq!(me.customers, customers);

        let wire = setup.into_wire();
        let t = wire
            .tables
            .iter()
            .find(|t| t.id.0 == T_CUST)
            .expect("T_CUST declared");
        assert!(matches!(t.kind, MatchKind::Lpm));
        assert_eq!(t.initial_entries.len(), customers.len() + 1);
        let last = t.initial_entries.last().unwrap();
        assert_eq!((last.id.0, last.key, last.prefix_len), (ENTRY_ACK_CATCHALL, 0, 0));
        assert!(matches!(last.action, TableAction::SetQueue { queue } if queue.0 == Q_ACK));
        for (i, (e, c)) in t.initial_entries.iter().zip(&customers).enumerate() {
            assert_eq!(e.id.0, c.prefix_addr as u64);
            assert_eq!(e.key, c.prefix_addr as u64);
            assert_eq!(e.prefix_len, c.prefix_len);
            match e.action {
                TableAction::SetQueue { queue } => assert_eq!(queue.0, 2 + i as u16),
                ref other => panic!("expected SetQueue, got {other:?}"),
            }
        }
    }

    /// Past the fourteenth customer, everyone shares the last queue rather
    /// than falling into the control queue.
    #[test]
    fn customers_past_the_queue_limit_share_the_last_queue() {
        assert_eq!(customer_queue(0), 2);
        assert_eq!(customer_queue(13), 15);
        assert_eq!(customer_queue(15), 15);
        assert_eq!(customer_queue(40), 15);
    }

    /// The first timer configures every local port, the app port included,
    /// with control, acks, and one queue per customer. The second configures
    /// nothing.
    #[test]
    fn the_first_timer_sets_queues_once_on_every_port() {
        let (mut me, _) = OurSwitch::init_with(InitInput {
            switch_id: 1,
            local_ports: vec![0, 1, 100],
            port_capacity_bps: vec![2_000_000, 2_000_000, 1_000_000_000],
            customers: vec![
                Customer { prefix_addr: 0x0a00_0100, prefix_len: 24, cca: Cca::Aimd, ask_bps: None },
                Customer { prefix_addr: 0x0a00_0200, prefix_len: 24, cca: Cca::RateMatch, ask_bps: None },
            ],
        });
        let configs = |out: &[Action]| -> Vec<(u16, u8, Vec<QueueSpec>)> {
            out.iter()
                .filter_map(|a| match a {
                    Action::SetQueueConfig { port, discipline, queues } => {
                        Some((port.0, *discipline, queues.clone()))
                    }
                    _ => None,
                })
                .collect()
        };

        let first = configs(&me.on_timer(timer(0)));
        assert_eq!(first.iter().map(|c| c.0).collect::<Vec<_>>(), vec![0, 1, 100]);
        for (_, d, q) in &first {
            assert_eq!(*d, Discipline::Drr as u8);
            assert_eq!(q.len(), 4);
            assert_eq!(q[0].max_packets, CTRL_QUEUE_CAP);
            assert_eq!((q[1].max_packets, q[1].weight), (ACK_QUEUE_CAP, 1));
            assert!(q[2..].iter().all(|s| s.max_packets == CUST_QUEUE_CAP && s.weight == 1));
        }

        assert!(configs(&me.on_timer(timer(TICK_NS))).is_empty());
    }

    /// A port that greeted and went quiet is declared down once; a port that
    /// never greeted (a customer's) is never declared at all. The first
    /// greeting declares up once, a repeat says nothing, and a greeting
    /// after a reap declares up again.
    #[test]
    fn link_declarations_follow_greetings() {
        let (mut me, _) = OurSwitch::init(0, vec![1, 2]);

        let mut out = Vec::new();
        me.on_greeting(&greeting(1, 7, 0), &mut out);
        assert_eq!(declarations(&out), vec![(1, true)]);

        let mut out = Vec::new();
        me.on_greeting(&greeting(1, 7, TICK_NS), &mut out);
        assert!(declarations(&out).is_empty());

        // Port 2 carries customer traffic and never greets.
        me.ports.entry(2).or_default().last_src_ip = Some(0x0a00_0901);

        // Still within the deadline: nothing.
        let mut out = Vec::new();
        assert!(!me.reap_dead_ports(TICK_NS * DEAD_AFTER_TICKS, &mut out));
        assert!(declarations(&out).is_empty());

        // Past it: port 1 only, and only once.
        let mut out = Vec::new();
        let late = TICK_NS * (DEAD_AFTER_TICKS + 2);
        assert!(me.reap_dead_ports(late, &mut out));
        assert_eq!(declarations(&out), vec![(1, false)]);
        let mut out = Vec::new();
        assert!(!me.reap_dead_ports(late + TICK_NS, &mut out));
        assert!(declarations(&out).is_empty());

        // Back: declared up again.
        let mut out = Vec::new();
        me.on_greeting(&greeting(1, 7, late + 2 * TICK_NS), &mut out);
        assert_eq!(declarations(&out), vec![(1, true)]);
    }
}
