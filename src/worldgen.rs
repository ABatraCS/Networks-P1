//! World generation: a topology from a seed.
//!
//! Same seed, same bytes, forever. That is the whole contract, and it is
//! why this file hand-rolls its own RNG instead of pulling in `rand`: the
//! generators in `rand` are explicitly allowed to change their output
//! across releases, and a published world that silently reshapes itself
//! when a dependency moves is worse than no generator at all.
//!
//! Every world this produces is **2-edge-connected** — no single link is a
//! bridge. That is not decoration. `Schedule::validate` rejects any failure
//! that would partition the world, so a topology with a bridge hands the
//! failure generator a smaller candidate set, and a topology that is a tree
//! hands it an empty one. Rather than generate hopefully and check, each
//! family builds a skeleton and then `repair_bridges` covers whatever is
//! left over.
//!
//! Difficulty lives in two knobs. `switches` grows the world, and
//! `extra_links` controls how much redundancy it has: fewer extra links
//! means longer paths, a larger diameter, and failures that force more app
//! pairs to reroute.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::world::{
    AppSpec, LinkSpec, Params, SwitchSpec, World, WorldError, WorldMeta, Workload,
};

/// Version of the generator that wrote a file. Bumped whenever output
/// changes for a fixed seed.
///
/// Numbered from 100 to stay clear of the course generator's own versions.
/// A world with `generator = 100` or above came from this file, and its
/// bytes are not the ones the course tool would have produced for that
/// seed — only worlds from the same generator are comparable by seed.
pub const GENERATOR_VERSION: u32 = 100;

/// First app id handed out, matching the shipped worlds.
const FIRST_APP_ID: u32 = 100;

// ---------------------------------------------------------------------------
// Determinism
// ---------------------------------------------------------------------------

/// splitmix64. Small, well-distributed, and — the reason it is here —
/// fully specified by these four constants, so its stream is a property of
/// this file rather than of the toolchain.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n`. Panics on `n == 0`, which is always a bug in the
    /// caller rather than a value to paper over.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "below(0) has no answer");
        self.next_u64() % n
    }

    /// Uniform in `lo..=hi`. A reversed range collapses to `lo`.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo {
            return lo;
        }
        lo + self.below(hi - lo + 1)
    }

    /// Fisher-Yates.
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            v.swap(i, j);
        }
    }

    /// One element, or `None` from an empty slice.
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        if v.is_empty() {
            return None;
        }
        let i = self.below(v.len() as u64) as usize;
        Some(&v[i])
    }
}

/// FNV-1a, hand-rolled for the same reason `Rng` is: `std`'s hasher is
/// explicitly not stable across Rust releases.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Fold the request's shape into its seed.
///
/// Without this the stream is a function of the seed alone, so seed 7 at
/// six switches and seed 7 at sixty draw the same first numbers, and the
/// four families all start from the same permutation. Everything that
/// changes what the world *is* belongs here; `params` does not, so the
/// Part 1 / Part 2 duration split does not reshape a topology.
fn derive_seed(req: &Request) -> u64 {
    let mut key = Vec::new();
    key.extend_from_slice(&req.seed.to_le_bytes());
    key.extend_from_slice(req.family.as_str().as_bytes());
    key.extend_from_slice(&req.switches.to_le_bytes());
    key.extend_from_slice(&req.extra_links.unwrap_or(u32::MAX).to_le_bytes());
    fnv1a(&key)
}

// ---------------------------------------------------------------------------
// Families
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// A Hamiltonian cycle plus chords. Two disjoint paths between every
    /// pair, and the diameter shrinks as chords are added.
    RingChords,
    /// Row-major mesh. The longest diameter of the four for a given size,
    /// so the slowest to converge.
    Grid,
    /// Two hubs, every spoke on both. A single hub would make every spoke
    /// link a bridge, which is why the shipped hub worlds are dual-hub too.
    HubSpoke,
    /// Two rings joined at a narrow waist. Failing a waist link reroutes
    /// every pair that crosses it, which is the largest blast radius any
    /// of these families can produce.
    Dumbbell,
    /// Two hubs, each carrying its own spokes, joined by two routes that
    /// share no link: one direct, one through a relay switch.
    ///
    /// Unlike `HubSpoke`, a spoke belongs to exactly one hub. The point is
    /// the pair of routes, not the spokes: each hub has two ports that
    /// both lead to the other hub, so a program keying its forwarding
    /// state by destination rather than by port has two ports to choose
    /// between and has to keep both straight when one of them dies.
    ///
    /// The closest this format can get to two parallel links between one
    /// pair of switches, which `World::validate` rejects as a duplicate.
    DualHub,
}

impl Family {
    pub const ALL: [Family; 5] = [
        Family::RingChords,
        Family::Grid,
        Family::HubSpoke,
        Family::Dumbbell,
        Family::DualHub,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Family::RingChords => "ring_chords",
            Family::Grid => "grid",
            Family::HubSpoke => "hub_spoke",
            Family::Dumbbell => "dumbbell",
            Family::DualHub => "dual_hub",
        }
    }

    /// Fewest switches this family needs, at its default link count.
    pub fn min_switches(&self) -> u32 {
        self.min_switches_for(self.default_extra_links(u32::MAX))
    }

    /// Fewest switches this family needs once `extra` is known. Only
    /// `DualHub` cares: each extra route costs a relay switch, which comes
    /// out of the same budget as the spokes.
    pub fn min_switches_for(&self, extra: u32) -> u32 {
        match self {
            Family::RingChords => 3,
            Family::Grid => 4,
            // Two hubs and two spokes. With one spoke the "ring" is a
            // triangle, which is really a ring, not a hub.
            Family::HubSpoke => 4,
            // Three per side, because each side is a ring.
            Family::Dumbbell => 6,
            // Two hubs, one relay per route past the direct one, and at
            // least one spoke on each hub.
            Family::DualHub => 5 + extra,
        }
    }

    /// Whether every link in this family should lie on a cycle.
    ///
    /// True wherever the shape allows it, and the generator repairs any
    /// bridge the skeleton leaves behind. False for `DualHub`, where a
    /// spoke hanging off a single hub *is* the shape: repairing those
    /// bridges would attach every spoke to both hubs and turn it back
    /// into `HubSpoke`.
    pub fn bridgeless(&self) -> bool {
        !matches!(self, Family::DualHub)
    }

    /// Extra edges beyond the skeleton, when the request does not say.
    fn default_extra_links(&self, n: u32) -> u32 {
        match self {
            Family::RingChords => (n / 5).max(1),
            // The mesh already carries its own redundancy.
            Family::Grid => 0,
            // Spokes are fully attached; more edges would make it a mesh.
            Family::HubSpoke => 0,
            // Two waist links is the minimum that survives losing one.
            Family::Dumbbell => 0,
            // One relay, so two routes between the hubs. Each extra adds
            // another relay and another route.
            Family::DualHub => 0,
        }
    }
}

impl fmt::Display for Family {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Family {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        for fam in Family::ALL {
            if fam.as_str() == s {
                return Ok(fam);
            }
        }
        let names: Vec<&str> = Family::ALL.iter().map(|f| f.as_str()).collect();
        Err(format!("unknown family `{s}`; expected one of {}", names.join(", ")))
    }
}

// ---------------------------------------------------------------------------
// Request
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Request {
    pub name: String,
    pub seed: u64,
    pub family: Family,
    pub switches: u32,
    /// Edges beyond the family's skeleton. `None` takes the family's own
    /// default. Zero is the hardest setting a family allows: longest paths,
    /// largest diameter, widest blast radius per failure.
    pub extra_links: Option<u32>,
    pub params: Params,
}

impl Request {
    pub fn new(name: impl Into<String>, family: Family, seed: u64, switches: u32) -> Self {
        Self {
            name: name.into(),
            seed,
            family,
            switches,
            extra_links: None,
            params: Params::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

pub fn generate(req: &Request) -> Result<World, WorldError> {
    let n = req.switches;
    if req.name.is_empty() {
        return Err(WorldError::Invalid("world needs a name".into()));
    }

    let extra = req
        .extra_links
        .unwrap_or_else(|| req.family.default_extra_links(n));
    let min = req.family.min_switches_for(extra);
    if n < min {
        return Err(WorldError::Invalid(format!(
            "family {} with {extra} extra links needs at least {min} switches, got {n}",
            req.family
        )));
    }

    let mut rng = Rng::new(derive_seed(req));
    let mut edges = match req.family {
        Family::RingChords => ring_chords(n, extra, &mut rng),
        Family::Grid => grid(n, extra, &mut rng),
        Family::HubSpoke => hub_spoke(n, extra, &mut rng),
        Family::Dumbbell => dumbbell(n, extra, &mut rng),
        Family::DualHub => dual_hub(n, extra, &mut rng),
    };

    // Families build a skeleton; this is what actually guarantees the
    // promise in the module header, for the families that make it.
    if req.family.bridgeless() {
        repair_bridges(n, &mut edges, &mut rng);
    }

    let links: Vec<LinkSpec> = edges
        .iter()
        .map(|&(a, b)| LinkSpec {
            a,
            b,
            capacity_mbps: None,
        })
        .collect();

    let prefixes = assign_prefixes(n, &mut rng);
    let apps: Vec<AppSpec> = (0..n)
        .map(|i| AppSpec {
            id: FIRST_APP_ID + i,
            switch: i,
            prefix: prefixes[i as usize].clone(),
        })
        .collect();

    let world = World {
        world: WorldMeta {
            name: req.name.clone(),
            seed: req.seed,
            version: 1,
            family: req.family.as_str().to_string(),
            diameter: diameter(n, &edges),
            generator: GENERATOR_VERSION,
        },
        params: req.params.clone(),
        switches: (0..n).map(|id| SwitchSpec { id, as_id: 0 }).collect(),
        links,
        apps,
        workload: Workload::AllPairsCbr {
            interval_ms: 10,
            size_bytes: 100,
        },
    };

    // Produce and check, rather than trust ourselves.
    world.validate()?;
    if req.family.bridgeless()
        && let Some((a, b)) = first_bridge(n, &edges)
    {
        return Err(WorldError::Invalid(format!(
            "generated world has a bridge at {a}-{b}; no failure could be cut there"
        )));
    }
    // A world of nothing but bridges can host no failure schedule at all,
    // since `Schedule::validate` refuses every cut that partitions. Catch
    // that here rather than at `gen-failures` time, where the world file
    // already exists and looks fine.
    if cuttable_links(n, &edges) == 0 {
        return Err(WorldError::Invalid(format!(
            "every link in '{}' is a bridge, so no failure schedule could \
             ever be cut against it",
            req.name
        )));
    }
    Ok(world)
}

// ---------------------------------------------------------------------------
// Topologies
// ---------------------------------------------------------------------------

/// Normalized, deduplicated, sorted edges. Every builder goes through this
/// so `(3, 1)` and `(1, 3)` cannot both end up in the list — which
/// `World::validate` would reject as a duplicate link.
type Edges = BTreeSet<(u32, u32)>;

fn norm(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn add(edges: &mut Edges, a: u32, b: u32) -> bool {
    if a == b {
        return false;
    }
    edges.insert(norm(a, b))
}

/// Scatter random edges until `want` of them have landed, or the graph runs
/// out of pairs to add. The attempt cap keeps a nearly-complete graph from
/// spinning; it is a bound on work, not a correctness condition.
fn scatter(edges: &mut Edges, n: u32, want: u32, rng: &mut Rng) {
    if n < 2 {
        return;
    }
    let capacity = (n as usize * (n as usize - 1)) / 2;
    let target = (edges.len() + want as usize).min(capacity);
    let mut attempts = 0;
    while edges.len() < target && attempts < 200 * (want as usize + 1) {
        attempts += 1;
        let a = rng.below(n as u64) as u32;
        let b = rng.below(n as u64) as u32;
        add(edges, a, b);
    }
}

fn ring_chords(n: u32, chords: u32, rng: &mut Rng) -> Edges {
    let mut order: Vec<u32> = (0..n).collect();
    rng.shuffle(&mut order);

    let mut edges = Edges::new();
    for i in 0..n as usize {
        add(&mut edges, order[i], order[(i + 1) % n as usize]);
    }
    scatter(&mut edges, n, chords, rng);
    edges
}

fn grid(n: u32, extra: u32, rng: &mut Rng) -> Edges {
    // Near-square, so the diameter grows like sqrt(n) rather than n.
    let cols = ((n as f64).sqrt().round() as u32).clamp(2, n);

    let mut order: Vec<u32> = (0..n).collect();
    rng.shuffle(&mut order);
    let at = |id: u32| order[id as usize];

    let mut edges = Edges::new();
    for id in 0..n {
        let col = id % cols;
        if col + 1 < cols && id + 1 < n {
            add(&mut edges, at(id), at(id + 1));
        }
        if id + cols < n {
            add(&mut edges, at(id), at(id + cols));
        }
    }
    // A partial last row can leave a dangling node; `repair_bridges` covers
    // it. Extra edges are chords across the mesh.
    scatter(&mut edges, n, extra, rng);
    edges
}

fn hub_spoke(n: u32, extra: u32, rng: &mut Rng) -> Edges {
    let mut order: Vec<u32> = (0..n).collect();
    rng.shuffle(&mut order);
    let (hubs, spokes) = order.split_at(2);

    let mut edges = Edges::new();
    add(&mut edges, hubs[0], hubs[1]);
    for &s in spokes {
        add(&mut edges, hubs[0], s);
        add(&mut edges, hubs[1], s);
    }
    scatter(&mut edges, n, extra, rng);
    edges
}

fn dumbbell(n: u32, extra: u32, rng: &mut Rng) -> Edges {
    let mut order: Vec<u32> = (0..n).collect();
    rng.shuffle(&mut order);
    let (left, right) = order.split_at(n as usize / 2);

    let mut edges = Edges::new();
    for side in [left, right] {
        for i in 0..side.len() {
            add(&mut edges, side[i], side[(i + 1) % side.len()]);
        }
    }

    // Two waist links minimum: with one, the waist is a bridge and no
    // failure could ever be cut there. Each extra link widens the waist,
    // which is exactly what makes the world easier.
    let waist = 2 + extra;
    let mut placed = 0;
    let mut attempts = 0;
    while placed < waist && attempts < 200 * waist as usize {
        attempts += 1;
        let a = *rng.pick(left).expect("left side is non-empty");
        let b = *rng.pick(right).expect("right side is non-empty");
        if add(&mut edges, a, b) {
            placed += 1;
        }
    }
    edges
}

/// Two hubs with their own spokes, joined by `1 + extra` routes that share
/// no link and no switch except the hubs themselves.
///
/// The first route is the hubs wired directly together; each one after
/// that goes through a relay of its own. So every hub ends up with
/// `1 + extra` ports all leading to the same place, which is the property
/// worth testing: killing one of those routes must move traffic onto
/// another port to the same neighbourhood rather than anywhere new.
///
/// The spokes are bridges by construction, and deliberately left that way
/// — see `Family::bridgeless`. Only the routes between the hubs can be
/// cut, which is exactly where a schedule should be spending its events.
fn dual_hub(n: u32, extra: u32, rng: &mut Rng) -> Edges {
    let mut order: Vec<u32> = (0..n).collect();
    rng.shuffle(&mut order);

    let relays = 1 + extra as usize;
    let hubs = [order[0], order[1]];
    let relay_nodes = &order[2..2 + relays];
    let spokes = &order[2 + relays..];

    let mut edges = Edges::new();
    add(&mut edges, hubs[0], hubs[1]);
    for &r in relay_nodes {
        add(&mut edges, hubs[0], r);
        add(&mut edges, r, hubs[1]);
    }
    // Alternating keeps the two halves within one spoke of each other, so
    // neither hub carries the whole world.
    for (i, &s) in spokes.iter().enumerate() {
        add(&mut edges, hubs[i % 2], s);
    }
    edges
}

// ---------------------------------------------------------------------------
// Graph checks
// ---------------------------------------------------------------------------

fn adjacency(n: u32, edges: &Edges, skip: Option<(u32, u32)>) -> BTreeMap<u32, Vec<u32>> {
    let mut adj: BTreeMap<u32, Vec<u32>> = (0..n).map(|i| (i, Vec::new())).collect();
    for &(a, b) in edges {
        if skip == Some((a, b)) {
            continue;
        }
        adj.entry(a).or_default().push(b);
        adj.entry(b).or_default().push(a);
    }
    adj
}

/// Everything reachable from `start`, with one edge optionally removed.
fn reachable(n: u32, edges: &Edges, skip: Option<(u32, u32)>, start: u32) -> BTreeSet<u32> {
    let adj = adjacency(n, edges, skip);
    let mut seen = BTreeSet::new();
    let mut q = VecDeque::new();
    seen.insert(start);
    q.push_back(start);
    while let Some(x) = q.pop_front() {
        for &y in adj.get(&x).map(|v| v.as_slice()).unwrap_or(&[]) {
            if seen.insert(y) {
                q.push_back(y);
            }
        }
    }
    seen
}

/// The first edge whose removal splits the graph, if there is one.
///
/// One connectivity sweep per edge. That is more work than Tarjan's
/// linear bridge-finder, but these worlds have tens of nodes, and this
/// version is the same question the schedule validator asks — so it cannot
/// disagree with it.
fn first_bridge(n: u32, edges: &Edges) -> Option<(u32, u32)> {
    edges
        .iter()
        .copied()
        .find(|&e| reachable(n, edges, Some(e), 0).len() != n as usize)
}

/// How many links could fail on their own without splitting the graph.
/// A schedule can only ever cut these.
fn cuttable_links(n: u32, edges: &Edges) -> usize {
    edges
        .iter()
        .filter(|&&e| reachable(n, edges, Some(e), 0).len() == n as usize)
        .count()
}

/// Add edges until no bridge is left.
///
/// Each pass picks a bridge and joins the two sides it separates at some
/// other pair of nodes, which puts that bridge on a cycle. Adding an edge
/// never creates a bridge, so the count strictly falls and this terminates.
fn repair_bridges(n: u32, edges: &mut Edges, rng: &mut Rng) {
    while let Some((a, b)) = first_bridge(n, edges) {
        let side = reachable(n, edges, Some((a, b)), a);
        let mut lhs: Vec<u32> = side.iter().copied().collect();
        let mut rhs: Vec<u32> = (0..n).filter(|x| !side.contains(x)).collect();
        rng.shuffle(&mut lhs);
        rng.shuffle(&mut rhs);

        // Prefer endpoints other than the bridge's own, so the new edge
        // routes around it instead of merely doubling it up. A side that
        // holds nothing but the bridge endpoint falls back to it.
        let x = lhs.iter().copied().find(|&v| v != a).unwrap_or(a);
        let y = rhs.iter().copied().find(|&v| v != b).unwrap_or(b);
        if !add(edges, x, y) {
            // Already present, so this bridge cannot be covered that way.
            // Only reachable on a graph with one node per side and the
            // edge already in place, which is not a bridge — but bail
            // rather than spin.
            break;
        }
    }
}

/// Longest shortest-path in hops.
pub fn diameter(n: u32, edges: &Edges) -> u32 {
    let adj = adjacency(n, edges, None);
    let mut worst = 0;
    for start in 0..n {
        let mut dist: BTreeMap<u32, u32> = BTreeMap::new();
        dist.insert(start, 0);
        let mut q = VecDeque::new();
        q.push_back(start);
        while let Some(x) = q.pop_front() {
            let d = dist[&x];
            for &y in adj.get(&x).map(|v| v.as_slice()).unwrap_or(&[]) {
                if let Entry::Vacant(slot) = dist.entry(y) {
                    slot.insert(d + 1);
                    q.push_back(y);
                }
            }
        }
        worst = worst.max(dist.values().copied().max().unwrap_or(0));
    }
    worst
}

// ---------------------------------------------------------------------------
// Addressing
// ---------------------------------------------------------------------------

/// One distinct /24 per app.
///
/// The shipped worlds all use `10.0.X.0/24`, so stay in that shape while it
/// fits and only widen into the second octet for worlds too big for it.
fn assign_prefixes(n: u32, rng: &mut Rng) -> Vec<String> {
    let mut pool: Vec<u32> = if n <= 254 {
        (1..=254).collect()
    } else {
        (1..=65_534).collect()
    };
    rng.shuffle(&mut pool);
    pool.into_iter()
        .take(n as usize)
        .map(|v| format!("10.{}.{}.0/24", (v >> 8) & 0xff, v & 0xff))
        .collect()
}
