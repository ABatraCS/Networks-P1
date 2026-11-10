//! Turns the switch's 100 ms counter readings into one record per second.

use crate::record::{BINS, MAX_SOURCES, Second, Source};
use std::collections::BTreeMap;

/// Counter arrays read at one tick.
pub struct Counters<'a> {
    /// Per slot: the source ip + 1, or 0 for an empty slot.
    pub keys: &'a [u64],
    /// Per slot: packets counted since the start.
    pub packets: &'a [u64],
    /// Some packet found no free slot.
    pub collided: bool,
}

#[derive(Default)]
pub struct Recorder {
    previous: Vec<u64>,
    last_tick: Option<u64>,
    invalid: bool,
    drops: [u16; BINS],
    counts: BTreeMap<u32, [u8; BINS]>,
}

impl Recorder {
    /// Tick t closes the interval ((t-1), t] x 100 ms: bin (t-1) % 10 of
    /// second (t-1) / 10. Returns the second once its last bin is in.
    pub fn record(&mut self, tick: u64, counters: Option<Counters>, drops: u64) -> Option<Second> {
        if self.last_tick.is_none_or(|last| tick != last + 1) {
            self.invalid = true;
        }
        self.last_tick = Some(tick);
        let closed = tick.checked_sub(1)?;
        let bin = (closed % BINS as u64) as usize;
        match counters {
            Some(c) => {
                self.invalid |= c.collided;
                for (slot, (&key, &total)) in c.keys.iter().zip(c.packets).enumerate() {
                    let new = total.saturating_sub(self.previous.get(slot).copied().unwrap_or(0));
                    if key > 0 && new > 0 {
                        let count = &mut self.counts.entry((key - 1) as u32).or_insert([0; BINS])[bin];
                        *count = (*count as u64 + new).min(u8::MAX as u64) as u8;
                    }
                }
                self.previous = c.packets.to_vec();
            }
            None => self.invalid = true,
        }
        self.drops[bin] = (self.drops[bin] as u64 + drops).min(u16::MAX as u64) as u16;
        (bin == BINS - 1).then(|| self.close((closed / BINS as u64) as u16))
    }

    fn close(&mut self, sec: u16) -> Second {
        let mut sources: Vec<Source> =
            std::mem::take(&mut self.counts).into_iter().map(|(ip, counts)| Source { ip, counts }).collect();
        sources.sort_by_key(|s| (std::cmp::Reverse(s.counts.iter().map(|&c| c as u32).sum::<u32>()), s.ip));
        sources.truncate(MAX_SOURCES);
        sources.sort_by_key(|s| s.ip);
        Second { sec, invalid: std::mem::take(&mut self.invalid), drops: std::mem::take(&mut self.drops), sources }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One source per slot; `per_tick[i](t)` is slot i's packets in the
    /// interval ending at tick t. Feeds ticks `ticks` and returns every
    /// second emitted.
    fn run(ips: &[u32], per_tick: &dyn Fn(usize, u64) -> u64, drops: u64, ticks: &[u64]) -> Vec<Second> {
        let keys: Vec<u64> = ips.iter().map(|&ip| ip as u64 + 1).collect();
        let mut packets = vec![0; ips.len()];
        let mut recorder = Recorder::default();
        ticks
            .iter()
            .filter_map(|&t| {
                packets.iter_mut().enumerate().for_each(|(i, p)| *p += per_tick(i, t));
                recorder.record(t, Some(Counters { keys: &keys, packets: &packets, collided: false }), drops)
            })
            .collect()
    }

    #[test]
    fn each_tick_fills_the_bin_it_closes() {
        let seconds = run(&[7], &|_, t| t, 1, &(10..=20).collect::<Vec<_>>());
        assert_eq!(seconds.len(), 2);
        assert_eq!((seconds[0].sec, seconds[0].invalid), (0, true), "the first tick has no previous one");
        let second = &seconds[1];
        assert_eq!((second.sec, second.invalid), (1, false));
        assert_eq!(second.drops, [1; BINS]);
        assert_eq!(second.sources, [Source { ip: 7, counts: std::array::from_fn(|b| 11 + b as u8) }]);
    }

    #[test]
    fn a_skipped_tick_invalidates_its_second() {
        let ticks: Vec<u64> = (10..=30).filter(|&t| t != 15).collect();
        let seconds = run(&[7], &|_, _| 3, 0, &ticks);
        let flags: Vec<(u16, bool)> = seconds.iter().map(|s| (s.sec, s.invalid)).collect();
        assert_eq!(flags, [(0, true), (1, true), (2, false)]);
    }

    #[test]
    fn a_collision_or_missing_counters_invalidates_the_second() {
        let keys = [8];
        for fault in ["collision", "missing"] {
            let mut recorder = Recorder::default();
            let seconds: Vec<Second> = (10..=20)
                .filter_map(|t| {
                    let packets = [t];
                    let collided = fault == "collision" && t == 13;
                    let reading = Counters { keys: &keys, packets: &packets, collided };
                    recorder.record(t, (fault != "missing" || t != 13).then_some(reading), 0)
                })
                .collect();
            assert!(seconds[1].invalid, "{fault}");
        }
    }

    #[test]
    fn only_the_busiest_sources_are_kept_in_ip_order() {
        let ips: Vec<u32> = (0..20).map(|i| 100 - i).collect();
        let seconds = run(&ips, &|i, _| i as u64 + 1, 0, &(10..=20).collect::<Vec<_>>());
        let kept: Vec<u32> = seconds[1].sources.iter().map(|s| s.ip).collect();
        assert_eq!(kept, (81..=96).collect::<Vec<u32>>());
    }

    #[test]
    fn counts_and_drops_saturate() {
        let seconds = run(&[7], &|_, _| 1000, 100_000, &(10..=20).collect::<Vec<_>>());
        assert_eq!(seconds[1].sources[0].counts, [255; BINS]);
        assert_eq!(seconds[1].drops, [u16::MAX; BINS]);
    }

    #[test]
    fn empty_slots_and_silent_sources_are_left_out() {
        let keys = [0, 8, 9];
        let mut recorder = Recorder::default();
        let seconds: Vec<Second> = (10..=20)
            .filter_map(|t| {
                let packets = [t, t, 4];
                recorder.record(t, Some(Counters { keys: &keys, packets: &packets, collided: false }), 0)
            })
            .collect();
        assert_eq!(seconds[1].sources.iter().map(|s| s.ip).collect::<Vec<_>>(), [7]);
    }
}
