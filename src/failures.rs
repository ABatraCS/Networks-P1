//! Failure schedules: when links die, and when they come back.
//!
//! A schedule is a separate file from the world on purpose. One topology
//! hosts many schedules, so a world and a schedule seed are independent
//! coordinates.
//!
//! This component is a **measurement instrument**, not content. Its job is
//! not to break the network; it is to produce failures whose recovery can
//! be measured without ambiguity. Everything below follows from that:
//!
//! - **Quiet around every event.** Scoring asks "was delivery back above
//!   the bar within the recovery budget, after every failure?" That is only
//!   answerable if each event sits in clean space. So consecutive events are
//!   spaced by at least the budget, with slack.
//! - **Restoration is an event too.** Re-adding a link can build a
//!   transient loop, and the handout asks students to use the link again
//!   when it returns. So the up edge gets its own measurement window.
//! - **Jittered windows.** If every failure held for exactly 2000 ms, a
//!   student could write "after a dip, wait 2000 ms and flip back" and never
//!   implement detection at all. That would transfer to the grading run,
//!   because the *shape* repeats even though the seed does not. Windows are
//!   drawn from a range, floored at the recovery budget.
//! - **Down and up are paired.** An event list would let a link go down and
//!   never return. Pairing makes that unrepresentable rather than checked.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::world::{World, WorldError};
use crate::worldgen::Rng;

/// Bumped whenever the schedule generator's output changes for a fixed seed.
///
/// Numbered from 100 to stay clear of the course generator's own versions,
/// for the reason spelled out in `crate::worldgen::GENERATOR_VERSION`: a
/// seed only identifies a schedule relative to the generator that cut it.
pub const GENERATOR_VERSION: u32 = 100;

/// How long a program gets to restore delivery after a link changes state.
/// Schedules carry their own budget; this is the fallback.
pub const DEFAULT_RECOVERY_BUDGET_MS: u64 = 1_000;


// ---------------------------------------------------------------------------
// The format
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub schedule: ScheduleMeta,
    #[serde(rename = "failure", default)]
    pub failures: Vec<Failure>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleMeta {
    /// Name of the world this schedule was cut against. Checked before a
    /// run, so a schedule cannot be pointed at the wrong topology.
    pub world: String,
    pub seed: u64,
    /// How long a program has to get delivery back up after an event.
    pub recovery_budget_ms: u64,
    /// Run length this schedule needs. The world must be at least this long.
    pub duration_ms: u64,
    #[serde(default)]
    pub generator: u32,
    /// Whether this schedule is allowed to cut a link the world cannot
    /// survive losing — a bridge, whose loss leaves some switches with no
    /// path to the rest.
    ///
    /// Off unless a schedule says otherwise, so every schedule written
    /// before this flag existed keeps its old meaning and its old bytes.
    /// Set from what the generator actually chose rather than from what it
    /// was asked for: a run permitted to partition but which happened to
    /// pick only safe links is a safe schedule, and says so.
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_partition: bool,
}

/// `skip_serializing_if` for a `bool` that defaults to false. Spelled out
/// rather than `std::ops::Not::not`, which resolves but makes the reader
/// prove it to themselves.
fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Failure {
    /// Endpoints, not an index into the link list. This is what a report
    /// card prints — "link 3-7 died at t=2400 ms" reads; "link 11" does not.
    pub link: [u32; 2],
    pub down_ms: u64,
    pub up_ms: u64,
    /// How many app pairs have to change their shortest path because of
    /// this failure. Failures differ enormously here — some force one pair
    /// to reroute, some force half the network — and the number is not
    /// visible from the topology at a glance. The scorer uses it as a
    /// difficulty label; the quiz uses it as a question.
    #[serde(default)]
    pub blast_radius: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Down,
    Up,
}

// ---------------------------------------------------------------------------
// Partition policy
// ---------------------------------------------------------------------------

/// Whether a schedule may cut a link the world cannot survive losing.
///
/// Three states rather than a percentage, because the interesting setting
/// is not "some fraction of events". A `thin_waist` world has one bridge
/// among twenty-five links: a pool that merely permits bridges and picks
/// uniformly would cut the waist in six events about a fifth of the time,
/// so the family built to be partitioned would usually never be. The knob
/// has to be able to say *only* the bridges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Partitions {
    /// Never. Every cut leaves the world in one piece — what every
    /// schedule written before this flag existed does.
    Forbid,
    /// Either kind. On a world whose bridges outnumber its cycles this
    /// gives a mix; on a 2-edge-connected world it is `Forbid`.
    Allow,
    /// Bridges only. The one setting that guarantees a partition.
    Only,
}

impl Partitions {
    pub const ALL: [Partitions; 3] = [Partitions::Forbid, Partitions::Allow, Partitions::Only];

    pub fn as_str(&self) -> &'static str {
        match self {
            Partitions::Forbid => "forbid",
            Partitions::Allow => "allow",
            Partitions::Only => "only",
        }
    }
}

impl std::fmt::Display for Partitions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Partitions {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Partitions::ALL
            .into_iter()
            .find(|p| p.as_str() == s)
            .ok_or_else(|| {
                let names: Vec<&str> = Partitions::ALL.iter().map(|p| p.as_str()).collect();
                format!("unknown partition policy `{s}`; expected one of {}", names.join(", "))
            })
    }
}

// ---------------------------------------------------------------------------
// Request
// ---------------------------------------------------------------------------

/// What to cut, and how tightly.
///
/// Every field here is a difficulty knob. A smaller `recovery_budget_ms`
/// gives a program less time to notice and reroute. A narrower window
/// range leaves less slack around each event. A higher `min_blast_radius`
/// refuses the links whose loss barely matters and keeps only the ones
/// that force a real reconvergence.
#[derive(Debug, Clone)]
pub struct Request {
    pub seed: u64,
    /// How many down/up pairs to cut.
    pub count: u32,
    pub recovery_budget_ms: u64,
    /// When the first link may die. Must clear the world's warmup, or the
    /// first failure lands while the program is still allowed not to know
    /// the topology.
    pub first_event_ms: u64,
    /// How long a link stays down, as a multiple of the budget, scaled by
    /// 100. `150` is 1.5x. Floored at the budget regardless.
    pub window_min_pct: u64,
    pub window_max_pct: u64,
    /// Quiet between one restoration and the next failure, same scaling.
    /// Below 100 the schedule would fail its own validator.
    pub gap_min_pct: u64,
    pub gap_max_pct: u64,
    /// Refuse links that reroute fewer than this many app pairs. Zero
    /// takes any link the policy below admits.
    pub min_blast_radius: u32,
    /// Whether a cut may partition the world. A filter on the candidate
    /// pool, like `min_blast_radius`, and like it deliberately not folded
    /// into the seed: `Forbid` has to keep writing the bytes it always did.
    pub partitions: Partitions,
}

impl Request {
    pub fn new(seed: u64, count: u32) -> Self {
        let budget = DEFAULT_RECOVERY_BUDGET_MS;
        Self {
            seed,
            count,
            recovery_budget_ms: budget,
            first_event_ms: 2 * budget,
            window_min_pct: 150,
            window_max_pct: 300,
            gap_min_pct: 120,
            gap_max_pct: 250,
            min_blast_radius: 0,
            partitions: Partitions::Forbid,
        }
    }

    fn check(&self) -> Result<(), WorldError> {
        if self.count == 0 {
            return Err(bad("a schedule needs at least one failure".into()));
        }
        if self.recovery_budget_ms == 0 {
            return Err(bad("recovery budget must be positive".into()));
        }
        // The validator rejects a gap under the budget, so a request that
        // asks for one is asking for a file that cannot be written.
        if self.gap_min_pct < 100 || self.window_min_pct < 100 {
            return Err(bad(
                "window and gap minimums are percentages of the recovery budget \
                 and cannot go below 100"
                    .into(),
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Generation
// ---------------------------------------------------------------------------

fn bad(m: String) -> WorldError {
    WorldError::Invalid(m)
}

fn norm(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// FNV-1a, hand-rolled for the same reason `crate::rng` is: the hasher in
/// `std` is explicitly not stable across Rust releases, and a published
/// schedule that silently retimes itself when the toolchain moves is worse
/// than no schedule at all.
fn fnv1a(bytes: &[u8]) -> u64 {
    crate::worldgen::fnv1a(bytes)
}

/// What makes this world *this* world.
///
/// Without it the schedule RNG is a function of the seed alone: the only
/// world-derived quantity touching the stream is `order.len()`, so any two
/// worlds with the same link count draw byte-identical timings, across
/// families and across the practice/reserve split.
///
/// Deliberately excludes `params`, so the Part 1 / Part 2 delivery-floor
/// difference does not retime a schedule, and `world.generator`, because a
/// generator change that actually moves a world moves its edge set, which
/// is already here.
fn fingerprint(world: &World) -> u64 {
    let mut key = Vec::new();
    key.extend_from_slice(world.world.name.as_bytes());
    for e in world.links.iter().map(|l| norm(l.a, l.b)).collect::<BTreeSet<_>>() {
        key.extend_from_slice(&e.0.to_le_bytes());
        key.extend_from_slice(&e.1.to_le_bytes());
    }
    for a in &world.apps {
        key.extend_from_slice(&a.id.to_le_bytes());
        key.extend_from_slice(&a.switch.to_le_bytes());
    }
    fnv1a(&key)
}

/// A measurement window: never shorter than the recovery budget, never a
/// constant. The floor keeps the schedule scoreable; the jitter stops a
/// timer tuned to the pattern from working.
fn window(rng: &mut Rng, budget: u64, min_pct: u64, max_pct: u64) -> u64 {
    let lo = budget.saturating_mul(min_pct) / 100;
    let hi = budget.saturating_mul(max_pct) / 100;
    rng.range(lo, hi).max(budget)
}

/// Cut a schedule against a world.
///
/// Produces the file and then runs `validate` on it, rather than trusting
/// the arithmetic above to have satisfied every rule.
pub fn generate(world: &World, req: &Request) -> Result<Schedule, WorldError> {
    req.check()?;

    // A failure inside the warmup window is unmeasurable: packets sent
    // there do not count, so the recovery it forces is invisible to the
    // scorer. Easy to hit by accident, because the default first event is
    // stated in recovery budgets and a tight budget pulls it forward.
    if req.first_event_ms < world.params.warmup_ms {
        return Err(bad(format!(
            "first failure at {} ms lands inside the world's {} ms warmup, \
             where nothing is scored",
            req.first_event_ms, world.params.warmup_ms
        )));
    }

    let budget = req.recovery_budget_ms;
    let mut rng = Rng::new(fnv1a(
        &[
            req.seed.to_le_bytes(),
            fingerprint(world).to_le_bytes(),
            (req.count as u64).to_le_bytes(),
            budget.to_le_bytes(),
        ]
        .concat(),
    ));

    // Which links the policy will even look at, and then the blast floor
    // drops the ones that would not teach the program anything.
    let mut candidates: Vec<((u32, u32), u32)> = Vec::new();
    let mut best = 0;
    let mut admitted = 0;
    for l in &world.links {
        let link = norm(l.a, l.b);
        let mut down = BTreeSet::new();
        down.insert(link);
        let survives = world.connected_without(&down);
        let admit = match req.partitions {
            Partitions::Forbid => survives,
            Partitions::Allow => true,
            Partitions::Only => !survives,
        };
        if !admit {
            continue;
        }
        admitted += 1;
        let blast = blast_radius(world, link);
        best = best.max(blast);
        if blast >= req.min_blast_radius {
            candidates.push((link, blast));
        }
    }
    if candidates.is_empty() {
        if admitted == 0 {
            return match req.partitions {
                // Unchanged wording: this is the error every caller that
                // predates the policy flag already knows.
                Partitions::Forbid => Err(bad(format!(
                    "world '{}' has no link that can fail without partitioning it",
                    world.world.name
                ))),
                // Refused rather than quietly downgraded to an ordinary
                // schedule, which would hide the misconfiguration behind a
                // file that looks fine.
                Partitions::Only => Err(bad(format!(
                    "world '{}' is 2-edge-connected, so no single failure could \
                     partition it; drop --partitions only",
                    world.world.name
                ))),
                Partitions::Allow => Err(bad(format!(
                    "world '{}' has no links to cut",
                    world.world.name
                ))),
            };
        }
        // Naming the ceiling turns a dead end into a usable knob: the
        // caller can see how hard this world can actually be pushed
        // instead of bisecting for it. "Disturbs" rather than "reroutes"
        // because a bridge cut strands pairs instead of moving them.
        return Err(bad(format!(
            "world '{}' has no link that disturbs {} app pairs; its hardest \
             link disturbs {best}",
            world.world.name, req.min_blast_radius
        )));
    }
    candidates.sort();

    let mut failures = Vec::new();
    let mut clock = req.first_event_ms + rng.below(budget.max(1));
    let mut previous: Option<(u32, u32)> = None;

    for _ in 0..req.count {
        // Avoid cutting the same link twice running when there is a
        // choice: back-to-back repeats let a program cache one answer.
        let choices: Vec<&((u32, u32), u32)> = candidates
            .iter()
            .filter(|(l, _)| Some(*l) != previous)
            .collect();
        let pool = if choices.is_empty() {
            candidates.iter().collect()
        } else {
            choices
        };
        let (link, blast) = **rng.pick(&pool).expect("pool is non-empty");

        let down_ms = clock;
        let up_ms = down_ms + window(&mut rng, budget, req.window_min_pct, req.window_max_pct);
        failures.push(Failure {
            link: [link.0, link.1],
            down_ms,
            up_ms,
            blast_radius: blast,
        });

        clock = up_ms + window(&mut rng, budget, req.gap_min_pct, req.gap_max_pct);
        previous = Some(link);
    }

    // Whether anything chosen actually partitions the world. Derived from
    // what came out rather than from what was asked for, so a run permitted
    // to partition but which happened to pick only safe links produces the
    // same file `Forbid` would have.
    let allow_partition = failures.iter().any(|f| {
        let mut down = BTreeSet::new();
        down.insert(norm(f.link[0], f.link[1]));
        !world.connected_without(&down)
    });

    // The run has to outlast the final restoration by a full budget, or
    // the last recovery is measured against a window that never closes.
    let last_up = failures.last().map(|f| f.up_ms).unwrap_or(0);
    let mut duration_ms = last_up + budget + window(&mut rng, budget, 100, 200);

    // A restored pair needs a chance to *send* before the window shuts, and
    // one budget of wall clock is not that: the workload is round-robin, so
    // an ordered pair only gets a packet every `(apps - 1) * interval_ms`,
    // which at 24 apps is 230 ms. Add a full round plus the scorer's tail
    // guard, or a pair that came back near the end lands one send the
    // program cannot have converged for yet and is scored as a black hole.
    //
    // Only when the schedule partitions, so every other schedule keeps the
    // duration — and the bytes — it had before.
    if allow_partition {
        let crate::world::Workload::AllPairsCbr { interval_ms, .. } = world.workload;
        let round_trip = world.apps.len().saturating_sub(1) as u64 * interval_ms;
        duration_ms += round_trip + crate::score::DEFAULT_TAIL_GUARD_MS;
    }

    let schedule = Schedule {
        schedule: ScheduleMeta {
            world: world.world.name.clone(),
            seed: req.seed,
            recovery_budget_ms: budget,
            duration_ms,
            generator: GENERATOR_VERSION,
            allow_partition,
        },
        failures,
    };
    schedule.validate(world)?;
    Ok(schedule)
}

// ---------------------------------------------------------------------------
// Distances and blast radius
// ---------------------------------------------------------------------------

/// Shortest-path hop counts between every pair of switches that hosts an
/// app, optionally with one link removed.
fn hop_distances(world: &World, without: Option<(u32, u32)>) -> BTreeMap<(u32, u32), Option<u32>> {
    let mut adj: BTreeMap<u32, Vec<u32>> = world.switches.iter().map(|s| (s.id, Vec::new())).collect();
    for l in &world.links {
        if without == Some(norm(l.a, l.b)) {
            continue;
        }
        adj.entry(l.a).or_default().push(l.b);
        adj.entry(l.b).or_default().push(l.a);
    }

    let hosts: BTreeSet<u32> = world.apps.iter().map(|a| a.switch).collect();
    let mut out = BTreeMap::new();
    for &start in &hosts {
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
        for &end in &hosts {
            out.insert((start, end), dist.get(&end).copied());
        }
    }
    out
}

/// App pairs whose shortest-path length changes when this link dies.
pub fn blast_radius(world: &World, link: (u32, u32)) -> u32 {
    let before = hop_distances(world, None);
    let after = hop_distances(world, Some(norm(link.0, link.1)));

    let mut changed = 0;
    for (i, a) in world.apps.iter().enumerate() {
        for b in world.apps.iter().skip(i + 1) {
            let key = (a.switch, b.switch);
            if before.get(&key) != after.get(&key) {
                changed += 1;
            }
        }
    }
    changed
}


// ---------------------------------------------------------------------------
// Load, validate, drive
// ---------------------------------------------------------------------------

impl Schedule {
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, WorldError> {
        let text = std::fs::read_to_string(path)?;
        let s: Schedule = toml::from_str(&text).map_err(WorldError::Parse)?;
        Ok(s)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("schedule serializes")
    }

    pub fn save(&self, path: impl AsRef<std::path::Path>) -> Result<(), WorldError> {
        std::fs::write(path, self.to_toml())?;
        Ok(())
    }

    /// Every event, in time order.
    pub fn events(&self) -> Vec<(u64, (u32, u32), Action)> {
        let mut v: Vec<(u64, (u32, u32), Action)> = Vec::new();
        for f in &self.failures {
            let link = norm(f.link[0], f.link[1]);
            v.push((f.down_ms, link, Action::Down));
            v.push((f.up_ms, link, Action::Up));
        }
        v.sort_by_key(|(t, _, _)| *t);
        v
    }

    /// Everything that must hold before a schedule is worth running. The
    /// generator runs this on its own output rather than trusting itself.
    pub fn validate(&self, world: &World) -> Result<(), WorldError> {
        if self.schedule.world != world.world.name {
            return Err(bad(format!(
                "schedule was cut against world '{}', not '{}'",
                self.schedule.world, world.world.name
            )));
        }
        if self.failures.is_empty() {
            return Err(bad("schedule has no failures".into()));
        }

        let known: BTreeSet<(u32, u32)> =
            world.links.iter().map(|l| norm(l.a, l.b)).collect();
        let budget = self.schedule.recovery_budget_ms;

        let mut prev_end = 0u64;
        for f in &self.failures {
            let link = norm(f.link[0], f.link[1]);
            if !known.contains(&link) {
                return Err(bad(format!(
                    "schedule fails link {}-{}, which the world does not have",
                    f.link[0], f.link[1]
                )));
            }
            if f.up_ms <= f.down_ms {
                return Err(bad(format!(
                    "link {}-{} comes back at {} ms, before it died at {} ms",
                    f.link[0], f.link[1], f.up_ms, f.down_ms
                )));
            }
            // One at a time. Two open failures would make "which event is
            // this loss attributable to" unanswerable, and the report card
            // is built entirely out of per-event recovery times. It also
            // keeps the set of links down at any instant to at most one,
            // which is the shape the scorer's reachability model assumes.
            if f.down_ms < prev_end {
                return Err(bad(format!(
                    "link {}-{} dies at {} ms, while another failure is still open",
                    f.link[0], f.link[1], f.down_ms
                )));
            }
            // Every window must be wide enough to recover in, or the
            // schedule is asking a question it does not leave room to answer.
            if f.up_ms - f.down_ms < budget {
                return Err(bad(format!(
                    "link {}-{} is down for {} ms, under the {} ms recovery budget",
                    f.link[0],
                    f.link[1],
                    f.up_ms - f.down_ms,
                    budget
                )));
            }
            if prev_end > 0 && f.down_ms - prev_end < budget {
                return Err(bad(format!(
                    "only {} ms between events, under the {} ms recovery budget",
                    f.down_ms - prev_end,
                    budget
                )));
            }
            // Never partition the world unless the schedule says it may.
            // This check is the whole gate: the families with bridges in
            // them are generated on purpose, so nothing upstream makes a
            // partitioning cut impossible any more.
            let mut down = BTreeSet::new();
            down.insert(link);
            if !world.connected_without(&down) && !self.schedule.allow_partition {
                return Err(bad(format!(
                    "failing link {}-{} would partition the world, and this \
                     schedule does not set allow_partition",
                    f.link[0], f.link[1]
                )));
            }
            prev_end = f.up_ms;
        }

        if self.schedule.duration_ms < prev_end + budget {
            return Err(bad(format!(
                "run ends at {} ms, leaving under {} ms to measure the last restoration",
                self.schedule.duration_ms, budget
            )));
        }
        Ok(())
    }
}

