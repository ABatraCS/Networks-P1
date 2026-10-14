//! Traffic engineering: the grader's path placement, run by every switch
//! (PLAN_TE.md T1, T2).
//!
//! The grader judges each customer's share against a placement in which
//! every customer may take any simple path at most [`DETOUR_HOPS`] longer
//! than its shortest, handed out by a fixed greedy. A switch that runs the
//! same greedy on the same inputs forwards the way the grader assumes.
//!
//! [`path_menu`] and [`assign_paths`] mirror `path_menu` and `assign_paths`
//! in the simulator's `src/floors.rs`, line for line: same enumeration
//! order, same sort, same tie rule. They are copied rather than shared
//! because this crate is a cdylib that may depend on the SDK only. Any
//! change there must be made here too; `tests/te.rs` pins this copy
//! against the simulator's own output (`te_oracle --min-ask-mbps 1`).

use std::collections::{BTreeMap, BTreeSet};

/// How many hops longer than its shortest path a customer's path may be.
/// The grader reads `detour_hops` from the world; it is 2 in every
/// practice world, and a switch cannot see the world file.
pub(crate) const DETOUR_HOPS: usize = 2;

/// Customers asking less than this stay on their shortest path and are
/// left out of the greedy (PLAN_TE.md T11): the greedy counts flows per
/// link, not bytes, so it would move a tiny customer for no gain.
pub(crate) const MIN_ASK_BPS: u64 = 1_000_000;

/// Inputs the greedy needs, all derivable from the LSDB + contract.
pub(crate) struct TeInput<'a> {
    /// Undirected adjacency: switch id -> neighbour ids (any order; sorted inside).
    pub adj: &'a BTreeMap<u32, Vec<u32>>,
    /// Capacity of each directed link (a, b) in bits per second. Both directions present.
    pub cap_bps: &'a BTreeMap<(u32, u32), u64>,
    /// Per customer (index = contract order = slot - 1): (owning switch,
    /// destination switch, ask_bps or None = unlimited). None for a whole
    /// entry = destination unknown yet: excluded (PLAN_TE.md T8).
    pub customers: &'a [Option<(u32, u32, Option<u64>)>],
}

/// One path per placed customer, keyed by its index in
/// [`TeInput::customers`], as the switch ids from owner to destination
/// inclusive. Customers that are unknown, tiny (ask < [`MIN_ASK_BPS`]), or
/// whose menu is empty (destination unreachable) are absent. Every placed
/// customer is returned, including those whose path is the plain shortest
/// one; the caller filters.
pub(crate) fn placement(input: &TeInput) -> BTreeMap<usize, Vec<u32>> {
    // The greedy sees only the customers it places, in contract order:
    // its index tie-break is then the same as the grader's with tiny and
    // unknown customers left out.
    let kept: Vec<(usize, u32, u32, Option<u64>)> = input
        .customers
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let (from, to, ask) = (*c)?;
            if ask.is_some_and(|a| a < MIN_ASK_BPS) {
                return None;
            }
            Some((i, from, to, ask))
        })
        .collect();

    let mut dirs: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    let mut menus: Vec<Vec<Vec<usize>>> = Vec::new();
    let mut demands: Vec<Option<f64>> = Vec::new();
    for &(_, from, to, ask) in &kept {
        let menu = path_menu(input.adj, from, to, DETOUR_HOPS);
        menus.push(
            menu.iter()
                .map(|p| {
                    p.iter()
                        .map(|d| {
                            let n = dirs.len();
                            *dirs.entry(*d).or_insert(n)
                        })
                        .collect()
                })
                .collect(),
        );
        demands.push(ask.map(|a| a as f64));
    }
    let mut cap = vec![0.0; dirs.len()];
    let mut link_of = vec![(0, 0); dirs.len()];
    for (&d, &i) in &dirs {
        // A link missing from the capacity map is treated as unusable
        // rather than guessed at.
        cap[i] = input.cap_bps.get(&d).copied().unwrap_or(0) as f64;
        link_of[i] = d;
    }

    let chosen = assign_paths(&demands, &menus, &cap);
    let mut out = BTreeMap::new();
    for (k, &(i, from, to, _)) in kept.iter().enumerate() {
        if menus[k].is_empty() {
            continue;
        }
        let mut nodes = vec![from];
        nodes.extend(chosen[k].iter().map(|&l| link_of[l].1));
        // from == to has a single empty path; the node list is just [from].
        debug_assert_eq!(*nodes.last().unwrap(), to);
        out.insert(i, nodes);
    }
    out
}

/// Mirrors `assign_paths` in `src/floors.rs`: one path per flow (empty
/// when the flow has no menu), as directed link indices into `cap`.
///
/// Flows are placed in a fixed order: fewest choices first, then the
/// unlimited (`None`), then the biggest demands, then by index. Each takes
/// the path whose thinnest link, shared with everyone already placed on
/// it (`cap / (on_link + 1)`), leaves it the most; the earlier path in the
/// menu wins ties within 1e-9.
pub(crate) fn assign_paths(demands: &[Option<f64>], menus: &[Vec<Vec<usize>>], cap: &[f64]) -> Vec<Vec<usize>> {
    let n = demands.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        let choices = |i: usize| menus[i].len().max(1);
        let size = |i: usize| demands[i].unwrap_or(f64::INFINITY);
        choices(a)
            .cmp(&choices(b))
            .then_with(|| size(b).partial_cmp(&size(a)).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.cmp(&b))
    });
    let mut on_link = vec![0usize; cap.len()];
    let mut chosen: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in order {
        if menus[i].is_empty() {
            continue;
        }
        let mut best: Option<(f64, usize)> = None;
        for (pi, p) in menus[i].iter().enumerate() {
            let room = p
                .iter()
                .map(|&l| cap[l] / (on_link[l] + 1) as f64)
                .fold(f64::INFINITY, f64::min);
            if best.is_none_or(|(br, _)| room > br + 1e-9) {
                best = Some((room, pi));
            }
        }
        let pi = best.map(|b| b.1).unwrap_or(0);
        for &l in &menus[i][pi] {
            on_link[l] += 1;
        }
        chosen[i] = menus[i][pi].clone();
    }
    chosen
}

/// Mirrors `path_menu` in `src/floors.rs`: every simple path from `from`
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
