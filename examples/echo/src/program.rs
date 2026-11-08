//! The data plane: run-length parity of repeated (seq, size) data packets
//! per host ingress port, and a punt for every report packet.

/// `a1`: per tracked port, `[last seq, last size, parity, acked]` (parity 1
/// = the open run has odd length; acked 1 = an ack went out to that port
/// since its last data packet).
pub const REGISTER_ID: u32 = 1;
pub const REGISTER_SLOTS: u32 = 4 * crate::record::PORTS as u32;
/// `c2`: per tracked port, `[closed runs, odd closed runs]`.
pub const COUNTER_ID: u32 = 2;
pub const COUNTER_SLOTS: usize = 2 * crate::record::PORTS;
/// The `ip_proto` of our reports; nothing else in the network uses it.
pub const PROTO_REPORT: u8 = 93;
pub const PUNT_REPORT: u32 = 2;

/// Three stages, one memory resource each. Branch targets are absolute
/// instruction numbers; `bif` on a register known to be non-zero is a jump.
pub const PROGRAM: &str = "
stage alu=2 mem=0
load r1, ip_proto            # 0
const r2, 93                 # 1
eq r3, r1, r2                # 2
bif r3 -> 5                  # 3
bif r2 -> 6                  # 4
punt 2                       # 5
noop                         # 6

stage alu=32 mem=10
const r0, 0                  # 0
storem m1, r0                # 1  close a run: 0
storem m2, r0                # 2  it was odd: 0
storem m3, r0                # 3  its counter index: 0
const r15, 1                 # 4
load r1, kind                # 5
bif r1 -> 45                 # 6  not data
load r2, seq                 # 7
eq r3, r2, r0                # 8
bif r3 -> 61                 # 9  unnumbered
load r4, ingress_port        # 10
const r5, 100                # 11
sub r7, r4, r5               # 12 i = port - 100, wrapping past 31 for a switch port
const r8, 32                 # 13
lt r6, r7, r8                # 14
eq r6, r6, r0                # 15
bif r6 -> 61                 # 16 not a tracked host port
add r9, r7, r7               # 17 2i: counter index
add r10, r9, r9              # 18 4i: last seq
add r11, r10, r15            # 19 last size
add r12, r11, r15            # 20 parity
add r13, r12, r15            # 21 an ack went back since
rread a1[r10] -> r3          # 22
rread a1[r11] -> r14         # 23
load r5, size                # 24
eq r6, r3, r2                # 25
eq r8, r14, r5               # 26
and r6, r6, r8               # 27
rread a1[r13] -> r8          # 28
eq r8, r8, r0                # 29
and r6, r6, r8               # 30
rread a1[r12] -> r8          # 31
rwrite a1[r13], r0           # 32
bif r6 -> 43                 # 33 the same packet again, no ack between
eq r14, r3, r0               # 34
bif r14 -> 39                # 35 the port's first packet
storem m1, r15               # 36
storem m2, r8                # 37
storem m3, r9                # 38
rwrite a1[r10], r2           # 39
rwrite a1[r11], r5           # 40
rwrite a1[r12], r15          # 41
bif r15 -> 61                # 42
xor r8, r8, r15              # 43
rwrite a1[r12], r8           # 44
const r5, 4                  # 45
eq r6, r1, r5                # 46
eq r6, r6, r0                # 47
bif r6 -> 61                 # 48 not an ack
load r4, harness_egress      # 49 out port + 1; 0 = no route
const r5, 101                # 50
sub r7, r4, r5               # 51
const r8, 32                 # 52
lt r6, r7, r8                # 53
eq r6, r6, r0                # 54
bif r6 -> 61                 # 55 not out a tracked host port
add r9, r7, r7               # 56
add r10, r9, r9              # 57
const r11, 3                 # 58
add r13, r10, r11            # 59
rwrite a1[r13], r15          # 60
noop                         # 61

stage alu=3 mem=2
loadm r1, m1                 # 0
const r0, 0                  # 1
eq r2, r1, r0                # 2
bif r2 -> 9                  # 3
loadm r3, m3                 # 4
counter c2[r3], r1           # 5  runs += 1
add r3, r3, r1               # 6
loadm r4, m2                 # 7
counter c2[r3], r4           # 8  odd += parity
noop                         # 9
";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire_to_vm;
    use competitive_net_sim::{
        CounterArray, CounterArrayId, MetaKey, Packet, PacketId, PacketKind, PortId, PuntReason, RegisterArray,
        RegisterArrayId, StageProgram, TinyProgram, TinyVmState, tinyvm as vm,
    };
    use switch_program_sdk::{text, wire};

    const VAULT_PORT: u16 = 104;
    const SIZE: u64 = 500;

    struct Pipeline {
        stages: Vec<StageProgram>,
        state: TinyVmState,
    }

    impl Pipeline {
        fn new() -> Self {
            let program = text::parse_tiny_program(PROGRAM).expect("echo program assembles");
            let stages: Vec<StageProgram> = program.stages.iter().map(wire_to_vm::stage).collect();
            let mut state = TinyVmState::default();
            state.registers.push(RegisterArray::new(RegisterArrayId::new(REGISTER_ID), REGISTER_SLOTS as usize));
            state.counters.push(CounterArray::new(CounterArrayId::new(COUNTER_ID), COUNTER_SLOTS));
            vm::validate(&TinyProgram { stages: stages.clone() }, &state, &vm::ValidatorLimits::default())
                .expect("echo program validates");
            Self { stages, state }
        }

        /// Runs every stage until one punts; the punt reason, if any.
        fn run(&mut self, mut packet: Packet) -> Option<PuntReason> {
            self.stages.iter().find_map(|stage| {
                match vm::run_stage(stage, &mut packet, &mut self.state, &mut vm::PipelineResult::default()) {
                    vm::StageDecision::Punt(reason) => Some(reason),
                    _ => None,
                }
            })
        }

        fn data(&mut self, port: u16, seq: u64, size: u64) -> Option<PuntReason> {
            let mut packet = Packet::new(PacketId::new(0), std::time::Duration::ZERO, size);
            packet.ingress_port = Some(PortId::new(port));
            packet.seq = Some(seq);
            self.run(packet)
        }

        /// An ack on its way out to the host at `port`.
        fn ack_to(&mut self, port: Option<u16>) {
            let mut ack = Packet::new(PacketId::new(0), std::time::Duration::ZERO, 40);
            ack.ingress_port = Some(PortId::new(1));
            ack.harness_egress = port.map(PortId::new);
            ack.seq = Some(7);
            ack.kind = PacketKind::Ack;
            self.run(ack);
        }

        fn stream(&mut self, port: u16, seqs: &[u64]) {
            for &seq in seqs {
                self.data(port, seq, SIZE);
            }
        }

        /// (closed runs, odd closed runs) at `port`.
        fn runs(&self, port: u16) -> (u64, u64) {
            let i = 2 * (port as usize - 100);
            (self.state.counters[0].data[i], self.state.counters[0].data[i + 1])
        }
    }

    #[test]
    fn every_data_packet_twice_closes_only_even_runs() {
        let mut p = Pipeline::new();
        p.stream(VAULT_PORT, &[1, 1, 2, 2, 3, 3, 2, 2, 4, 4, 5, 5]);
        assert_eq!(p.runs(VAULT_PORT), (5, 0), "the last run stays open");
    }

    #[test]
    fn a_plain_sender_with_retransmits_closes_only_odd_runs() {
        let mut p = Pipeline::new();
        p.stream(VAULT_PORT, &[1, 2, 3, 2, 4, 5, 3, 6, 7]);
        assert_eq!(p.runs(VAULT_PORT), (8, 8));
    }

    #[test]
    fn a_seq_resent_back_to_back_counts_its_whole_run() {
        let mut p = Pipeline::new();
        p.stream(VAULT_PORT, &[1, 1, 1, 2, 2, 2, 2, 3]);
        assert_eq!(p.runs(VAULT_PORT), (2, 1));
    }

    #[test]
    fn the_same_seq_at_another_size_starts_a_new_run() {
        let mut p = Pipeline::new();
        p.data(VAULT_PORT, 1, SIZE);
        p.data(VAULT_PORT, 1, SIZE + 1);
        p.data(VAULT_PORT, 2, SIZE);
        assert_eq!(p.runs(VAULT_PORT), (2, 2));
    }

    #[test]
    fn ports_keep_their_own_runs_when_interleaved() {
        let mut p = Pipeline::new();
        for seq in 1..=4 {
            p.stream(100, &[seq, seq]);
            p.stream(131, &[seq]);
        }
        assert_eq!((p.runs(100), p.runs(131)), ((3, 0), (3, 3)));
    }

    #[test]
    fn the_hosts_own_acks_and_unnumbered_packets_are_not_data_and_do_not_split_a_pair() {
        let mut p = Pipeline::new();
        p.data(VAULT_PORT, 1, SIZE);
        let mut ack = Packet::new(PacketId::new(0), std::time::Duration::ZERO, 40);
        ack.ingress_port = Some(PortId::new(VAULT_PORT));
        ack.harness_egress = Some(PortId::new(2));
        ack.seq = Some(7);
        ack.kind = PacketKind::Ack;
        p.run(ack);
        p.data(VAULT_PORT, 0, 0);
        p.stream(VAULT_PORT, &[1, 2]);
        assert_eq!(p.runs(VAULT_PORT), (1, 0));
    }

    #[test]
    fn a_repeat_after_an_ack_went_back_to_the_host_is_a_resend_not_a_pair() {
        let mut p = Pipeline::new();
        p.data(VAULT_PORT, 1, SIZE);
        p.ack_to(Some(VAULT_PORT));
        p.stream(VAULT_PORT, &[1, 2]);
        assert_eq!(p.runs(VAULT_PORT), (2, 2));
    }

    #[test]
    fn an_ack_to_another_host_port_does_not_split_a_pair() {
        let mut p = Pipeline::new();
        p.data(VAULT_PORT, 1, SIZE);
        p.ack_to(Some(VAULT_PORT + 1));
        p.stream(VAULT_PORT, &[1, 2]);
        assert_eq!(p.runs(VAULT_PORT), (1, 0));
    }

    #[test]
    fn acks_between_echoed_pairs_leave_every_run_even() {
        let mut p = Pipeline::new();
        for seq in 1..=3 {
            p.ack_to(Some(VAULT_PORT));
            p.stream(VAULT_PORT, &[seq, seq]);
        }
        p.stream(VAULT_PORT, &[4]);
        assert_eq!(p.runs(VAULT_PORT), (3, 0));
    }

    #[test]
    fn a_spurious_resend_one_tick_after_each_send_closes_only_odd_runs() {
        // RTT just over the pacing interval: s, ack, s, s+1, ack, s+1, ...
        let mut p = Pipeline::new();
        for seq in 1..=4 {
            p.data(VAULT_PORT, seq, SIZE);
            p.ack_to(Some(VAULT_PORT));
            p.data(VAULT_PORT, seq, SIZE);
        }
        p.stream(VAULT_PORT, &[5]);
        assert_eq!(p.runs(VAULT_PORT), (8, 8));
    }

    #[test]
    fn other_control_packets_out_to_the_host_do_not_split_a_pair() {
        for kind in [PacketKind::SimpleBgp, PacketKind::TraceProbe, PacketKind::TraceReply, PacketKind::Keepalive] {
            let mut p = Pipeline::new();
            p.data(VAULT_PORT, 1, SIZE);
            let mut control = Packet::new(PacketId::new(0), std::time::Duration::ZERO, 40);
            control.ingress_port = Some(PortId::new(1));
            control.harness_egress = Some(PortId::new(VAULT_PORT));
            control.kind = kind;
            p.run(control);
            p.stream(VAULT_PORT, &[1, 2]);
            assert_eq!(p.runs(VAULT_PORT), (1, 0), "{kind:?}");
        }
    }

    #[test]
    fn acks_out_a_switch_port_past_the_host_ports_or_unrouted_touch_nothing() {
        let mut p = Pipeline::new();
        for port in [None, Some(0), Some(3), Some(99), Some(132), Some(200)] {
            p.ack_to(port);
        }
        assert!(p.state.registers[0].data.iter().all(|&n| n == 0));
        assert!(p.state.counters[0].data.iter().all(|&n| n == 0));
    }

    #[test]
    fn switch_ports_and_ports_past_131_are_not_tracked() {
        let mut p = Pipeline::new();
        for port in [0, 3, 99, 132, 200] {
            p.stream(port, &[1, 2, 2, 3]);
        }
        assert!(p.state.counters[0].data.iter().all(|&n| n == 0));
        assert!(p.state.registers[0].data.iter().all(|&n| n == 0));
    }

    #[test]
    fn metadata_left_on_an_untracked_packet_counts_nothing() {
        let mut p = Pipeline::new();
        let mut packet = Packet::new(PacketId::new(0), std::time::Duration::ZERO, SIZE);
        packet.ingress_port = Some(PortId::new(2));
        packet.seq = Some(9);
        for key in [1, 2] {
            packet.metadata.insert(MetaKey::new(key), 1);
        }
        p.run(packet);
        assert!(p.state.counters[0].data.iter().all(|&n| n == 0));
    }

    #[test]
    fn reports_are_punted_and_nothing_else_is() {
        let mut p = Pipeline::new();
        let mut report = Packet::new(PacketId::new(0), std::time::Duration::ZERO, 60);
        report.ip_proto = PROTO_REPORT;
        report.ingress_port = Some(PortId::new(1));
        assert_eq!(p.run(report), Some(PuntReason::Custom(PUNT_REPORT)));
        assert_eq!(p.data(VAULT_PORT, 1, SIZE), None);
        assert_eq!(p.data(VAULT_PORT, 1, SIZE), None);
    }

    #[test]
    fn every_branch_lands_forward_inside_its_stage_and_each_stage_ends_in_noop() {
        let program = text::parse_tiny_program(PROGRAM).unwrap();
        for stage in &program.stages {
            let last = stage.instrs.len() as u32 - 1;
            assert!(matches!(stage.instrs[last as usize], wire::InstrW::Noop));
            for (at, instr) in stage.instrs.iter().enumerate() {
                if let wire::InstrW::BranchIf { target, .. } = instr {
                    assert!(*target > at as u32 && *target <= last, "branch at {at} to {target}");
                }
            }
        }
    }
}
