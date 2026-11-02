//! # our_switch — link-state routing plus per-customer round robin
//!
//! Every switch floods a description of *its own links* — who its live
//! neighbours are and which customer prefixes hang off it. Every switch ends
//! up holding the same graph, runs a shortest-path search over it rooted at
//! itself, and installs only which of its own cables to use. On top of that
//! (Assignment 2) every port runs seven DRR queues: our own control traffic
//! in queue 0, then one per customer archetype (law by size).
//!
//! The code is split by who acts:
//!
//! - [`dataplane`] — what is loaded into the switch: tables, the TinyVM
//!   program, the queue layout, and the drop counts the switch reports back.
//! - [`control`] — greetings, liveness, link declarations, customer
//!   discovery, the advertisement flood, and the byte-report flood.
//! - [`lsa`] — the advertisement wire format.
//! - [`queues`] — the seven archetype queues every port runs.
//! - [`routes`] — the shortest-path search and the route-table diff,
//!   including the per-path /32 entries.
//! - [`te`] — the widest-path rule that places each customer once.
//!
//! This file holds the state and the three entry points, which only say
//! *what happens in which order*; each step lives in one of the modules.
//! DESIGN.md next to this file has the reasoning behind all of it.

mod control;
mod dataplane;
mod lsa;
mod queues;
mod routes;
mod te;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use switch_program_sdk::*;

use control::{MyPrefix, OwnPath, Port};
use dataplane::{Load, PROTO_BYTES, PROTO_GREETING, PROTO_LSA};
use lsa::Lsa;

pub struct OurSwitch {
    switch_id: u32,
    local_ports: Vec<u16>,

    /// What is on the far side of each port we have heard anything on.
    ports: BTreeMap<u16, Port>,

    /// The link-state database, keyed by the switch that originated each
    /// advertisement. Our own id never appears in here: our own adjacency is
    /// derived live from `ports`, so it cannot go stale.
    lsdb: BTreeMap<u32, Lsa>,

    /// What the data plane's route table currently holds: prefix address to
    /// (prefix length, egress port). Written only by `reconcile`, and only
    /// for actions actually emitted.
    installed: BTreeMap<u32, (u8, u16)>,

    /// The prefixes we originate, one per customer-facing port.
    my_prefixes: Vec<MyPrefix>,
    my_seq: u32,

    /// Our own advertisement no longer describes reality. Set by anything
    /// that changes our adjacency or our prefixes; cleared by `originate`.
    lsa_dirty: bool,

    /// Ports still owed a copy of our current advertisement: `originate`
    /// stops when the call's output budget is spent and the rest go out on
    /// the next tick (C25). Flood pacing, as OSPF does it.
    lsa_owed: BTreeSet<u16>,

    /// The route table no longer follows from the database. Set by anything
    /// that changes the graph; cleared by a `reconcile` that ran to the end.
    spf_dirty: bool,

    tick: u32,

    /// Our own customers' paths, by slot: what we advertise, and whether
    /// our data plane tags with it yet (PLAN_TE.md T4c). Set once each.
    own_paths: BTreeMap<u8, OwnPath>,

    /// (owner, slot) of paths through us whose entry has landed;
    /// advertised, and what each owner waits for before tagging.
    placed: BTreeSet<(u32, u8)>,

    /// The same, for entries emitted but perhaps not landed yet, with the
    /// time they went out. Promoted to `placed` on a later tick.
    pending: BTreeMap<(u32, u8), u64>,

    /// An unplaced customer of ours may now be placeable: the database,
    /// our adjacency or prefixes, or a learned destination changed.
    /// Cleared by `place`.
    te_dirty: bool,

    /// The customer contract, as told at init, in the order given. A
    /// customer's index here fixes its queue on every port.
    customers: Vec<Customer>,

    /// Whether the first timer has sent the queue layout yet. `init` returns
    /// a `ProgramSetup`, which has no room for actions.
    queues_configured: bool,

    /// Link capacities and drop counts, kept for traffic engineering.
    /// Nothing reads them yet (DESIGN.md D11).
    load: Load,
}

impl OurSwitch {
    fn new(input: InitInput) -> Self {
        Self {
            switch_id: input.switch_id,
            load: Load::new(&input.local_ports, &input.port_capacity_bps),
            local_ports: input.local_ports,
            ports: BTreeMap::new(),
            lsdb: BTreeMap::new(),
            installed: BTreeMap::new(),
            my_prefixes: Vec::new(),
            my_seq: 0,
            // Nothing is known yet, and an advertisement with no neighbours
            // and no prefixes teaches nobody anything. Real news -- a first
            // greeting, a first customer packet -- sets these before tick 1.
            lsa_dirty: false,
            lsa_owed: BTreeSet::new(),
            spf_dirty: false,
            tick: 0,
            own_paths: BTreeMap::new(),
            placed: BTreeSet::new(),
            pending: BTreeMap::new(),
            te_dirty: false,
            customers: input.customers,
            queues_configured: false,
        }
    }
}

impl SwitchProgram for OurSwitch {
    /// The data plane is built from the contract; the switch starts knowing
    /// nothing else.
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let setup = dataplane::setup(&input.customers);
        (Self::new(input), setup)
    }

    /// Required by the SDK trait, but the host calls `init_with`. Kept as the
    /// same thing with an empty contract: no customer queues, everything in
    /// queue 0.
    fn init(switch_id: u32, local_ports: Vec<u16>) -> (Self, ProgramSetup) {
        Self::init_with(InitInput {
            switch_id,
            local_ports,
            port_capacity_bps: Vec::new(),
            customers: Vec::new(),
        })
    }

    /// Four kinds of packet arrive here: a greeting, an advertisement, a
    /// byte report, and a customer packet the route table had no answer for.
    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = Vec::new();
        match ev.ip_proto {
            PROTO_GREETING => self.on_greeting(&ev, &mut out),
            PROTO_LSA => self.on_lsa(&ev, &mut out),
            PROTO_BYTES => self.on_bytes_report(&ev, &mut out),
            _ => self.on_data(&ev),
        }
        // Here as well as on the tick: the advertisement that changes the
        // answer arrives on a punt, and waiting for the tick adds up to a
        // tick of delay for nothing.
        self.reconcile(&mut out);
        self.note_placements(ev.now_ns);
        out
    }

    /// The order is load-bearing: DESIGN.md section 5, plus D9 and D11 for
    /// the two steps A2 added in front.
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = Vec::new();
        self.load.record(&ev.port_drops);
        self.configure_queues_once(&mut out);
        // Before anything is flooded, so the advertisement about to go out
        // already omits a dead neighbour and this same call stops routing
        // across it.
        self.reap_dead_ports(ev.now_ns, &mut out);
        self.greet(&mut out);
        // Tag what has been acknowledged, then place what newly can be,
        // before the advertisement that carries the new paths.
        self.confirm_tags(&mut out);
        self.place();
        self.advertise_if_due(&mut out);
        self.broadcast_bytes_if_due(ev.now_ns, &mut out);
        self.reconcile(&mut out);
        // Acknowledge only what went out on an earlier call: what this one
        // emitted lands 2 ms from now.
        self.note_placements(ev.now_ns);
        self.promote_placed(ev.now_ns);
        // Forget this and we get exactly one wake-up for the whole run.
        out.push(actions::schedule_timer(control::TICK_NS));
        out
    }
}

switch_program!(OurSwitch);
