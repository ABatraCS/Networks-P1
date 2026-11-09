//! The controller at S3: turn the table's cumulative counters into exact
//! 100 ms bins and window totals per source, then log every source that
//! passes the rule and every other source in its /24.

use crate::anchor::{Totals, same_slash_24};
use crate::detect::MAX_PROFILES;
use crate::program::{
    BUCKETS, BYTES_COUNTER, COUNTS_COUNTER, KEYS_COUNTER, KEYS_REGISTER, OVERFLOW_COUNTER, SLOTS, program,
};
use crate::record::{INVALID, PROFILE, encode};
use crate::rule::matches;
use crate::{BINS, TICK_NS, UNKNOWN};
use std::collections::{BTreeMap, VecDeque};
use switch_program_sdk::*;

/// Netflix live's switch in the truth runs; placement is fixed across runs.
pub const LOGGER: u32 = 3;
/// Sources judged per callback once the window closes.
const JUDGED_PER_CALLBACK: usize = 64;
/// 4 x 797 B profiles plus their action envelopes stay under a callback's 4096 B.
const WRITES_PER_CALLBACK: usize = 4;

pub struct Logger {
    me: u32,
    started: bool,
    finished: bool,
    invalid: bool,
    /// The last tick whose snapshot was read.
    last: u64,
    /// Whether each bin's snapshot followed the previous one directly.
    covered: [bool; BINS],
    keys: Vec<u64>,
    counts: Vec<u64>,
    bytes: Vec<u64>,
    overflow: Vec<u64>,
    history: BTreeMap<u32, [u32; BINS]>,
    /// Each source's packets and bytes as of the last snapshot read.
    totals: BTreeMap<u32, Totals>,
    frozen: bool,
    judged: usize,
    bursters: Vec<u32>,
    listed: bool,
    pending: VecDeque<Vec<u8>>,
}

impl Logger {
    /// Read the snapshot taken at `tick` into bin `tick - 1`. A snapshot
    /// after a missed one only resets the baseline; its bin is unknown.
    fn sample(&mut self, tick: u64, counters: &[wire::CounterSnapshotW]) {
        if tick <= self.last {
            self.invalid = true;
        }
        if tick > BINS as u64 {
            return;
        }
        let array = |id| counters.iter().find(|c| c.id.0 == id).map(|c| c.values.as_slice());
        let (Some(keys), Some(counts), Some(overflow), Some(bytes)) =
            (array(KEYS_COUNTER), array(COUNTS_COUNTER), array(OVERFLOW_COUNTER), array(BYTES_COUNTER))
        else {
            return;
        };
        if keys.len() != SLOTS || counts.len() != SLOTS || overflow.len() != BUCKETS || bytes.len() != SLOTS {
            return;
        }
        let bin = tick as usize - 1;
        let complete = tick == self.last + 1;
        self.covered[bin] = complete;
        for slot in 0..SLOTS {
            let (key, count, size) = (keys[slot], counts[slot], bytes[slot]);
            // Keys never change once set, counts and bytes never fall, and an empty slot counts nothing.
            let consistent = count >= self.counts[slot]
                && size >= self.bytes[slot]
                && (self.keys[slot] == 0 || key == self.keys[slot])
                && key <= u32::MAX as u64 + 1
                && (key != 0 || (count == 0 && size == 0));
            if !consistent {
                self.invalid = true;
                continue;
            }
            if key == 0 {
                continue;
            }
            let delta = count - self.counts[slot];
            if delta >= UNKNOWN as u64 {
                self.invalid = true;
            }
            let covered = &self.covered;
            // Before its key appeared, a source sent nothing in every bin that was sampled.
            let bins = self
                .history
                .entry((key - 1) as u32)
                .or_insert_with(|| std::array::from_fn(|s| if covered[s] { 0 } else { UNKNOWN }));
            bins[bin] = if complete { delta.min(UNKNOWN as u64) as u32 } else { UNKNOWN };
            self.totals.insert((key - 1) as u32, Totals { packets: count, bytes: size });
        }
        if overflow.iter().zip(&self.overflow).any(|(now, before)| now < before) {
            self.invalid = true;
        }
        self.keys.copy_from_slice(keys);
        self.counts.copy_from_slice(counts);
        self.bytes.copy_from_slice(bytes);
        self.overflow.copy_from_slice(overflow);
        self.last = tick;
    }

    /// A sixth source in a bucket went uncounted, and may share a source's counts.
    fn counted_alone(&self, ip: u32) -> bool {
        self.overflow[((ip as u64 + 1) % BUCKETS as u64) as usize] == 0
    }

    /// The bursters and every other source in their /24s, as records.
    fn list(&mut self) {
        let listed: Vec<u32> = self
            .history
            .keys()
            .copied()
            .filter(|&ip| self.counted_alone(ip) && self.bursters.iter().any(|&burster| same_slash_24(ip, burster)))
            .collect();
        for ip in listed {
            let totals = self.totals.get(&ip).copied().unwrap_or_default();
            match encode(PROFILE, ip, &totals, &self.history[&ip]) {
                Some(record) => self.pending.push_back(record),
                None => self.invalid = true,
            }
        }
        self.listed = true;
    }

    /// Judge a slice of the sources; once all are judged, list the records
    /// and write a few per callback, or the invalid marker.
    fn drain(&mut self) -> Vec<Action> {
        let judging: Vec<u32> = self
            .history
            .iter()
            .skip(self.judged)
            .take(JUDGED_PER_CALLBACK)
            .filter(|&(&ip, counts)| self.counted_alone(ip) && matches(counts))
            .map(|(&ip, _)| ip)
            .collect();
        self.judged = (self.judged + JUDGED_PER_CALLBACK).min(self.history.len());
        self.bursters.extend(judging);
        if self.judged < self.history.len() {
            return vec![];
        }
        if !self.listed {
            self.list();
        }
        if self.pending.len() > MAX_PROFILES {
            self.invalid = true;
        }
        if self.invalid {
            self.pending.clear();
            self.finished = true;
            return vec![actions::log_write(encode(INVALID, 0, &Totals::default(), &[0; BINS]).expect("zero counts encode"))];
        }
        let writes = (0..WRITES_PER_CALLBACK).map_while(|_| self.pending.pop_front()).map(actions::log_write).collect();
        self.finished = self.pending.is_empty();
        writes
    }
}

impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == LOGGER {
            setup.declare_register_array(KEYS_REGISTER, SLOTS as u32);
            setup.declare_counter_array(KEYS_COUNTER, SLOTS as u32);
            setup.declare_counter_array(COUNTS_COUNTER, SLOTS as u32);
            setup.declare_counter_array(OVERFLOW_COUNTER, BUCKETS as u32);
            setup.declare_counter_array(BYTES_COUNTER, SLOTS as u32);
            setup.set_program(text::parse_tiny_program(&program()).expect("program assembles"));
        }
        let logger = Self {
            me,
            started: false,
            finished: false,
            invalid: false,
            last: 0,
            covered: [false; BINS],
            keys: vec![0; SLOTS],
            counts: vec![0; SLOTS],
            bytes: vec![0; SLOTS],
            overflow: vec![0; BUCKETS],
            history: BTreeMap::new(),
            totals: BTreeMap::new(),
            frozen: false,
            judged: 0,
            bursters: vec![],
            listed: false,
            pending: VecDeque::new(),
        };
        (logger, setup)
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != LOGGER || self.finished {
            return vec![];
        }
        // Timers land on 100 ms boundaries, so each snapshot closes one bin.
        let mut out = vec![actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS)];
        if !self.started {
            self.started = true;
            // A first timer after 100 ms leaves bin 0 without a baseline.
            self.invalid = ev.now_ns >= TICK_NS;
            out.push(actions::name_logging_switch());
            return out;
        }
        let tick = ev.now_ns / TICK_NS;
        if tick == 0 {
            self.invalid = true;
            return out;
        }
        if !self.frozen {
            self.sample(tick, &ev.counters);
            self.frozen = tick >= BINS as u64;
        }
        if self.frozen {
            out.extend(self.drain());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect;
    use crate::rule::tests::on_off;

    const LIVE: u32 = 0x0a11_48c8; // 10.17.72.200
    const NETFLIX: u32 = 0x0a11_4873; // 10.17.72.115
    const VAULT: u32 = 0x0a1b_3c0d; // 10.27.60.13

    /// One source's packets per bin, all of `size` bytes.
    #[derive(Clone)]
    struct Source {
        ip: u32,
        counts: [u32; BINS],
        size: u64,
    }

    /// `n` bursts from 5.05 s: bins 50-70, 90-110, and so on.
    fn bursts(n: f64) -> [u32; BINS] {
        on_off(29.2, 2.0, 2.0, 5.05, 5.05 + 4.0 * n - 1.0)
    }

    /// Seven bursts, the fewest that pass; the fourth is in bins 170-190.
    fn seven_bursts() -> [u32; BINS] {
        bursts(7.0)
    }

    fn live() -> Source {
        Source { ip: LIVE, counts: seven_bursts(), size: 1000 }
    }

    fn netflix() -> Source {
        Source { ip: NETFLIX, counts: [33; BINS], size: 988 }
    }

    fn vault() -> Source {
        Source { ip: VAULT, counts: [10; BINS], size: 500 }
    }

    fn slot(ip: u32) -> usize {
        (ip as usize + 1) % BUCKETS
    }

    fn sent(source: &Source, through_bin: usize) -> u64 {
        source.counts[..through_bin].iter().map(|&n| n as u64).sum()
    }

    fn totals(source: &Source) -> Totals {
        let packets = sent(source, BINS);
        Totals { packets, bytes: packets * source.size }
    }

    fn record(source: &Source) -> Vec<u8> {
        encode(PROFILE, source.ip, &totals(source), &source.counts).unwrap()
    }

    /// The snapshot at `tick`: each source's cumulative packets and bytes through bin `tick - 1`.
    fn event(tick: u64, sources: &[Source]) -> TimerEvent {
        let (mut keys, mut counts, mut bytes) = (vec![0; SLOTS], vec![0; SLOTS], vec![0; SLOTS]);
        for source in sources {
            let packets = sent(source, (tick as usize).min(BINS));
            keys[slot(source.ip)] = source.ip as u64 + 1;
            counts[slot(source.ip)] = packets;
            bytes[slot(source.ip)] = packets * source.size;
        }
        let snapshot = |id, values| wire::CounterSnapshotW { id: wire::CounterArrayIdW(id), values };
        TimerEvent {
            now_ns: tick * TICK_NS,
            port_drops: vec![],
            counters: vec![
                snapshot(KEYS_COUNTER, keys),
                snapshot(COUNTS_COUNTER, counts),
                snapshot(OVERFLOW_COUNTER, vec![0; BUCKETS]),
                snapshot(BYTES_COUNTER, bytes),
            ],
        }
    }

    fn logged(actions: Vec<Action>) -> Vec<u8> {
        actions.into_iter().flat_map(|a| if let Action::LogWrite { bytes } = a { bytes } else { vec![] }).collect()
    }

    /// The log after a whole run of `sources`, with `tamper` applied to
    /// each tick's event (`None` = the callback never came).
    fn capture(sources: &[Source], tamper: impl Fn(u64, TimerEvent) -> Option<TimerEvent>) -> Vec<u8> {
        let (mut logger, _) = Logger::init(LOGGER, vec![]);
        logger.on_timer(event(0, &[]));
        (1..400u64)
            .filter_map(|tick| tamper(tick, event(tick, sources)))
            .flat_map(|ev| logged(logger.on_timer(ev)))
            .collect()
    }

    fn clean(sources: &[Source]) -> Vec<u8> {
        capture(sources, |_, ev| Some(ev))
    }

    fn invalid() -> Vec<u8> {
        encode(INVALID, 0, &Totals::default(), &[0; BINS]).unwrap()
    }

    #[test]
    fn a_clean_capture_logs_the_burster_and_its_slash_24_but_not_vault() {
        let log = clean(&[live(), netflix(), vault()]);
        assert_eq!(log, [record(&netflix()), record(&live())].concat(), "in address order");
        assert!(detect(&log));
    }

    #[test]
    fn a_burster_with_no_slash_24_neighbour_is_logged_alone_and_not_the_egg() {
        let log = clean(&[live(), vault()]);
        assert_eq!(log, record(&live()));
        assert!(!detect(&log));
    }

    #[test]
    fn a_burster_beside_vault_is_logged_with_vault_and_not_the_egg() {
        // 10.27.60.200, placed in Vault's /24 as Netflix live is in Netflix's.
        let vault_live = Source { ip: (VAULT & !0xff) | 200, ..live() };
        let log = clean(&[vault_live.clone(), vault(), netflix()]);
        assert_eq!(log, [record(&vault()), record(&vault_live)].concat());
        assert!(!detect(&log));
    }

    #[test]
    fn steady_sources_log_nothing() {
        assert!(clean(&[netflix(), vault(), Source { counts: [29; BINS], ..live() }]).is_empty());
    }

    #[test]
    fn six_bursts_log_nothing() {
        assert!(clean(&[Source { counts: bursts(6.0), ..live() }, netflix()]).is_empty());
    }

    #[test]
    fn totals_are_the_last_snapshot_at_39_s() {
        let mut late = netflix();
        late.counts[BINS - 1] = 500;
        let log = clean(&[live(), late.clone()]);
        let (_, _, logged_totals, _) = crate::record::decode(&log[..crate::record::RECORD_LEN]).unwrap();
        assert_eq!(logged_totals, totals(&late));
    }

    #[test]
    fn a_missed_callback_makes_its_bins_unknown() {
        let missing_in_burst = capture(&[live(), netflix()], |tick, ev| (tick != 181).then_some(ev));
        assert!(missing_in_burst.is_empty(), "bins 180-181 sit in the fourth burst");
        let missing_early = capture(&[live(), netflix()], |tick, ev| (tick != 2).then_some(ev));
        assert!(detect(&missing_early));
    }

    #[test]
    fn a_snapshot_without_every_array_counts_as_missed() {
        for array in 0..4 {
            let drop_array = |at: u64| {
                move |tick: u64, mut ev: TimerEvent| {
                    if tick == at {
                        ev.counters.remove(array);
                    }
                    Some(ev)
                }
            };
            assert!(capture(&[live(), netflix()], drop_array(181)).is_empty(), "array {array}");
            assert!(detect(&capture(&[live(), netflix()], drop_array(2))), "array {array}");
        }
    }

    #[test]
    fn a_changed_key_or_falling_count_or_bytes_voids_the_log() {
        let tamper = |array: usize, at: u64, value: u64| {
            capture(&[live(), netflix()], move |tick, mut ev| {
                if tick == at {
                    ev.counters[array].values[slot(LIVE)] = value;
                }
                Some(ev)
            })
        };
        assert_eq!(tamper(0, 200, 0), invalid(), "changed key");
        assert_eq!(tamper(1, 390, 1), invalid(), "falling count");
        assert_eq!(tamper(3, 390, 1), invalid(), "falling bytes");
    }

    #[test]
    fn an_empty_slot_with_bytes_voids_the_log() {
        let log = capture(&[live(), netflix()], |_, mut ev| {
            ev.counters[3].values[slot(VAULT)] = 500;
            Some(ev)
        });
        assert_eq!(log, invalid());
    }

    #[test]
    fn a_source_in_an_overflowed_bucket_is_not_judged_or_logged() {
        let overflow = |ip: u32| {
            capture(&[live(), netflix()], move |_, mut ev| {
                ev.counters[2].values[slot(ip)] = 1;
                Some(ev)
            })
        };
        assert!(overflow(LIVE).is_empty(), "the burster");
        assert_eq!(overflow(NETFLIX), record(&live()), "its neighbour");
    }

    #[test]
    fn only_the_logger_gets_a_program_or_a_timer() {
        let (mut other, setup) = Logger::init(LOGGER + 1, vec![]);
        assert!(setup.into_wire().program.stages.is_empty());
        assert!(other.on_timer(event(0, &[])).is_empty());
        let setup = Logger::init(LOGGER, vec![]).1.into_wire();
        assert_eq!(setup.program.stages.len(), 2);
        assert_eq!(setup.registers.iter().map(|r| (r.id.0, r.size)).collect::<Vec<_>>(), [(KEYS_REGISTER, SLOTS as u32)]);
        let counters: Vec<(u32, u32)> = setup.counters.iter().map(|c| (c.id.0, c.size)).collect();
        assert!(counters.contains(&(BYTES_COUNTER, SLOTS as u32)));
    }

    /// Drain a frozen history of `bursters` bursty sources in one /24 and
    /// `neighbours` steady ones in it, checking each callback's size.
    fn drained(bursters: u32, neighbours: u32) -> Vec<u8> {
        let (mut logger, _) = Logger::init(LOGGER, vec![]);
        (logger.started, logger.frozen) = (true, true);
        let base = LIVE & !0xff;
        for k in 0..bursters + neighbours {
            let counts = if k < bursters { seven_bursts() } else { [33; BINS] };
            logger.history.insert(base + k, counts);
            logger.totals.insert(base + k, Totals { packets: 13_000, bytes: 13_000 * 988 });
        }
        let mut log = vec![];
        for tick in 390..400 {
            let out = logger.on_timer(event(tick, &[]));
            let encoded = switch_program_sdk::__export::postcard::to_allocvec(&out).unwrap();
            assert!(encoded.len() <= 4096, "{} bytes at tick {tick}", encoded.len());
            log.extend(logged(out));
            if logger.finished {
                return log;
            }
        }
        panic!("still draining at 40 s");
    }

    #[test]
    fn sixteen_profiles_drain_in_callbacks_under_4096_bytes() {
        let log = drained(1, MAX_PROFILES as u32 - 1);
        assert_eq!(log.len(), MAX_PROFILES * crate::record::RECORD_LEN);
        assert!(detect(&log));
    }

    #[test]
    fn a_seventeenth_logged_source_voids_the_log() {
        assert_eq!(drained(1, MAX_PROFILES as u32), invalid());
        assert_eq!(drained(MAX_PROFILES as u32 + 1, 0), invalid());
    }
}
