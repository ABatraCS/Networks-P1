//! # our_switch — link-state routing plus customers ranked by rate
//!
//! Every switch floods a description of *its own links* — who its live
//! neighbours are and which customer prefixes hang off it. Every switch ends
//! up holding the same graph, runs a shortest-path search over it rooted at
//! itself, and installs only which of its own cables to use. On top of that
//! (Assignment 2) every port gives each customer a queue of its own, with
//! our own control traffic in queue 0, served by strict priority: customers
//! are ranked by their measured byte rate, the lightest in queue 1 (served
//! first after control) and the heaviest last, with queue depths in
//! proportion to rate. Until every customer's rate is known the ports run
//! one equal DRR queue per customer instead.
//!
//! The code is split by who acts:
//!
//! - [`dataplane`] — what is loaded into the switch: tables, the TinyVM
//!   program, the queue layout and the ranking that rewrites it, and the
//!   drop and byte counts the switch reports back.
//! - [`control`] — greetings, liveness, link declarations, customer
//!   discovery, the advertisement flood, and the byte-report flood.
//! - [`lsa`] — the advertisement wire format.
//! - [`routes`] — the shortest-path search and the route-table diff.
//!
//! This file holds the state and the three entry points, which only say
//! *what happens in which order*; each step lives in one of the modules.
//! DESIGN.md next to this file has the reasoning behind all of it.

mod control;
mod dataplane;
mod lsa;
mod routes;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use switch_program_sdk::*;

use control::{MyPrefix, Port};
use dataplane::{Load, PROTO_BYTES, PROTO_GREETING, PROTO_LSA, Ranking};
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

    /// The route table no longer follows from the database. Set by anything
    /// that changes the graph; cleared by a `reconcile` that ran to the end.
    spf_dirty: bool,

    tick: u32,

    /// The customer contract, as told at init, in the order given. A
    /// customer's index here is its T_CUST entry id and byte slot, minus 1.
    customers: Vec<Customer>,

    /// Whether the first timer has sent the queue layout yet. `init` returns
    /// a `ProgramSetup`, which has no room for actions.
    queues_configured: bool,

    /// The customer ranking the data plane currently holds: each customer's
    /// queue and each queue's cap. `None` until the first ranking, while the
    /// ports still run the initial DRR layout. Written only by
    /// `rerank_if_due`, and only when its actions were emitted.
    ranking: Option<Ranking>,

    /// Link capacities, drop counts and byte counts. The byte counts drive
    /// the ranking; the rest is kept for traffic engineering (DESIGN.md D11).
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
            spf_dirty: false,
            tick: 0,
            customers: input.customers,
            queues_configured: false,
            ranking: None,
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
        out
    }

    /// The order is load-bearing: DESIGN.md section 5, plus D9 and D11 for
    /// the two steps A2 added in front, and the re-rank after the floods.
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = Vec::new();
        self.load.record(&ev.port_drops);
        self.configure_queues_once(&mut out);
        // Before anything is flooded, so the advertisement about to go out
        // already omits a dead neighbour and this same call stops routing
        // across it.
        self.reap_dead_ports(ev.now_ns, &mut out);
        self.greet(&mut out);
        let advertised = self.advertise_if_due(&mut out);
        let reported = self.broadcast_bytes_if_due(ev.now_ns, &mut out);
        // After the floods, and not on a tick that had one: a re-rank can
        // wait one period, and the floods have the output budget first.
        self.rerank_if_due(advertised || reported, &mut out);
        self.reconcile(&mut out);
        // Forget this and we get exactly one wake-up for the whole run.
        out.push(actions::schedule_timer(control::TICK_NS));
        out
    }
}

switch_program!(OurSwitch);
