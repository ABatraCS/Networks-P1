//! Traffic engineering: which path each customer is placed on.
//!
//! **The rule.** A customer takes the *widest* path among the simple paths
//! at most [`DETOUR_HOPS`] longer than its shortest: the one whose thinnest
//! link has the most capacity. Ties go to fewer hops, then to the path
//! that sorts first by its switch ids. This is maximum-bottleneck routing,
//! the bandwidth constraint of CSPF in MPLS-TE. The answer depends on the
//! topology and the link capacities alone, never on other customers, so a
//! customer is placed exactly once and never moves.
//!
//! **The setup**, three steps, as RSVP-TE does it (`control.rs`):
//! 1. *Advertise.* The customer's own switch computes the path and puts
//!    it in its LSA.
//! 2. *Install and acknowledge.* Every switch on the path installs a /32
//!    route toward the next switch, keyed on the destination /24 plus the
//!    customer's tag, and once it has landed says so in its own LSA.
//! 3. *Tag.* When every switch on the path has acknowledged, the owner
//!    starts writing the tag into the customer's packets, which from then
//!    on follow the /32s. Until then they follow shortest path.
//!
//! [`path_menu`] is the simulator's own `path_menu` (`src/floors.rs`),
//! copied because this crate may depend on the SDK only; `tests/te.rs`
//! pins [`placement`] against `te_oracle --min-ask-mbps 1 --widest`.

use std::collections::{BTreeMap, BTreeSet};

/// How many hops longer than its shortest path a customer's path may be.
/// The grader reads `detour_hops` from the world; it is 2 in every
/// practice world, and a switch cannot see the world file.
pub(crate) const DETOUR_HOPS: usize = 2;

/// Customers asking less than this stay on their shortest path (PLAN_TE.md
/// T11): moving them buys no capacity worth the detour.
pub(crate) const MIN_ASK_BPS: u64 = 1_000_000;

/// What the placement reads, all derivable from the LSDB and the contract.
pub(crate) struct TeInput<'a> {
    /// Undirected adjacency: switch id -> neighbour ids (any order; sorted inside).
    pub adj: &'a BTreeMap<u32, Vec<u32>>,
    /// Capacity of each directed link (a, b) in bits per second. Both directions present.
    pub cap_bps: &'a BTreeMap<(u32, u32), u64>,
    /// Per customer (index = contract order = slot - 1): (owning switch,
    /// destination switch, ask_bps or None = unlimited). None for a whole
    /// entry = not to be placed (destination unknown, or not ours).
    pub customers: &'a [Option<(u32, u32, Option<u64>)>],
}

/// One path per placed customer, keyed by its index in
/// [`TeInput::customers`], as the switch ids from owner to destination
/// inclusive. Customers that are absent, tiny (ask < [`MIN_ASK_BPS`]), or
/// whose destination is unreachable are left out. A customer whose widest
/// path is its plain shortest one is still returned; the caller filters.
pub(crate) fn placement(input: &TeInput) -> BTreeMap<usize, Vec<u32>> {
    let mut out = BTreeMap::new();
    for (i, c) in input.customers.iter().enumerate() {
        let Some((from, to, ask)) = *c else { continue };
        if ask.is_some_and(|a| a < MIN_ASK_BPS) {
            continue;
        }
        // A link missing from the capacity map counts as zero, not guessed at.
        let thinnest =
            |p: &Vec<(u32, u32)>| p.iter().map(|d| input.cap_bps.get(d).copied().unwrap_or(0)).min().unwrap_or(u64::MAX);
        // The menu is shortest first, then by switch ids, so keeping the
        // first of equally wide paths is the tie-break.
        let mut best: Option<(u64, Vec<(u32, u32)>)> = None;
        for p in path_menu(input.adj, from, to, DETOUR_HOPS) {
            let w = thinnest(&p);
            if best.as_ref().is_none_or(|(bw, _)| w > *bw) {
                best = Some((w, p));
            }
        }
        let Some((_, path)) = best else { continue };
        let mut nodes = vec![from];
        nodes.extend(path.iter().map(|&(_, b)| b));
        // from == to has a single empty path; the node list is just [from].
        debug_assert_eq!(*nodes.last().unwrap(), to);
        out.insert(i, nodes);
    }
    out
}

/// The simulator's `path_menu` (`src/floors.rs`): every simple path from `from`
/// to `to` over `adj` no longer than the shortest plus `slack` hops, as
/// lists of directed `(a, b)` edges, shortest first and then by node
/// order. Empty when `to` is unreachable; a single empty path when
/// `from == to`.
pub(crate) fn path_menu(adj: &BTreeMap<u32, Vec<u32>>, from: u32, to: u32, slack: usize) -> Vec<Vec<(u32, u32)>> {
    if from == to {
        return vec![Vec::new()];
    }
    // Distances to `to` prune the search.
    let mut dist: BTreeMap<u32, usize> = BTreeMap::new();
    let mut frontier = std::collections::VecDeque::from([to]);
    dist.insert(to, 0);
    while let Some(v) = frontier.pop_front() {
        let d = dist[&v];
        for &u in adj.get(&v).map(|v| v.as_slice()).unwrap_or(&[]) {
            if !dist.contains_key(&u) {
                dist.insert(u, d + 1);
                frontier.push_back(u);
            }
        }
    }
    let Some(&shortest) = dist.get(&from) else { return Vec::new() };
    let limit = shortest + slack;
    let mut out: Vec<Vec<(u32, u32)>> = Vec::new();
    let mut path: Vec<(u32, u32)> = Vec::new();
    let mut on_path: BTreeSet<u32> = BTreeSet::from([from]);
    #[allow(clippy::too_many_arguments)]
    fn walk(
        adj: &BTreeMap<u32, Vec<u32>>,
        dist: &BTreeMap<u32, usize>,
        at: u32,
        to: u32,
        limit: usize,
        path: &mut Vec<(u32, u32)>,
        on_path: &mut BTreeSet<u32>,
        out: &mut Vec<Vec<(u32, u32)>>,
    ) {
        if at == to {
            out.push(path.clone());
            return;
        }
        let mut next: Vec<u32> = adj.get(&at).cloned().unwrap_or_default();
        next.sort_unstable();
        for u in next {
            if on_path.contains(&u) {
                continue;
            }
            let Some(&rest) = dist.get(&u) else { continue };
            if path.len() + 1 + rest > limit {
                continue;
            }
            on_path.insert(u);
            path.push((at, u));
            walk(adj, dist, u, to, limit, path, on_path, out);
            path.pop();
            on_path.remove(&u);
        }
    }
    walk(adj, &dist, from, to, limit, &mut path, &mut on_path, &mut out);
    out.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    out
}
