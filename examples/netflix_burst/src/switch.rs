//! The controller at S3: turn the table's cumulative counters into exact
//! 100 ms bins per source, then log every source that passes the rule.

use crate::detect::MAX_PROFILES;
use crate::program::{BUCKETS, COUNTS_COUNTER, KEYS_COUNTER, KEYS_REGISTER, OVERFLOW_COUNTER, SLOTS, program};
use crate::record::{INVALID, PROFILE, encode};
use crate::rule::matches;
use crate::{BINS, TICK_NS, UNKNOWN};
use std::collections::{BTreeMap, VecDeque};
use switch_program_sdk::*;

/// Netflix live's switch in the truth runs; placement is fixed across runs.
pub const LOGGER: u32 = 3;
/// Sources judged per callback once the window closes.
const JUDGED_PER_CALLBACK: usize = 64;
/// 4 x 789 B profiles plus their action envelopes stay under a callback's 4096 B.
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
    overflow: Vec<u64>,
    history: BTreeMap<u32, [u32; BINS]>,
    frozen: bool,
    judged: usize,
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
        let (Some(keys), Some(counts), Some(overflow)) =
            (array(KEYS_COUNTER), array(COUNTS_COUNTER), array(OVERFLOW_COUNTER))
        else {
            return;
        };
        if keys.len() != SLOTS || counts.len() != SLOTS || overflow.len() != BUCKETS {
            return;
        }
        let bin = tick as usize - 1;
        let complete = tick == self.last + 1;
        self.covered[bin] = complete;
        for slot in 0..SLOTS {
            let (key, count) = (keys[slot], counts[slot]);
            // Keys never change once set, counts never fall, and an empty slot counts nothing.
            let consistent = count >= self.counts[slot]
                && (self.keys[slot] == 0 || key == self.keys[slot])
                && key <= u32::MAX as u64 + 1
                && (key != 0 || count == 0);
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
        }
        if overflow.iter().zip(&self.overflow).any(|(now, before)| now < before) {
            self.invalid = true;
        }
        self.keys.copy_from_slice(keys);
        self.counts.copy_from_slice(counts);
        self.overflow.copy_from_slice(overflow);
        self.last = tick;
    }

    /// Judge a slice of the sources; once all are judged, write a few
    /// profiles per callback, or the invalid marker.
    fn drain(&mut self) -> Vec<Action> {
        for (ip, counts) in self.history.iter().skip(self.judged).take(JUDGED_PER_CALLBACK) {
            // A sixth source in a bucket went uncounted, and may share a source's bins.
            let bucket = ((*ip as u64 + 1) % BUCKETS as u64) as usize;
            if self.overflow[bucket] == 0 && matches(counts) {
                match encode(PROFILE, *ip, counts) {
                    Some(record) => self.pending.push_back(record),
                    None => self.invalid = true,
                }
            }
            self.judged += 1;
        }
        if self.pending.len() > MAX_PROFILES {
            self.invalid = true;
        }
        if self.judged < self.history.len() {
            return vec![];
        }
        if self.invalid {
            self.pending.clear();
            self.finished = true;
            return vec![actions::log_write(encode(INVALID, 0, &[0; BINS]).expect("zero counts encode"))];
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
            overflow: vec![0; BUCKETS],
            history: BTreeMap::new(),
            frozen: false,
            judged: 0,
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

    const SLOT: usize = 2;
    const IP: u32 = 65;

    /// Three bursts, 15.05-25.05 s: bins 150-170, 190-210 and 230-250.
    fn three_bursts() -> [u32; BINS] {
        on_off(29.2, 2.0, 2.0, 15.05, 26.05)
    }

    fn event(tick: u64, count: u64) -> TimerEvent {
        let mut keys = vec![0; SLOTS];
        keys[SLOT] = IP as u64 + 1;
        let mut counts = vec![0; SLOTS];
        counts[SLOT] = count;
        let snapshot = |id, values| wire::CounterSnapshotW { id: wire::CounterArrayIdW(id), values };
        TimerEvent {
            now_ns: tick * TICK_NS,
            port_drops: vec![],
            counters: vec![
                snapshot(KEYS_COUNTER, keys),
                snapshot(COUNTS_COUNTER, counts),
                snapshot(OVERFLOW_COUNTER, vec![0; BUCKETS]),
            ],
        }
    }

    fn logged(actions: Vec<Action>) -> Vec<u8> {
        actions.into_iter().flat_map(|a| if let Action::LogWrite { bytes } = a { bytes } else { vec![] }).collect()
    }

    /// The log after a whole run of `counts` at one source, with `tamper`
    /// applied to each tick's event (`None` = the callback never came).
    fn capture(counts: [u32; BINS], tamper: impl Fn(u64, TimerEvent) -> Option<TimerEvent>) -> Vec<u8> {
        let (mut logger, _) = Logger::init(LOGGER, vec![]);
        logger.on_timer(event(0, 0));
        let cumulative: Vec<u64> = counts
            .iter()
            .scan(0, |sum, &n| {
                *sum += n as u64;
                Some(*sum)
            })
            .collect();
        (1..400u64)
            .filter_map(|tick| tamper(tick, event(tick, cumulative[(tick as usize).min(BINS) - 1])))
            .flat_map(|ev| logged(logger.on_timer(ev)))
            .collect()
    }

    #[test]
    fn a_clean_capture_logs_the_bursty_source() {
        let log = capture(three_bursts(), |_, ev| Some(ev));
        assert_eq!(log, encode(PROFILE, IP, &three_bursts()).unwrap());
        assert!(detect(&log));
    }

    #[test]
    fn a_steady_source_logs_nothing() {
        assert!(capture([29; BINS], |_, ev| Some(ev)).is_empty());
    }

    #[test]
    fn a_missed_callback_makes_its_bins_unknown() {
        let missing_in_burst = capture(three_bursts(), |tick, ev| (tick != 200).then_some(ev));
        assert!(missing_in_burst.is_empty(), "bins 199-200 sit in the middle burst");
        let missing_early = capture(three_bursts(), |tick, ev| (tick != 2).then_some(ev));
        assert!(detect(&missing_early));
    }

    #[test]
    fn a_snapshot_without_every_array_counts_as_missed() {
        let drop_overflow = |at: u64| {
            move |tick: u64, mut ev: TimerEvent| {
                if tick == at {
                    ev.counters.pop();
                }
                Some(ev)
            }
        };
        assert!(capture(three_bursts(), drop_overflow(200)).is_empty());
        assert!(detect(&capture(three_bursts(), drop_overflow(2))));
        assert!(detect(&capture(three_bursts(), drop_overflow(390))));
    }

    #[test]
    fn a_changed_key_or_falling_count_voids_the_log() {
        let changed_key = capture(three_bursts(), |tick, mut ev| {
            if tick == 200 {
                ev.counters[0].values[SLOT] = 0;
            }
            Some(ev)
        });
        let falling = capture(three_bursts(), |tick, mut ev| {
            if tick == 390 {
                ev.counters[1].values[SLOT] = 1;
            }
            Some(ev)
        });
        let marker = encode(INVALID, 0, &[0; BINS]).unwrap();
        assert_eq!((changed_key, falling), (marker.clone(), marker));
    }

    #[test]
    fn a_source_in_an_overflowed_bucket_is_not_judged() {
        let log = capture(three_bursts(), |_, mut ev| {
            ev.counters[2].values[(IP as usize + 1) % BUCKETS] = 1;
            Some(ev)
        });
        assert!(log.is_empty());
    }

    #[test]
    fn only_the_logger_gets_a_program_or_a_timer() {
        let (mut other, setup) = Logger::init(LOGGER + 1, vec![]);
        assert!(setup.into_wire().program.stages.is_empty());
        assert!(other.on_timer(event(0, 0)).is_empty());
        let setup = Logger::init(LOGGER, vec![]).1.into_wire();
        assert_eq!(setup.program.stages.len(), 2);
        assert_eq!(setup.registers.iter().map(|r| (r.id.0, r.size)).collect::<Vec<_>>(), [(KEYS_REGISTER, SLOTS as u32)]);
    }

    fn drained(qualifying: u32) -> Vec<u8> {
        let (mut logger, _) = Logger::init(LOGGER, vec![]);
        (logger.started, logger.frozen) = (true, true);
        for ip in 0..SLOTS as u32 {
            logger.history.insert(ip, if ip < qualifying { three_bursts() } else { [29; BINS] });
        }
        let mut log = vec![];
        for tick in 390..400 {
            let out = logger.on_timer(event(tick, 0));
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
        let log = drained(MAX_PROFILES as u32);
        assert_eq!(log.len(), MAX_PROFILES * crate::record::RECORD_LEN);
        assert!(detect(&log));
    }

    #[test]
    fn a_seventeenth_qualifying_source_voids_the_log() {
        assert_eq!(drained(MAX_PROFILES as u32 + 1), encode(INVALID, 0, &[0; BINS]).unwrap());
    }
}
