//! A2's five DRR classes, adapted to A4's DSCP and byte budgets, with each
//! port's buffer moved between them at runtime.
//!
//! Control, Trading and Calls drain each visit; Web and Video share the
//! remaining service equally. No A2 rate-contract policer: A4 has no asks.
//!
//! Every port starts on the static split `specs` has always returned. A
//! `QueueSizer` per port then reads the per-queue drop counts each timer
//! brings and moves packet slots from queues that are not dropping to the
//! one whose drops cost the most (a Calls drop weighs far more than a Web
//! or Video drop). The port never asks for more than its own budget,
//! `queue_bytes` (12,500 B, or more with the buffer upgrade): the caps
//! always sum to at most `queue_bytes / 1000` packets, and a slot taken
//! from one queue is handed to another only on the next timer, after the
//! shrunk queue has had a whole tick to drain. When a port has been quiet
//! for a while, its caps walk back to the static split.
use switch_program_sdk::*;

pub const Q_CONTROL: usize = 0;
pub const Q_TRADING: usize = 1;
pub const Q_CALLS: usize = 2;
pub const Q_WEB: usize = 3;
pub const Q_VIDEO: usize = 4;
pub const QUEUES: usize = 5;

/// What one dropped packet in each queue costs, roughly: Calls homes pay
/// $35 per Mb against $1 for Web and Video; Trading pays through the Jane
/// Street contract. Control keeps its one slot and never trades it.
pub const WEIGHT: [u64; QUEUES] = [0, 20, 35, 1, 1];
/// Fewest packets a queue keeps.
pub const FLOOR: u32 = 1;
/// Most packets one reallocation moves.
pub const MAX_STEP: u32 = 4;
/// Timers in a row with drops before a queue may take slots.
pub const PERSIST: u32 = 1;
/// Quiet timers before a port walks back toward the static split.
pub const QUIET: u32 = 10;
/// Grows in a row that did not lower a queue's drops before it stops
/// asking: past that point the queue is overloaded, not bursty, and more
/// buffer only adds delay.
pub const FUTILE: u32 = 2;
/// Fixed-point scale of the drop average.
const SCALE: u64 = 1024;

pub fn class_queue(class: u8) -> u16 {
    match class {
        wire::A4_TRADING => Q_TRADING as u16,
        wire::A4_CALLS => Q_CALLS as u16,
        wire::A4_VIDEO => Q_VIDEO as u16,
        _ => Q_WEB as u16,
    }
}

/// A port's budget in packets of 1000 bytes.
pub fn budget(queue_bytes: u64) -> u32 {
    (queue_bytes / 1000).min(u32::MAX as u64) as u32
}

/// The static split: at least one packet for each priority queue and the
/// rest divided between the bulk queues. Unchanged from before the sizer.
pub fn prior(queue_bytes: u64) -> [u32; QUEUES] {
    let packets = budget(queue_bytes);
    let urgent = (packets / 6).clamp(1, 4);
    let bulk = packets.saturating_sub(1 + 2 * urgent) / 2;
    [1, urgent, urgent, bulk.max(1), bulk.max(1)]
}

/// The DRR queue list for a set of caps.
pub fn specs_for(caps: &[u32; QUEUES]) -> Vec<QueueSpec> {
    caps.iter()
        .enumerate()
        .map(|(q, &cap)| {
            let weight = if q <= Q_CALLS { u32::MAX } else { 1 };
            QueueSpec::new(cap.max(1)).weight(weight)
        })
        .collect()
}

pub fn specs(queue_bytes: u64) -> Vec<QueueSpec> {
    specs_for(&prior(queue_bytes))
}

/// One port's runtime queue sizing.
#[derive(Debug, Clone)]
pub struct QueueSizer {
    budget: u32,
    prior: [u32; QUEUES],
    caps: [u32; QUEUES],
    /// Drops since the last tick, per queue.
    fresh: [u32; QUEUES],
    /// Decaying average of drops per tick, times `SCALE`.
    avg: [u64; QUEUES],
    /// Timers in a row with drops.
    streak: [u32; QUEUES],
    /// Grows in a row that did not lower the average, and the average at
    /// the last grow.
    futile: [u32; QUEUES],
    avg_at_grow: [u64; QUEUES],
    /// Timers in a row with no drops on the port.
    quiet: u32,
    /// Slots freed last tick, to be handed to a queue on this one.
    pending: Option<(usize, u32)>,
    /// False when the budget is too small to share; the sizer then never
    /// changes anything.
    active: bool,
}

impl QueueSizer {
    pub fn new(queue_bytes: u64) -> Self {
        let budget = budget(queue_bytes);
        let prior = prior(queue_bytes);
        let active = budget > QUEUES as u32 * FLOOR && prior.iter().sum::<u32>() <= budget;
        Self {
            budget,
            prior,
            caps: prior,
            fresh: [0; QUEUES],
            avg: [0; QUEUES],
            streak: [0; QUEUES],
            futile: [0; QUEUES],
            avg_at_grow: [0; QUEUES],
            quiet: 0,
            pending: None,
            active,
        }
    }

    #[cfg(test)]
    pub fn caps(&self) -> [u32; QUEUES] {
        self.caps
    }

    #[cfg(test)]
    pub fn budget(&self) -> u32 {
        self.budget
    }

    /// Add one timer's drop report for this port.
    pub fn observe(&mut self, drops: &PortDrops) {
        for (q, &n) in drops.queues.iter().take(QUEUES).enumerate() {
            self.fresh[q] = self.fresh[q].saturating_add(n);
        }
    }

    fn free(&self) -> u32 {
        self.budget.saturating_sub(self.caps.iter().sum())
    }

    fn pressure(&self, q: usize) -> u64 {
        self.avg[q].saturating_mul(WEIGHT[q])
    }

    /// Advance one timer. Returns the new caps when they changed.
    pub fn tick(&mut self) -> Option<[u32; QUEUES]> {
        let fresh = std::mem::take(&mut self.fresh);
        if !self.active {
            return None;
        }
        let mut any = false;
        for (q, &n) in fresh.iter().enumerate() {
            self.avg[q] = self.avg[q] / 2 + n as u64 * SCALE / 2;
            if n > 0 {
                self.streak[q] += 1;
                any = true;
            } else {
                self.streak[q] = 0;
            }
        }
        self.quiet = if any { 0 } else { self.quiet.saturating_add(1) };
        let before = self.caps;

        // Hand out what last tick freed: the donors have had a whole timer
        // to drain below their new caps.
        if let Some((to, n)) = self.pending.take() {
            let n = n.min(self.free());
            self.grow(to, n);
        }

        if self.quiet >= QUIET {
            self.futile = [0; QUEUES];
            self.relax();
        } else if let Some(to) = self.neediest() {
            self.take_for(to);
        }

        (self.caps != before).then_some(self.caps)
    }

    fn grow(&mut self, q: usize, n: u32) {
        if n == 0 {
            return;
        }
        if self.avg_at_grow[q] > 0 && self.avg[q] >= self.avg_at_grow[q] {
            self.futile[q] += 1;
        } else {
            self.futile[q] = 0;
        }
        self.avg_at_grow[q] = self.avg[q];
        self.caps[q] += n;
    }

    /// The queue whose persistent drops cost the most, if any may grow.
    fn neediest(&self) -> Option<usize> {
        (0..QUEUES)
            .filter(|&q| WEIGHT[q] > 0 && self.streak[q] >= PERSIST && self.futile[q] < FUTILE)
            .max_by_key(|&q| (self.pressure(q), q))
    }

    /// The lowest a donor may go when feeding `to`: its floor for a queue
    /// worth at least as much per drop, its static share otherwise, so Web
    /// and Video never eat into the Calls and Trading reserve.
    fn lowest(&self, donor: usize, to: usize) -> u32 {
        if WEIGHT[to] >= WEIGHT[donor] {
            FLOOR
        } else {
            self.prior[donor].max(FLOOR)
        }
    }

    /// Give `to` up to `MAX_STEP` slots: free ones at once, others taken
    /// from cheaper queues now and handed over next tick.
    fn take_for(&mut self, to: usize) {
        let mut want = MAX_STEP;
        let now = self.free().min(want);
        self.grow(to, now);
        want -= now;
        let mut freed = 0;
        while want > 0 {
            let donor = (0..QUEUES)
                .filter(|&q| q != to && q != Q_CONTROL && self.caps[q] > self.lowest(q, to))
                .filter(|&q| self.pressure(q) < self.pressure(to))
                .min_by_key(|&q| {
                    let spare = (self.caps[q] - FLOOR) as u64;
                    (self.pressure(q) / spare, WEIGHT[q], std::cmp::Reverse(self.caps[q]))
                });
            match donor {
                Some(d) => {
                    self.caps[d] -= 1;
                    freed += 1;
                    want -= 1;
                }
                None => break,
            }
        }
        if freed > 0 {
            self.pending = Some((to, freed));
        }
    }

    /// Walk one slot back toward the static split: grow a queue below it
    /// from free space, or else shrink the queue furthest above it.
    fn relax(&mut self) {
        if let Some(q) = (0..QUEUES).find(|&q| self.caps[q] < self.prior[q])
            && self.free() > 0
        {
            self.caps[q] += 1;
            return;
        }
        if let Some(q) = (0..QUEUES)
            .filter(|&q| self.caps[q] > self.prior[q])
            .max_by_key(|&q| self.caps[q] - self.prior[q])
        {
            self.caps[q] -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drops(queues: [u32; QUEUES]) -> PortDrops {
        PortDrops { port: 1, dropped: queues.iter().sum(), policy: 0, queues: queues.to_vec() }
    }

    /// Feed `ticks` timers of the same drops, checking the invariants.
    fn run(s: &mut QueueSizer, queues: [u32; QUEUES], ticks: usize) {
        for _ in 0..ticks {
            let before = s.caps();
            s.observe(&drops(queues));
            s.tick();
            let caps = s.caps();
            assert!(caps.iter().sum::<u32>() <= s.budget(), "over budget: {caps:?}");
            assert!(caps.iter().all(|&c| c >= FLOOR), "under floor: {caps:?}");
            assert_eq!(caps[Q_CONTROL], 1, "control moved: {caps:?}");
            for q in 0..QUEUES {
                assert!(caps[q].abs_diff(before[q]) <= MAX_STEP, "{before:?} -> {caps:?}");
            }
        }
    }

    #[test]
    fn prior_is_the_old_static_split() {
        assert_eq!(prior(12_500), [1, 2, 2, 3, 3]);
        assert_eq!(prior(25_000), [1, 4, 4, 8, 8]);
        let s = QueueSizer::new(12_500);
        assert_eq!(s.caps(), [1, 2, 2, 3, 3]);
        assert_eq!(s.budget(), 12);
    }

    #[test]
    fn quiet_port_never_changes() {
        let mut s = QueueSizer::new(12_500);
        for _ in 0..100 {
            assert_eq!(s.tick(), None);
        }
        assert_eq!(s.caps(), prior(12_500));
    }

    #[test]
    fn first_tick_of_drops_uses_the_spare_slot_at_once() {
        let mut s = QueueSizer::new(12_500);
        run(&mut s, [0, 0, 0, 5, 0], 1);
        // The unused twelfth packet goes to Web at once; Video's freed slots wait.
        assert_eq!(s.caps(), [1, 2, 2, 4, 1]);
    }

    #[test]
    fn web_burst_takes_the_spare_then_video_slots() {
        let mut s = QueueSizer::new(12_500);
        run(&mut s, [0, 0, 0, 5, 0], 1);
        run(&mut s, [0, 0, 0, 5, 0], 1);
        assert_eq!(s.caps(), [1, 2, 2, 6, 1]);
        run(&mut s, [0, 0, 0, 5, 0], 10);
        let caps = s.caps();
        assert_eq!(caps[Q_WEB], 6, "{caps:?}");
        // Web never eats the Calls and Trading reserve.
        assert_eq!(caps[Q_TRADING], 2);
        assert_eq!(caps[Q_CALLS], 2);
    }

    #[test]
    fn freed_slots_reach_the_taker_only_next_tick() {
        let mut s = QueueSizer::new(12_500);
        run(&mut s, [0, 0, 0, 0, 4], 1);
        assert_eq!(s.caps(), [1, 2, 2, 1, 4]);
        assert_eq!(s.caps().iter().sum::<u32>(), 10, "the freed Web slots wait a tick");
        run(&mut s, [0, 0, 0, 0, 4], 1);
        assert_eq!(s.caps()[Q_VIDEO], 6);
    }

    #[test]
    fn calls_take_from_bulk_queues_first() {
        let mut s = QueueSizer::new(12_500);
        run(&mut s, [0, 0, 3, 3, 0], 12);
        let caps = s.caps();
        assert!(caps[Q_CALLS] >= 4, "{caps:?}");
        assert!(caps[Q_CALLS] > caps[Q_WEB] || caps[Q_WEB] == FLOOR, "{caps:?}");
    }

    #[test]
    fn overloaded_queue_stops_growing() {
        let mut s = QueueSizer::new(50_000);
        // Drops that never fall, however much buffer Web gets.
        run(&mut s, [0, 0, 0, 50, 0], 40);
        let caps = s.caps();
        assert!(caps[Q_VIDEO] > FLOOR, "Web drained Video for nothing: {caps:?}");
    }

    #[test]
    fn caps_return_to_prior_after_quiet() {
        let mut s = QueueSizer::new(12_500);
        run(&mut s, [0, 0, 0, 5, 0], 12);
        assert_ne!(s.caps(), prior(12_500));
        run(&mut s, [0; QUEUES], 60);
        assert_eq!(s.caps(), prior(12_500));
    }

    #[test]
    fn upgraded_buffer_is_used() {
        let mut s = QueueSizer::new(25_000);
        assert_eq!(s.budget(), 25);
        run(&mut s, [0, 0, 0, 5, 0], 20);
        assert!(s.caps()[Q_WEB] > 8);
    }

    #[test]
    fn tiny_buffer_is_left_alone() {
        let mut s = QueueSizer::new(4_000);
        for _ in 0..10 {
            s.observe(&drops([0, 0, 9, 9, 9]));
            assert_eq!(s.tick(), None);
        }
    }

    #[test]
    fn short_or_long_drop_lists_are_safe() {
        let mut s = QueueSizer::new(12_500);
        s.observe(&PortDrops { port: 1, dropped: 3, policy: 0, queues: vec![3] });
        s.observe(&PortDrops { port: 1, dropped: 3, policy: 0, queues: vec![0, 0, 0, 0, 0, 0, 3] });
        s.tick();
    }

    #[test]
    fn specs_keep_the_old_weights() {
        let s = specs(12_500);
        let w: Vec<u32> = s.iter().map(|q| q.weight).collect();
        assert_eq!(w, vec![u32::MAX, u32::MAX, u32::MAX, 1, 1]);
        let caps: Vec<u32> = s.iter().map(|q| q.max_packets).collect();
        assert_eq!(caps, vec![1, 2, 2, 3, 3]);
    }
}
