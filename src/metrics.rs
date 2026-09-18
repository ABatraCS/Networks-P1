//! Traffic, path and control-plane measurements taken from a `.simlog`.
//!
//! The scorer next door answers "did the program pass". This answers "what
//! did it cost, and how well did it route" — the numbers a design document
//! wants to quote and could not previously reproduce from anything in the
//! tree.
//!
//! Five things get measured here.
//!
//! - **Traffic by protocol.** Every link traversal a packet makes, weighted
//!   by its size. Customer traffic is IP protocol 0; anything else is a
//!   protocol the program invented, which makes the split between payload
//!   and overhead fall out for free without the scorer knowing a thing
//!   about the program's wire format.
//! - **Byte-hops.** The same quantity, summed: `size * hops` over the whole
//!   run, which is the capacity the run actually spent. A route two hops
//!   longer than it needed to be costs twice here, which is the point.
//! - **Stretch.** Actual hops against the shortest path that existed *at
//!   the moment the packet was sent*. Links come and go in Part 2, so a
//!   single all-links shortest path would score a correct reroute as a
//!   failure; see [`Topology`].
//! - **Latency.** First switch ingress to delivery, as percentiles.
//! - **Control-plane churn.** Table installs and deletes, which is the
//!   other cost a flooding design can run away with.
//!
//! # How traversals are counted
//!
//! One `PacketIngress` frame is one link traversal that landed on a switch:
//! the simulator logs an ingress on arrival, and a packet the link dropped
//! never arrives. Counting ingresses therefore counts bytes that actually
//! went over a cable, not bytes that were offered to one.
//!
//! The traversals an ingress-based count misses are the ones that end at an
//! app, since apps are not switches and log no ingress. Two kinds exist and
//! both are added back:
//!
//! - A workload packet's last hop. The scorer knows its size and protocol
//!   from the ingress it already saw, so it is attributed exactly.
//! - A control packet a program sent down a customer-facing port — which
//!   `our_switch` does every tick, because greeting a port is how it finds
//!   out whether a switch or a customer is on the far side. These are
//!   counted and weighed from the egress frame, but that frame carries no
//!   protocol number and the packet is seen nowhere else, so they land in
//!   one bucket rather than in a protocol row. Putting `ip_proto` into
//!   `PacketEgress` would close that, at the cost of a log format version.
//!
//! A traversal is **core** if it arrived on a link between two switches and
//! **access** if it arrived on a link to an app. Only core links carry
//! control traffic, so only core links are in the per-link denominator.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::sim_log::{DropReasonW, NodeRefW};

// ---------------------------------------------------------------------------
// Outputs
// ---------------------------------------------------------------------------

/// What one IP protocol number cost, over the whole run.
#[derive(Debug, Clone)]
pub struct ProtoStat {
    pub proto: u8,
    /// True if any packet on this protocol ran between two app addresses
    /// the world declares. That is the definition of workload traffic, and
    /// everything else is the program's own overhead.
    pub workload: bool,
    /// Link traversals, not packets: a packet crossing four cables counts
    /// four times.
    pub traversals: u64,
    /// `size * traversals`, split by what kind of cable it crossed.
    pub core_bytes: u64,
    pub access_bytes: u64,
}

impl ProtoStat {
    pub fn bytes(&self) -> u64 {
        self.core_bytes + self.access_bytes
    }
}

/// Actual hops against the ideal, over delivered packets in the scored
/// window.
#[derive(Debug, Clone, Default)]
pub struct StretchStat {
    pub packets: u64,
    pub total_hops: u64,
    pub total_ideal: u64,
    /// How many packets took exactly the shortest path available to them.
    pub at_ideal: u64,
    /// Extra hops beyond ideal, bucketed: index 0 is +1, 1 is +2, and the
    /// last bucket is +4 or worse.
    pub extra: [u64; 4],
    pub worst_extra: u32,
    /// Packets that took *fewer* hops than the topology allows. Always
    /// zero; a nonzero value means the app-to-switch map or the epoch
    /// indexing is wrong, so it is reported rather than hidden.
    pub impossible: u64,
    /// Delivered packets whose endpoints were partitioned at send time,
    /// which have no ideal to compare against.
    pub unscored: u64,
}

impl StretchStat {
    /// Mean hops per delivered packet.
    pub fn mean_hops(&self) -> f64 {
        if self.packets == 0 {
            0.0
        } else {
            self.total_hops as f64 / self.packets as f64
        }
    }

    pub fn mean_ideal(&self) -> f64 {
        if self.packets == 0 {
            0.0
        } else {
            self.total_ideal as f64 / self.packets as f64
        }
    }

    /// Mean actual over mean ideal. 1.0 is perfect.
    pub fn ratio(&self) -> f64 {
        if self.total_ideal == 0 {
            0.0
        } else {
            self.total_hops as f64 / self.total_ideal as f64
        }
    }
}

/// End-to-end delivery latency, in microseconds.
#[derive(Debug, Clone, Default)]
pub struct LatencyStat {
    pub samples: u64,
    pub p50_us: u64,
    pub p90_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
}

/// How far packets that never arrived got before they died.
///
/// A packet with nowhere to go should be dropped by the first switch that
/// looks at it. Every hop past that is a cable and a pipeline spent moving
/// a packet that was never going to be delivered, and the far end of the
/// range — a packet crossing the whole network to be dropped at the last
/// switch — means every switch on the path held a route that pointed into
/// a hole.
///
/// Depth is counted in switch arrivals, so the minimum is 1: the packet
/// reached one switch and stopped. A packet dropped on its very first
/// cable, before reaching any switch, logs no ingress and is invisible to
/// the scorer entirely, here and in `sent`.
#[derive(Debug, Clone, Default)]
pub struct WasteStat {
    pub packets: u64,
    pub total_hops: u64,
    /// `size * hops`, the capacity spent carrying packets that never
    /// arrived. A subset of [`MetricsReport::byte_hops`].
    pub wasted_bytes: u64,
    /// Died at the first switch they reached — the cheapest possible place
    /// to discover there is no route.
    pub at_first_hop: u64,
    /// Travelled at least as far as a whole path would have taken them and
    /// died anyway. Every switch along the way had a route pointing at the
    /// next one, and the last had nothing.
    pub reached_end: u64,
    /// Packets whose endpoints had a computable ideal at send time, and
    /// the sum of those ideals, so the two means are comparable.
    pub with_ideal: u64,
    pub total_ideal: u64,
    pub worst_hops: u32,
    /// Per drop reason: `(packets, total hops)`. Which cause is expensive
    /// matters more than which is common — a no-route drop at hop 1 is the
    /// system working, and the same drop at hop 6 is five switches wrong.
    pub by_reason: BTreeMap<String, (u64, u64)>,
}

impl WasteStat {
    pub fn mean_hops(&self) -> f64 {
        if self.packets == 0 {
            0.0
        } else {
            self.total_hops as f64 / self.packets as f64
        }
    }

    /// Mean ideal path length for the same packets, where one existed.
    pub fn mean_ideal(&self) -> f64 {
        if self.with_ideal == 0 {
            0.0
        } else {
            self.total_ideal as f64 / self.with_ideal as f64
        }
    }
}

/// The measurements that need one packet at a time rather than one frame
/// at a time, which is why the scorer computes them and [`Traffic::finish`]
/// only carries them through.
#[derive(Debug, Clone, Default)]
pub struct PerPacket {
    pub stretch: StretchStat,
    pub latency: LatencyStat,
    pub waste: WasteStat,
    pub cold_losses: u64,
    pub converged_us: Option<u64>,
    pub clean_until_ms: Option<u64>,
}

/// Everything [`Traffic`] ends up with. Held by the report card.
#[derive(Debug, Clone, Default)]
pub struct MetricsReport {
    /// Whole run, one row per protocol, heaviest first.
    pub protos: Vec<ProtoStat>,
    /// `size * hops` over every packet and every cable, the whole run.
    pub byte_hops: u64,
    /// Core links, counted once each; the per-direction rate divides by
    /// twice this.
    pub core_links: usize,
    pub run_ms: u64,
    /// Busiest core link over the whole run: `(a, b, bytes)`.
    pub busiest_link: Option<(u32, u32, u64)>,
    /// Control traversals down an access link, `(traversals, bytes)`. Real
    /// cost, counted in `byte_hops`, but with no protocol to file it under.
    pub to_app_control: (u64, u64),

    pub stretch: StretchStat,
    pub latency: LatencyStat,
    pub waste: WasteStat,

    /// How many packets went missing before the first link event: the
    /// price of not knowing the topology yet. Zero is the interesting
    /// value, and it is rarely zero — a program that learns its customer
    /// from the first packet to arrive has usually dropped that packet.
    pub cold_losses: u64,
    /// When the send time of the last of those was, in microseconds.
    /// Convergence happens inside the first millisecond here, so
    /// milliseconds would round it all to zero. `None` means a link went
    /// down before the run settled and the question cannot be answered;
    /// `Some` with `cold_losses == 0` means nothing was lost at all.
    pub converged_us: Option<u64>,
    /// Ceiling on the above: if a link went down at this time, convergence
    /// had at most this long to happen.
    pub clean_until_ms: Option<u64>,

    pub installs: u64,
    pub deletes: u64,
    pub switches: usize,
}

impl MetricsReport {
    /// Control traffic in kbps per link direction, averaged over the run
    /// and over every core link. This is the number a scaling argument
    /// wants, and the denominator is stated in the rendered output because
    /// it is the part that gets misquoted.
    pub fn core_kbps_per_direction(&self, bytes: u64) -> f64 {
        let dirs = (self.core_links * 2) as f64;
        let secs = self.run_ms as f64 / 1000.0;
        if dirs == 0.0 || secs == 0.0 {
            return 0.0;
        }
        (bytes as f64 * 8.0) / secs / dirs / 1000.0
    }

    /// Kbps in one direction on *one* cable. Same arithmetic as
    /// [`Self::core_kbps_per_direction`] with the network-wide denominator
    /// taken out, which is the difference between "what a link carries" and
    /// "what the average link carries".
    pub fn kbps_on_one_link(&self, bytes: u64) -> f64 {
        let secs = self.run_ms as f64 / 1000.0;
        if secs == 0.0 {
            return 0.0;
        }
        (bytes as f64 * 8.0) / secs / 2.0 / 1000.0
    }

    /// Every byte that crossed a switch-to-switch cable, workload and
    /// control together. This, not `byte_hops`, is what belongs over a
    /// core-link denominator: `byte_hops` also counts the access cables,
    /// which would make the average a link is compared against larger than
    /// any link.
    pub fn core_bytes(&self) -> u64 {
        self.protos.iter().map(|p| p.core_bytes).sum()
    }

    pub fn control_core_bytes(&self) -> u64 {
        self.protos
            .iter()
            .filter(|p| !p.workload)
            .map(|p| p.core_bytes)
            .sum()
    }

    pub fn workload_bytes(&self) -> u64 {
        self.protos
            .iter()
            .filter(|p| p.workload)
            .map(|p| p.bytes())
            .sum()
    }

    /// The report-card section, as lines. The scorer owns the framing.
    pub fn render_lines(&self) -> Vec<String> {
        let mut o = Vec::new();
        if self.protos.is_empty() {
            return o;
        }

        o.push(" TRAFFIC  (whole run, every link traversal weighted by packet size)".into());
        o.push(format!(
            "   {:>10}  {:>12}  {:>9}  {:>10}  {}",
            "traversals", "byte-hops", "share", "kbps/dir", "protocol"
        ));
        let total = self.byte_hops.max(1);
        for p in &self.protos {
            o.push(format!(
                "   {:>10}  {:>12}  {:>8.2}%  {:>10.1}  proto {} ({})",
                p.traversals,
                p.bytes(),
                100.0 * p.bytes() as f64 / total as f64,
                self.core_kbps_per_direction(p.core_bytes),
                p.proto,
                if p.workload { "workload" } else { "control" },
            ));
        }
        if self.to_app_control.0 > 0 {
            o.push(format!(
                "   {:>10}  {:>12}  {:>8.2}%  {:>10}  control down a customer port",
                self.to_app_control.0,
                self.to_app_control.1,
                100.0 * self.to_app_control.1 as f64 / total as f64,
                "-",
            ));
            o.push(
                "                                                 (no protocol on the egress frame)"
                    .into(),
            );
        }
        o.push(format!(
            "   {} byte-hops total; control is {:.1} kbps per link direction over {} core links",
            self.byte_hops,
            self.core_kbps_per_direction(self.control_core_bytes()),
            self.core_links,
        ));
        if let Some((a, b, bytes)) = self.busiest_link {
            o.push(format!(
                "   busiest core link {a}-{b}: {bytes} bytes, {:.1} kbps on that cable\
                 \n   per direction, against a {:.1} kbps average",
                self.kbps_on_one_link(bytes),
                self.core_kbps_per_direction(self.core_bytes()),
            ));
        }
        o.push(String::new());

        let s = &self.stretch;
        if s.packets > 0 {
            o.push(" PATH QUALITY  (delivered packets in the scored window)".into());
            o.push(format!(
                "   {:.3} hops on average against an ideal of {:.3}, stretch {:.4}x",
                s.mean_hops(),
                s.mean_ideal(),
                s.ratio(),
            ));
            o.push(format!(
                "   {} of {} packets ({:.2}%) took a shortest path available when they were sent",
                s.at_ideal,
                s.packets,
                100.0 * s.at_ideal as f64 / s.packets as f64,
            ));
            let over: u64 = s.extra.iter().sum();
            if over > 0 {
                o.push(format!(
                    "   over ideal: +1 hop {}, +2 {}, +3 {}, +4 or worse {} (worst +{})",
                    s.extra[0], s.extra[1], s.extra[2], s.extra[3], s.worst_extra,
                ));
            }
            if s.unscored > 0 {
                o.push(format!(
                    "   {} delivered packets are not scored here: their endpoints were\
                     \n   partitioned at send time, so there was no ideal to beat.",
                    s.unscored
                ));
            }
            if s.impossible > 0 {
                o.push(format!(
                    "   ! {} packets took fewer hops than the topology allows. That is a\
                     \n   ! measurement bug in this section, not a program result.",
                    s.impossible
                ));
            }
            o.push(String::new());
        }

        let w = &self.waste;
        if w.packets > 0 {
            o.push(" WASTED WORK  (packets that never arrived, in the scored window)".into());
            o.push(format!(
                "   {} packets died {:.2} hops in, against a {:.2}-hop path to where\
                 \n   they were going",
                w.packets,
                w.mean_hops(),
                w.mean_ideal(),
            ));
            o.push(format!(
                "   {} ({:.1}%) died at the first switch they reached, which is the\
                 \n   cheapest place to find out; worst went {} hops",
                w.at_first_hop,
                100.0 * w.at_first_hop as f64 / w.packets as f64,
                w.worst_hops,
            ));
            if w.reached_end > 0 {
                o.push(format!(
                    "   {} ({:.1}%) got at least as far as a whole path would have taken\
                     \n   them and died anyway: every switch on the way had a route, and\
                     \n   the last one had nothing",
                    w.reached_end,
                    100.0 * w.reached_end as f64 / w.packets as f64,
                ));
            }
            o.push(format!(
                "   {} byte-hops spent carrying them, {:.4}% of everything the run moved",
                w.wasted_bytes,
                100.0 * w.wasted_bytes as f64 / self.byte_hops.max(1) as f64,
            ));
            for (reason, (n, hops)) in &w.by_reason {
                o.push(format!(
                    "     {n:>8}  died {:.2} hops in  —  {reason}",
                    *hops as f64 / (*n).max(1) as f64
                ));
            }
            o.push(String::new());
        }

        let l = &self.latency;
        if l.samples > 0 {
            o.push(" LATENCY  (first switch ingress to delivery)".into());
            o.push(format!(
                "   p50 {} us, p90 {} us, p99 {} us, max {} us, over {} packets",
                l.p50_us, l.p90_us, l.p99_us, l.max_us, l.samples,
            ));
            o.push(String::new());
        }

        o.push(" CONTROL PLANE".into());
        match (self.converged_us, self.cold_losses) {
            (None, _) => o.push(
                "   a link went down before the run settled, so cold-start convergence\
                 \n   cannot be separated from recovery here"
                    .into(),
            ),
            (Some(_), 0) => o.push(
                "   nothing was lost before the first link event: the network was already\
                 \n   converged when the first packet went out"
                    .into(),
            ),
            (Some(us), n) => {
                o.push(format!(
                    "   {n} packets lost learning the topology; the last of them was sent\
                     \n   at t={us} us"
                ));
                if let Some(until) = self.clean_until_ms {
                    o.push(format!(
                        "   the run was clean for {until} ms after that, until the first link event"
                    ));
                }
            }
        }
        o.push(format!(
            "   {} table installs and {} deletes across {} switches, {:.1} installs\
             \n   per switch per second",
            self.installs,
            self.deletes,
            self.switches,
            if self.switches == 0 || self.run_ms == 0 {
                0.0
            } else {
                self.installs as f64 / self.switches as f64 / (self.run_ms as f64 / 1000.0)
            },
        ));
        o.push(String::new());
        o
    }
}

// ---------------------------------------------------------------------------
// The switch graph, as it stood at each moment
// ---------------------------------------------------------------------------

/// Shortest paths between switches, one snapshot per topology change.
///
/// Part 2 runs cut links and restore them, so "the shortest path" is not
/// one number: a packet sent while a link is down should be judged against
/// the paths that were actually available to it. Every `LinkFailed` or
/// `LinkRestored` frame opens a new **epoch**, packets remember the epoch
/// they were sent in, and distances are computed per epoch.
///
/// There are as many epochs as link events plus one — a dozen in practice —
/// and each costs one breadth-first search per switch over a graph of at
/// most a few hundred edges, so all of them together are cheaper than one
/// pass over the log.
pub struct Topology {
    /// Link id -> the two switches it joins.
    links: HashMap<u32, (u32, u32)>,
    switches: Vec<u32>,
    /// Which links were down during each epoch.
    epochs: Vec<BTreeSet<u32>>,
    /// Lazily filled per epoch: `(from, to) -> hops`. A missing pair is a
    /// partitioned pair.
    cache: HashMap<u32, HashMap<(u32, u32), u32>>,
}

impl Topology {
    fn new(links: HashMap<u32, (u32, u32)>, epochs: Vec<BTreeSet<u32>>) -> Self {
        let mut switches: BTreeSet<u32> = BTreeSet::new();
        for (a, b) in links.values() {
            switches.insert(*a);
            switches.insert(*b);
        }
        Self {
            links,
            switches: switches.into_iter().collect(),
            epochs,
            cache: HashMap::new(),
        }
    }

    /// Hops between two switches in the given epoch, or `None` if they were
    /// partitioned. Same switch is zero.
    pub fn dist(&mut self, epoch: u32, from: u32, to: u32) -> Option<u32> {
        if from == to {
            return Some(0);
        }
        if !self.cache.contains_key(&epoch) {
            let table = self.solve(epoch);
            self.cache.insert(epoch, table);
        }
        self.cache
            .get(&epoch)
            .and_then(|t| t.get(&(from, to)))
            .copied()
    }

    fn solve(&self, epoch: u32) -> HashMap<(u32, u32), u32> {
        let empty = BTreeSet::new();
        let down = self.epochs.get(epoch as usize).unwrap_or(&empty);

        let mut adj: HashMap<u32, Vec<u32>> = HashMap::new();
        for s in &self.switches {
            adj.entry(*s).or_default();
        }
        for (id, (a, b)) in &self.links {
            if down.contains(id) {
                continue;
            }
            adj.entry(*a).or_default().push(*b);
            adj.entry(*b).or_default().push(*a);
        }

        let mut out = HashMap::new();
        for start in &self.switches {
            let mut seen: HashMap<u32, u32> = HashMap::new();
            seen.insert(*start, 0);
            let mut q = VecDeque::new();
            q.push_back(*start);
            while let Some(n) = q.pop_front() {
                let d = seen[&n];
                for m in adj.get(&n).map(|v| v.as_slice()).unwrap_or(&[]) {
                    if !seen.contains_key(m) {
                        seen.insert(*m, d + 1);
                        q.push_back(*m);
                    }
                }
            }
            for (node, d) in seen {
                if node != *start {
                    out.insert((*start, node), d);
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// The accumulator, fed one frame at a time
// ---------------------------------------------------------------------------

/// Per-protocol running totals, before they become [`ProtoStat`].
#[derive(Default)]
struct ProtoAcc {
    traversals: u64,
    core_bytes: u64,
    access_bytes: u64,
    workload: bool,
}

/// Fed from the scorer's single pass over the log.
///
/// Everything here is protocol-agnostic. It knows what the simulator wrote
/// down and nothing about what any switch program meant by it.
#[derive(Default)]
pub struct Traffic {
    /// Switch-to-switch links only: `id -> (lo, hi)`.
    core_links: HashMap<u32, (u32, u32)>,
    /// Which link a switch port faces, for both core and access links.
    port_link: HashMap<(u32, u16), u32>,
    /// Links incident to each switch, for the drop-cause inference.
    switch_links: HashMap<u32, Vec<u32>>,
    /// The access link each app hangs off, same purpose.
    app_link: HashMap<u32, u32>,

    /// Links down right now, and the sequence of down-sets over the run.
    down: HashSet<u32>,
    epochs: Vec<BTreeSet<u32>>,

    /// Links with an app on one end, which is where the protocol-blind
    /// accounting in [`Traffic::on_access_egress`] applies.
    access_links: HashSet<u32>,

    by_proto: BTreeMap<u8, ProtoAcc>,
    by_link: HashMap<u32, u64>,
    to_app_traversals: u64,
    to_app_bytes: u64,

    installs: u64,
    deletes: u64,
    switches: HashSet<u32>,

    byte_hops: u64,
}

impl Traffic {
    pub fn new() -> Self {
        Self {
            epochs: vec![BTreeSet::new()],
            ..Default::default()
        }
    }

    /// The epoch any packet seen right now belongs to.
    pub fn epoch(&self) -> u32 {
        self.epochs.len() as u32 - 1
    }

    pub fn on_switch_added(&mut self, id: u32) {
        self.switches.insert(id);
    }

    pub fn on_link_added(&mut self, id: u32, a: NodeRefW, a_port: u16, b: NodeRefW, b_port: u16) {
        for (end, port) in [(&a, a_port), (&b, b_port)] {
            match end {
                NodeRefW::Switch(s) => {
                    self.port_link.insert((*s, port), id);
                    self.switch_links.entry(*s).or_default().push(id);
                }
                NodeRefW::App(app) => {
                    self.app_link.insert(*app, id);
                    self.access_links.insert(id);
                }
            }
        }
        if let (NodeRefW::Switch(x), NodeRefW::Switch(y)) = (&a, &b) {
            let (x, y) = (*x, *y);
            self.core_links.insert(id, (x.min(y), x.max(y)));
        }
    }

    /// A link changed state. Opens a new epoch whatever the direction,
    /// because a link coming back changes the ideal path just as much as
    /// one going away.
    pub fn on_link_event(&mut self, id: u32, down: bool) {
        if down {
            self.down.insert(id);
        } else {
            self.down.remove(&id);
        }
        let now: BTreeSet<u32> = self.down.iter().copied().collect();
        self.epochs.push(now);
    }

    /// One link traversal that landed on a switch. `workload` is the
    /// scorer's verdict on whether this packet runs between two declared
    /// app addresses; it is what separates payload from overhead without
    /// this module knowing any program's protocol numbers.
    pub fn on_ingress(&mut self, switch: u32, port: u16, proto: u8, size: u64, workload: bool) {
        let core = self
            .port_link
            .get(&(switch, port))
            .is_some_and(|id| self.core_links.contains_key(id));

        let e = self.by_proto.entry(proto).or_default();
        e.traversals += 1;
        e.workload |= workload;
        if core {
            e.core_bytes += size;
        } else {
            e.access_bytes += size;
        }
        self.byte_hops += size;

        if let Some(id) = self.port_link.get(&(switch, port)) {
            if self.core_links.contains_key(id) {
                *self.by_link.entry(*id).or_insert(0) += size;
            }
        }
    }

    /// The last traversal of a delivered packet, switch to app, which logs
    /// no ingress because the far end is not a switch.
    pub fn on_delivery(&mut self, proto: u8, size: u64, workload: bool) {
        let e = self.by_proto.entry(proto).or_default();
        e.traversals += 1;
        e.workload |= workload;
        e.access_bytes += size;
        self.byte_hops += size;
    }

    /// A packet a switch put onto an access link that the scorer does not
    /// recognise as workload: a control packet on its way to a customer
    /// port. It costs the cable exactly as much as anything else, so it is
    /// weighed, but the egress frame carries no protocol number to file it
    /// under. Returns whether the link was an access link at all.
    pub fn on_access_egress(&mut self, link: u32, size: u64) -> bool {
        if !self.access_links.contains(&link) {
            return false;
        }
        self.to_app_traversals += 1;
        self.to_app_bytes += size;
        self.byte_hops += size;
        true
    }

    pub fn on_table_op(&mut self, switch: u32, install: bool) {
        self.switches.insert(switch);
        if install {
            self.installs += 1;
        } else {
            self.deletes += 1;
        }
    }

    /// Split the simulator's one "link down or queue full" verdict in two.
    ///
    /// The log records which node dropped a packet but not which of its
    /// links refused it, so this is an inference: if any link touching that
    /// node was down at the time, the drop is attributed to the outage,
    /// and otherwise to a full queue. It is wrong in one case — a node with
    /// one link down and a different link's queue overflowing — which is
    /// why both labels say so. The exact fix is a separate `LinkDown` drop
    /// reason in the simulator, where `l.failed` is in scope at the drop
    /// site; that changes the log format, so it is not done here.
    pub fn drop_label(&self, at: &NodeRefW, reason: &DropReasonW) -> Option<&'static str> {
        if !matches!(reason, DropReasonW::LinkDrop) {
            return None;
        }
        let touched_down = match at {
            NodeRefW::Switch(s) => self
                .switch_links
                .get(s)
                .is_some_and(|ls| ls.iter().any(|id| self.down.contains(id))),
            NodeRefW::App(a) => self.app_link.get(a).is_some_and(|id| self.down.contains(id)),
        };
        Some(if touched_down {
            "link down (inferred)"
        } else {
            "queue full (inferred)"
        })
    }

    /// Hand back the per-epoch shortest-path oracle. Consumes the epoch
    /// list, so call it once the log has been read.
    pub fn topology(&self) -> Topology {
        Topology::new(self.core_links.clone(), self.epochs.clone())
    }

    /// Roll up everything but the per-packet measurements, which the
    /// scorer computes and hands back in `per_packet`.
    pub fn finish(self, run_ms: u64, per_packet: PerPacket) -> MetricsReport {
        let PerPacket {
            stretch,
            latency,
            waste,
            cold_losses,
            converged_us,
            clean_until_ms,
        } = per_packet;
        let mut protos: Vec<ProtoStat> = self
            .by_proto
            .iter()
            .map(|(proto, a)| ProtoStat {
                proto: *proto,
                workload: a.workload,
                traversals: a.traversals,
                core_bytes: a.core_bytes,
                access_bytes: a.access_bytes,
            })
            .collect();
        protos.sort_by_key(|p| std::cmp::Reverse(p.bytes()));

        let busiest = self
            .by_link
            .iter()
            .max_by_key(|(_, bytes)| **bytes)
            .and_then(|(id, bytes)| self.core_links.get(id).map(|(a, b)| (*a, *b, *bytes)));

        MetricsReport {
            protos,
            byte_hops: self.byte_hops,
            core_links: self.core_links.len(),
            run_ms,
            busiest_link: busiest,
            to_app_control: (self.to_app_traversals, self.to_app_bytes),
            stretch,
            latency,
            waste,
            cold_losses,
            converged_us,
            clean_until_ms,
            installs: self.installs,
            deletes: self.deletes,
            switches: self.switches.len(),
        }
    }
}

/// Percentiles over an unsorted sample, in microseconds. Sorts in place.
pub fn latency_stat(samples: &mut Vec<u64>) -> LatencyStat {
    if samples.is_empty() {
        return LatencyStat::default();
    }
    samples.sort_unstable();
    let at = |q: f64| -> u64 {
        let i = ((samples.len() as f64 - 1.0) * q).round() as usize;
        samples[i] / 1000
    };
    LatencyStat {
        samples: samples.len() as u64,
        p50_us: at(0.50),
        p90_us: at(0.90),
        p99_us: at(0.99),
        max_us: samples[samples.len() - 1] / 1000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> Traffic {
        let mut t = Traffic::new();
        for id in 0..3 {
            t.on_switch_added(id);
        }
        // 0-1 is link 0, 1-2 is link 1, 0-2 is link 2.
        t.on_link_added(0, NodeRefW::Switch(0), 0, NodeRefW::Switch(1), 0);
        t.on_link_added(1, NodeRefW::Switch(1), 1, NodeRefW::Switch(2), 1);
        t.on_link_added(2, NodeRefW::Switch(0), 2, NodeRefW::Switch(2), 2);
        t
    }

    #[test]
    fn distances_follow_the_epoch() {
        let mut t = triangle();
        let e0 = t.epoch();
        t.on_link_event(2, true); // 0-2 dies
        let e1 = t.epoch();
        t.on_link_event(2, false); // and comes back
        let e2 = t.epoch();

        let mut topo = t.topology();
        assert_eq!(topo.dist(e0, 0, 2), Some(1), "direct link in epoch 0");
        assert_eq!(topo.dist(e1, 0, 2), Some(2), "the long way round while cut");
        assert_eq!(topo.dist(e2, 0, 2), Some(1), "direct again once restored");
        assert_eq!(topo.dist(e0, 1, 1), Some(0));
    }

    #[test]
    fn a_partitioned_pair_has_no_distance() {
        let mut t = triangle();
        t.on_link_event(1, true);
        t.on_link_event(2, true); // switch 2 is now cut off
        let e = t.epoch();
        let mut topo = t.topology();
        assert_eq!(topo.dist(e, 0, 2), None);
        assert_eq!(topo.dist(e, 0, 1), Some(1));
    }

    #[test]
    fn traffic_splits_by_protocol_and_cable() {
        let mut t = triangle();
        t.on_link_added(3, NodeRefW::Switch(0), 9, NodeRefW::App(100), 0);

        t.on_ingress(1, 0, 0, 100, true); // workload, arrived on core link 0
        t.on_ingress(0, 9, 0, 100, true); // workload, arrived on the access link
        t.on_ingress(1, 0, 90, 30, false); // control, core
        t.on_ingress(2, 1, 90, 30, false); // control, core

        let r = t.finish(1000, PerPacket::default());
        assert_eq!(r.byte_hops, 260);

        let data = r.protos.iter().find(|p| p.proto == 0).unwrap();
        assert!(data.workload);
        assert_eq!((data.core_bytes, data.access_bytes), (100, 100));

        let ctrl = r.protos.iter().find(|p| p.proto == 90).unwrap();
        assert!(!ctrl.workload);
        assert_eq!((ctrl.core_bytes, ctrl.access_bytes, ctrl.traversals), (60, 0, 2));

        // 60 bytes over a 1 s run across 3 core links, both directions.
        assert!((r.core_kbps_per_direction(60) - 0.08).abs() < 1e-9);
    }

    #[test]
    fn a_drop_next_to_a_dead_link_is_read_as_the_outage() {
        let mut t = triangle();
        assert_eq!(
            t.drop_label(&NodeRefW::Switch(0), &DropReasonW::LinkDrop),
            Some("queue full (inferred)"),
        );
        t.on_link_event(0, true);
        assert_eq!(
            t.drop_label(&NodeRefW::Switch(0), &DropReasonW::LinkDrop),
            Some("link down (inferred)"),
        );
        assert_eq!(t.drop_label(&NodeRefW::Switch(0), &DropReasonW::Ttl), None);
    }

    #[test]
    fn percentiles_come_back_in_microseconds() {
        let mut s: Vec<u64> = (1..=100).map(|n| n * 1000).collect();
        let l = latency_stat(&mut s);
        assert_eq!(l.samples, 100);
        // 100 samples, so the median lands on index round(99 * 0.5) = 50.
        assert_eq!(l.p50_us, 51);
        assert_eq!(l.p99_us, 99);
        assert_eq!(l.max_us, 100);
    }
}
