//! The `ladder` build (local egg 34): each UDP packet in on a host port at
//! TTL 0-7 is counted by TTL, and as a step when its sender's last such
//! packet was the TTL just below it (7 wraps to 0). Each second the
//! logging switch writes the counts and the steps as HOST_TTLS.
use super::*;

pub const ENABLED: bool = cfg!(feature = "ladder");
/// Each sender's last TTL 0-7, plus one (0: none yet), indexed by the low
/// 12 bits of its address.
const LAST: u32 = 4;
const SENDERS: u32 = 4096;
/// Packets at slot `ttl + 8 * step`.
pub(crate) const COUNTER: u32 = 7;
pub(crate) const SLOTS: usize = 2 * LADDER_RUNGS;
/// The packet's counter slot plus one; 0 is not counted.
const SLOT_META: u32 = 30;
const PROTO_UDP: u8 = 17;

pub fn setup(setup: &mut ProgramSetup) {
    setup.declare_register_array(LAST, SENDERS);
    setup.declare_counter_array(COUNTER, SLOTS as u32);
}

/// Two stages, one memory each: the sender's last TTL, then the count.
pub fn stages() -> String {
    let remember = low_ttl::stage(&format!("
        load r0, ingress_port
        const r1, {APP_PORT}
        lt r2, r0, r1
        bif r2 -> @skip
        load r3, ip_proto
        const r4, {PROTO_UDP}
        eq r5, r3, r4
        const r6, 0
        eq r7, r5, r6
        bif r7 -> @skip
        load r8, ip_ttl
        const r9, {LADDER_RUNGS}
        lt r10, r8, r9
        eq r11, r10, r6
        bif r11 -> @skip
        load r12, ip_src
        const r13, {mask}
        and r14, r12, r13
        rread a{LAST}[r14] -> r15
        const r16, 1
        add r17, r8, r16
        rwrite a{LAST}[r14], r17
        const r18, {top}
        and r19, r15, r18
        eq r20, r19, r8
        lt r21, r6, r15
        and r22, r20, r21
        bif r22 -> @step
        storem m{SLOT_META}, r17
        bif r16 -> @skip
        step:
        const r23, {step_slot}
        add r24, r8, r23
        storem m{SLOT_META}, r24
        skip:
        noop
    ", mask = SENDERS - 1, top = LADDER_RUNGS - 1, step_slot = LADDER_RUNGS + 1));
    let count = low_ttl::stage(&format!("
        loadm r0, m{SLOT_META}
        const r1, 0
        eq r2, r0, r1
        bif r2 -> @end
        const r3, 1
        sub r4, r0, r3
        counter c{COUNTER}[r4], r3
        end:
        noop
    "));
    remember + &count
}

/// What HOST_TTLS reads off `COUNTER`: its change since the last second.
#[derive(Debug, Default)]
pub struct Ladder {
    last: Vec<u64>,
}

impl Ladder {
    /// `None` for a second with no packet counted.
    pub fn second(&mut self, switch: u8, end_s: u16, now: &CounterSnapshot) -> Option<Record> {
        let moved: Vec<u64> = (0..SLOTS)
            .map(|i| now.values.get(i).copied().unwrap_or(0).saturating_sub(self.last.get(i).copied().unwrap_or(0)))
            .collect();
        self.last = now.values.clone();
        let byte = |n: u64| n.min(u8::MAX as u64) as u8;
        let counts: Vec<u8> = (0..LADDER_RUNGS).map(|t| byte(moved[t] + moved[LADDER_RUNGS + t])).collect();
        let steps = byte(moved[LADDER_RUNGS..].iter().sum());
        counts.iter().any(|&c| c > 0).then_some(Record::HostTtls { switch, end_s, steps, counts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use competitive_net_sim::{tinyvm as vm, CounterArray, CounterArrayId, IpAddr, Packet, PacketId, PortId, RegisterArray, RegisterArrayId, StageProgram, TinyProgram, TinyVmState};

    const HOST: u16 = APP_PORT;
    const MAPPER: u32 = 0x0a14_dc7d;
    const OTHER: u32 = 0x0a14_dc7e;

    /// The generated stages, run in the simulator's VM.
    struct Switch {
        stages: Vec<StageProgram>,
        state: TinyVmState,
    }

    fn switch() -> Switch {
        let program = text::parse_tiny_program(&stages()).unwrap();
        let stages: Vec<StageProgram> = program.stages.iter().map(low_ttl::tests::decode_wire_stage).collect();
        assert_eq!(stages.len(), 2);
        let mut state = TinyVmState::default();
        state.registers.push(RegisterArray::new(RegisterArrayId::new(LAST), SENDERS as usize));
        state.counters.push(CounterArray::new(CounterArrayId::new(COUNTER), SLOTS));
        vm::validate(&TinyProgram { stages: stages.clone() }, &state, &vm::ValidatorLimits::default()).unwrap();
        Switch { stages, state }
    }

    impl Switch {
        fn send(&mut self, src: u32, port: u16, proto: u8, ttls: &[u8]) {
            for &ttl in ttls {
                let mut packet = Packet::new(PacketId::new(0), std::time::Duration::ZERO, 64);
                packet.ip_src = IpAddr(src);
                packet.ip_proto = proto;
                packet.ip_ttl = ttl;
                packet.ingress_port = Some(PortId::new(port));
                let mut result = vm::PipelineResult::default();
                for stage in &self.stages {
                    assert_eq!(vm::run_stage(stage, &mut packet, &mut self.state, &mut result), vm::StageDecision::Continue);
                }
            }
        }
        fn udp(&mut self, src: u32, ttls: &[u8]) {
            self.send(src, HOST, PROTO_UDP, ttls);
        }
        /// (plain, step) packets at each TTL 0-7.
        fn counted(&self) -> Vec<(u64, u64)> {
            let data = &self.state.counters[0].data;
            (0..LADDER_RUNGS).map(|t| (data[t], data[LADDER_RUNGS + t])).collect()
        }
    }

    #[test]
    fn ladder_counts_a_rung_after_the_one_below_as_a_step_and_7_wraps_to_0() {
        let mut s = switch();
        s.udp(MAPPER, &[0, 1, 2, 3, 4, 5, 6, 7, 0, 1]);
        // The sender's first packet follows nothing.
        assert_eq!(s.counted(), vec![(1, 1), (0, 2), (0, 1), (0, 1), (0, 1), (0, 1), (0, 1), (0, 1)]);
    }

    #[test]
    fn ladder_a_repeat_a_skip_or_a_fall_is_not_a_step() {
        let mut s = switch();
        s.udp(MAPPER, &[3, 3, 5, 2, 0]);
        assert_eq!(s.counted(), vec![(1, 0), (0, 0), (1, 0), (2, 0), (0, 0), (1, 0), (0, 0), (0, 0)]);
    }

    #[test]
    fn ladder_keeps_each_senders_order_apart() {
        let mut s = switch();
        for ttl in 0..3 {
            s.udp(MAPPER, &[ttl]);
            s.udp(OTHER, &[ttl]);
        }
        assert_eq!(s.counted()[..3], [(2, 0), (0, 2), (0, 2)]);
    }

    #[test]
    fn ladder_counts_only_udp_in_on_a_host_port_at_ttl_0_to_7() {
        let mut s = switch();
        s.send(MAPPER, HOST, 6, &[0, 1, 2]);
        s.send(MAPPER, HOST, PROTO_REPORT, &[3]);
        s.send(MAPPER, HOST - 1, PROTO_UDP, &[0, 1]);
        s.udp(MAPPER, &[8, 9, 63]);
        assert_eq!(s.counted(), vec![(0, 0); LADDER_RUNGS]);
    }

    #[test]
    fn ladder_packets_it_leaves_out_do_not_break_a_senders_order() {
        // A taller ladder's TTL 8 and up between 7 and 0, and a TCP packet
        // between 0 and 1: both rungs after them are still steps.
        let mut s = switch();
        s.udp(MAPPER, &[7, 8, 9]);
        s.udp(MAPPER, &[0]);
        s.send(MAPPER, HOST, 6, &[5]);
        s.udp(MAPPER, &[1]);
        assert_eq!(s.counted()[..2], [(0, 1), (0, 1)]);
        assert_eq!(s.counted()[7], (1, 0));
    }

    #[test]
    fn ladder_host_ttls_is_14_bytes_with_steps_before_the_counts() {
        let record = Record::HostTtls { switch: 4, end_s: 0x0102, steps: 7, counts: vec![1, 2, 3, 4, 5, 6, 7, 8] };
        let bytes = record.encode();
        assert_eq!(bytes, [TAG_HOST_TTLS, 4, 2, 1, 7, 8, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(Record::decode(&bytes), vec![record]);
    }

    fn snapshot(values: Vec<u64>) -> CounterSnapshot {
        CounterSnapshot { id: wire::CounterArrayIdW(COUNTER), values }
    }

    #[test]
    fn ladder_second_adds_steps_into_each_ttls_count_and_totals_them() {
        let mut values = vec![0; SLOTS];
        values[0] = 1;
        values[LADDER_RUNGS..].fill(2);
        let record = Ladder::default().second(4, 9, &snapshot(values));
        assert_eq!(record, Some(Record::HostTtls { switch: 4, end_s: 9, steps: 16, counts: vec![3, 2, 2, 2, 2, 2, 2, 2] }));
    }

    #[test]
    fn ladder_second_counts_only_what_moved_and_nothing_is_no_record() {
        let mut ladder = Ladder::default();
        let mut values = vec![0; SLOTS];
        values[2] = 5;
        values[LADDER_RUNGS + 3] = 4;
        ladder.second(4, 1, &snapshot(values.clone()));
        assert_eq!(ladder.second(4, 2, &snapshot(values.clone())), None);
        values[LADDER_RUNGS + 3] += 1;
        assert_eq!(ladder.second(4, 3, &snapshot(values)), Some(Record::HostTtls { switch: 4, end_s: 3, steps: 1, counts: vec![0, 0, 0, 1, 0, 0, 0, 0] }));
    }

    #[test]
    fn ladder_second_saturates_counts_and_steps_at_255() {
        let mut values = vec![0; SLOTS];
        values[LADDER_RUNGS] = 300;
        values[LADDER_RUNGS + 1] = 100;
        let record = Ladder::default().second(4, 1, &snapshot(values));
        assert_eq!(record, Some(Record::HostTtls { switch: 4, end_s: 1, steps: 255, counts: vec![255, 100, 0, 0, 0, 0, 0, 0] }));
    }
}
