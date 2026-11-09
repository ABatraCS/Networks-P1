use super::{BUCKETS, Bucket, Second, encode};
use switch_program_sdk::*;

/// The victim's switch in truth runs 1-2 [user].
pub const LOGGER: u32 = 7;
const COUNTER_ID: u32 = 1;
const SLOTS: usize = BUCKETS * BUCKETS;
const SECOND_NS: u64 = 1_000_000_000;

/// Counts UDP leaving a host port into `c1[(dst & 15) * 16 + (src & 15)]`.
/// `harness_egress` is the chosen port + 1, so >= 101 means port >= 100.
/// No shift in TinyVM: four doublings multiply by 16.
const PROGRAM: &str = "stage alu=64 mem=4
const r1, 1
load r2, ip_proto
const r3, 17
xor r4, r2, r3
bif r4 -> 20
load r2, harness_egress
const r3, 101
lt r4, r2, r3
bif r4 -> 20
load r5, ip_dst
const r6, 15
and r5, r5, r6
add r5, r5, r5
add r5, r5, r5
add r5, r5, r5
add r5, r5, r5
load r7, ip_src
and r7, r7, r6
add r5, r5, r7
counter c1[r5], r1
noop
";

pub struct Logger {
    me: u32,
    started: bool,
    previous: Vec<u64>,
}

impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == LOGGER {
            setup.declare_counter_array(COUNTER_ID, SLOTS as u32);
            setup.set_program(text::parse_tiny_program(PROGRAM).expect("ddos_fanin program assembles"));
        }
        (Self { me, started: false, previous: vec![0; SLOTS] }, setup)
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != LOGGER {
            return vec![];
        }
        let mut out = vec![actions::schedule_timer(SECOND_NS - ev.now_ns % SECOND_NS)];
        let counts = ev.counters.iter().find(|c| c.id.0 == COUNTER_ID).map(|c| c.values.as_slice());
        if !self.started {
            self.started = true;
            out.push(actions::name_logging_switch());
            if let Some(counts) = counts.filter(|c| c.len() == SLOTS) {
                self.previous = counts.to_vec();
            }
            return out;
        }
        // A missing array or a counter that went backwards leaves this
        // second unlogged: the detector reads that as missing, never as zero.
        let Some(counts) = counts.filter(|c| c.len() == SLOTS) else {
            return out;
        };
        let deltas: Option<Vec<u64>> = counts.iter().zip(&self.previous).map(|(now, before)| now.checked_sub(*before)).collect();
        self.previous = counts.to_vec();
        let Some(deltas) = deltas else {
            return out;
        };
        let second = (ev.now_ns / SECOND_NS).saturating_sub(1).min(u16::MAX as u64) as u16;
        out.push(actions::log_write(encode(second, &buckets(&deltas))));
        out
    }
}

/// Per destination bucket: total packets, and the source slots that sent any.
fn buckets(deltas: &[u64]) -> Second {
    deltas
        .chunks_exact(BUCKETS)
        .enumerate()
        .filter_map(|(bucket, slots)| {
            let packets = slots.iter().sum::<u64>().min(u32::MAX as u64) as u32;
            let sources = slots.iter().enumerate().filter(|(_, n)| **n > 0).fold(0u16, |map, (slot, _)| map | 1 << slot);
            (packets > 0).then_some((bucket as u8, Bucket { packets, sources }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode;

    fn event(sec: u64, counts: Option<Vec<u64>>) -> TimerEvent {
        TimerEvent {
            now_ns: sec * SECOND_NS + 2_000_000,
            port_drops: vec![],
            counters: counts
                .into_iter()
                .map(|values| wire::CounterSnapshotW { id: wire::CounterArrayIdW(COUNTER_ID), values })
                .collect(),
        }
    }

    fn logged(actions: &[Action]) -> Vec<u8> {
        actions
            .iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => bytes.clone(),
                _ => vec![],
            })
            .collect()
    }

    fn counts(cells: &[(usize, usize, u64)]) -> Vec<u64> {
        let mut v = vec![0; SLOTS];
        for &(bucket, slot, n) in cells {
            v[bucket * BUCKETS + slot] = n;
        }
        v
    }

    fn started() -> Logger {
        let (mut logger, _) = Logger::init(LOGGER, vec![]);
        let first = logger.on_timer(event(0, Some(vec![0; SLOTS])));
        assert!(first.iter().any(|a| matches!(a, Action::NameLoggingSwitch)));
        assert!(logged(&first).is_empty());
        logger
    }

    #[test]
    fn only_s7_gets_a_program_and_logs() {
        for me in (0..15).filter(|&s| s != LOGGER) {
            let (mut logger, setup) = Logger::init(me, vec![]);
            assert!(setup.into_wire().program.stages.is_empty());
            assert!(logger.on_timer(event(0, None)).is_empty());
        }
        let s7 = Logger::init(LOGGER, vec![]).1.into_wire();
        assert_eq!((s7.program.stages.len(), s7.counters.len()), (1, 1));
    }

    #[test]
    fn every_branch_skips_to_the_final_noop() {
        let program = text::parse_tiny_program(PROGRAM).unwrap();
        let instrs = &program.stages[0].instrs;
        let end = instrs.len() as u32 - 1;
        assert!(matches!(instrs[end as usize], wire::InstrW::Noop));
        let targets: Vec<u32> = instrs
            .iter()
            .filter_map(|i| match i {
                wire::InstrW::BranchIf { target, .. } => Some(*target),
                _ => None,
            })
            .collect();
        assert_eq!(targets, vec![end, end]);
    }

    #[test]
    fn each_second_logs_per_bucket_packets_and_a_map_of_source_slots() {
        let mut logger = started();
        let out = logger.on_timer(event(1, Some(counts(&[(5, 0, 300), (5, 9, 2), (5, 15, 1), (12, 3, 7)]))));
        let expected = Second::from([
            (5, Bucket { packets: 303, sources: 1 | 1 << 9 | 1 << 15 }),
            (12, Bucket { packets: 7, sources: 1 << 3 }),
        ]);
        assert_eq!(decode(&logged(&out)), [(0, expected)].into());
    }

    #[test]
    fn counts_are_per_second_differences_and_idle_buckets_are_left_out() {
        let mut logger = started();
        logger.on_timer(event(1, Some(counts(&[(5, 0, 300), (12, 3, 7)]))));
        let out = logger.on_timer(event(2, Some(counts(&[(5, 0, 500), (12, 3, 7)]))));
        let expected = Second::from([(5, Bucket { packets: 200, sources: 1 })]);
        assert_eq!(decode(&logged(&out)), [(1, expected)].into());
    }

    #[test]
    fn a_missing_array_or_a_counter_going_backwards_leaves_the_second_unlogged() {
        let mut logger = started();
        logger.on_timer(event(1, Some(counts(&[(5, 0, 300)]))));
        assert!(logged(&logger.on_timer(event(2, None))).is_empty());
        assert!(logged(&logger.on_timer(event(3, Some(counts(&[(5, 0, 100)]))))).is_empty());
        let resumed = logged(&logger.on_timer(event(4, Some(counts(&[(5, 0, 150)])))));
        assert_eq!(decode(&resumed)[&3][&5].packets, 50);
    }

    #[test]
    fn every_timer_aims_at_the_next_whole_second() {
        let mut logger = started();
        let out = logger.on_timer(event(1, Some(vec![0; SLOTS])));
        assert!(out.iter().any(|a| matches!(a, Action::ScheduleTimer { delay_ns } if *delay_ns == SECOND_NS - 2_000_000)));
    }

    #[test]
    fn the_worst_timer_input_and_output_fit_the_4096_byte_abi() {
        let mut ev = event(39, Some(vec![u32::MAX as u64; SLOTS]));
        ev.port_drops = (0..16)
            .map(|_| wire::PortDropsW { port: u16::MAX, dropped: u32::MAX, policy: u32::MAX, queues: vec![u32::MAX; 2] })
            .collect();
        assert!(postcard::to_allocvec(&ev).unwrap().len() <= 4096 - 512);
        let mut logger = started();
        let out = logger.on_timer(ev);
        assert_eq!(decode(&logged(&out))[&38].len(), BUCKETS);
        assert!(postcard::to_allocvec(&out).unwrap().len() <= 4096);
    }
}
