//! From the link-state database to the route table: a shortest-path search
//! rooted at this switch, the prefix table that follows from it, and the
//! diff that makes the data plane agree.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use crate::OurSwitch;
use crate::dataplane::{ROUTE_TABLE_MAX, T_ROUTE, route_entry_id};

/// The per-call ceiling on returned actions, and what we hold back from it.
/// Overrunning it is not retried: the call is rejected and the program is
/// dead for the rest of the run, so the diff is sized against the real
/// encoder before it is emitted.
const OUT_BUDGET: usize = 4096;
const OUT_RESERVE: usize = 64;

/// prefix address -> (prefix length, egress port).
pub(crate) type RouteTable = BTreeMap<u32, (u8, u16)>;

/// The encoded size of one action, from the encoder the host reads with.
fn action_len(a: &Action) -> usize {
    __export::postcard::to_allocvec(a).map(|v| v.len()).unwrap_or(64)
}

impl OurSwitch {
    /// Who each switch is a neighbour of, by its own account. Ours is derived
    /// live; everyone else's comes from their last advertisement.
    fn adjacency<'a>(&'a self, id: u32, mine: &'a [u32]) -> &'a [u32] {
        if id == self.switch_id {
            mine
        } else {
            self.lsdb.get(&id).map_or(&[], |l| l.neighbours.as_slice())
        }
    }

    /// Hop-count shortest paths from here: every reachable switch, with its
    /// distance and the port of the first cable on the way. A breadth-first
    /// search, because every hop costs the same.
    ///
    /// Two rules make it safe and deterministic:
    /// - **The bidirectional check.** An edge is crossed only if both ends
    ///   name each other, so a half-edge -- one side has noticed a failure,
    ///   or a stale advertisement survives a partition -- is inert.
    /// - **Ties break on the lowest (neighbour id, port).** Candidates for a
    ///   level are reduced to that minimum before the level is committed, so
    ///   arrival order and timer phase never reach the answer.
    fn shortest_paths(&self) -> BTreeMap<u32, (u32, u16)> {
        let mine = self.live_neighbours();
        // node -> (hops, first hop as (neighbour id, port))
        let mut reached: BTreeMap<u32, (u32, (u32, u16))> = BTreeMap::new();
        let mut frontier = vec![self.switch_id];
        let mut level = 0;

        while !frontier.is_empty() {
            level += 1;
            let mut next: BTreeMap<u32, (u32, u16)> = BTreeMap::new();
            for &u in &frontier {
                for &v in self.adjacency(u, &mine) {
                    if v == self.switch_id || reached.contains_key(&v) {
                        continue;
                    }
                    if !self.adjacency(v, &mine).contains(&u) {
                        continue;
                    }
                    let hop = if u == self.switch_id {
                        match self.neighbour_port(v) {
                            Some(p) => (v, p),
                            None => continue,
                        }
                    } else {
                        reached[&u].1
                    };
                    next.entry(v).and_modify(|best| *best = (*best).min(hop)).or_insert(hop);
                }
            }
            for (&v, &hop) in &next {
                reached.insert(v, (level, hop));
            }
            frontier = next.into_keys().collect();
        }
        reached.into_iter().map(|(v, (hops, (_, port)))| (v, (hops, port))).collect()
    }

    /// The route table that follows from the database.
    pub(crate) fn compute_desired(&self) -> RouteTable {
        let paths = self.shortest_paths();

        // Ours first, and they always win: a customer on our own cable can
        // never be taken by somebody else's advertisement.
        let mut desired: RouteTable = self.my_prefixes.iter().map(|p| (p.addr, (p.len, p.port))).collect();

        // Then everyone else's, closest origin first, lowest id on a tie.
        // Both claimants of a duplicated prefix apply the same rule, so
        // nothing oscillates. An unreachable origin's prefixes are absent,
        // which is what withdraws them.
        let mut claim: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        for (&origin, lsa) in &self.lsdb {
            let Some(&(hops, port)) = paths.get(&origin) else { continue };
            for &(addr, len) in &lsa.prefixes {
                if self.my_prefixes.iter().any(|p| p.addr == addr) {
                    continue;
                }
                if claim.get(&addr).is_some_and(|&best| best <= (hops, origin)) {
                    continue;
                }
                claim.insert(addr, (hops, origin));
                desired.insert(addr, (len, port));
            }
        }

        // A full table refuses installs silently; trim rather than black-hole.
        while desired.len() > ROUTE_TABLE_MAX {
            desired.pop_last();
        }
        desired
    }

    /// Make the data plane agree with the database in as few actions as it
    /// takes, within what is left of this call's output budget. The only
    /// writer of `installed`. Anything that does not fit stays dirty and goes
    /// out on the next call.
    pub(crate) fn reconcile(&mut self, out: &mut Vec<Action>) {
        if !self.spf_dirty {
            return;
        }
        let desired = self.compute_desired();
        let mut used: usize = out.iter().map(action_len).sum::<usize>() + OUT_RESERVE;
        let mut fits = |acts: &[Action]| {
            let n: usize = acts.iter().map(action_len).sum();
            let ok = used + n <= OUT_BUDGET;
            if ok {
                used += n;
            }
            ok
        };

        // Withdrawals first: each turns a route into a dead cable into an
        // honest `NoRoute` punt.
        let gone: Vec<(u32, u16)> =
            self.installed.iter().filter(|(a, _)| !desired.contains_key(a)).map(|(&a, &(_, port))| (a, port)).collect();
        for (addr, port) in gone {
            let del = [actions::delete_entry(T_ROUTE, route_entry_id(addr, port))];
            if !fits(&del) {
                return; // still dirty
            }
            out.extend(del);
            self.installed.remove(&addr);
        }

        for (&addr, &(len, port)) in &desired {
            if self.installed.get(&addr) == Some(&(len, port)) {
                continue;
            }
            // The table does not check entry ids on install, so a re-install
            // would duplicate. Delete first, under the id the old route was
            // installed with, in the same call, and never split the pair:
            // half of it is a black hole until the next reconcile.
            let mut pair = Vec::new();
            if let Some(&(_, old_port)) = self.installed.get(&addr) {
                pair.push(actions::delete_entry(T_ROUTE, route_entry_id(addr, old_port)));
            }
            pair.push(actions::install_route(T_ROUTE, route_entry_id(addr, port), addr as u64, len, port));
            if !fits(&pair) {
                return; // still dirty
            }
            out.extend(pair);
            self.installed.insert(addr, (len, port));
        }
        self.spf_dirty = false;
    }
}
