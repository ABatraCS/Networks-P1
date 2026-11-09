//! The data plane at S3: count TCP data packets and bytes in from host
//! ports per source IP, in a 64-bucket, 5-way table that never evicts.

/// `a1`: the key (source IP + 1, 0 = empty) held in each slot.
pub const KEYS_REGISTER: u32 = 1;
/// `c1`: each slot's key, readable from the controller; `c2`: its packets.
pub const KEYS_COUNTER: u32 = 1;
pub const COUNTS_COUNTER: u32 = 2;
/// `c3`: per bucket, packets from a sixth source that found no slot.
pub const OVERFLOW_COUNTER: u32 = 3;
/// `c4`: each slot's bytes, for the anchor's mean packet size.
pub const BYTES_COUNTER: u32 = 4;
pub const BUCKETS: usize = 64;
pub const WAYS: usize = 5;
pub const SLOTS: usize = BUCKETS * WAYS;

/// Stage 1 marks `m1` on TCP data (kind 0, ip_proto 6) from a host port (>= 100).
const FILTER: &str = "
    const r0, 1
    const r1, 0
    load r2, kind
    eq r3, r2, r1
    bif r3 -> @proto
    bif r0 -> @end
    proto:
    load r2, ip_proto
    const r3, 6
    eq r4, r2, r3
    bif r4 -> @host
    bif r0 -> @end
    host:
    load r2, ingress_port
    const r3, 100
    lt r4, r2, r3
    bif r4 -> @end
    storem m1, r0
    end:
    noop
";

/// Stage 2 finds or claims the source's slot in bucket `(ip + 1) & 63`,
/// probing slot, slot + 64, ... for `WAYS` ways, and counts the packet and its bytes.
fn table() -> String {
    let probe = "
        rread a1[r6] -> r7
        eq r8, r7, r1
        bif r8 -> @new
        eq r8, r7, r3
        bif r8 -> @count
    ";
    let probes = vec![probe; WAYS].join("add r6, r6, r9\n");
    format!(
        "
        loadm r0, m1
        const r1, 0
        eq r2, r0, r1
        bif r2 -> @end
        load r3, ip_src
        load r11, size
        const r4, 1
        add r3, r3, r4
        const r5, 63
        and r6, r3, r5
        const r9, 64
        {probes}
        and r10, r6, r5
        counter c3[r10], r4
        bif r4 -> @end
        new:
        rwrite a1[r6], r3
        counter c1[r6], r3
        count:
        counter c2[r6], r4
        counter c4[r6], r11
        end:
        noop
        "
    )
}

/// One stage's text with `-> @label` resolved to instruction numbers.
fn stage(body: &str) -> String {
    let lines: Vec<&str> = body.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let labels: std::collections::HashMap<&str, usize> = lines
        .iter()
        .scan(0, |at, line| match line.strip_suffix(':') {
            Some(label) => Some(Some((label, *at))),
            None => {
                *at += 1;
                Some(None)
            }
        })
        .flatten()
        .collect();
    let code: Vec<String> = lines
        .iter()
        .filter(|line| !line.ends_with(':'))
        .map(|line| match line.split_once("-> @") {
            Some((head, label)) => format!("{head}-> {}", labels[label]),
            None => line.to_string(),
        })
        .collect();
    // mem counts instructions in the text: 10 in the table stage, at most 9 on one path.
    format!("stage alu=64 mem=10\n{}\n", code.join("\n"))
}

/// The assembled program text.
pub fn program() -> String {
    stage(FILTER) + &stage(&table())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire_to_vm;
    use competitive_net_sim::{
        CounterArray, CounterArrayId, IpAddr, Packet, PacketId, PacketKind, PortId, RegisterArray, RegisterArrayId,
        StageProgram, TinyProgram, TinyVmState, tinyvm as vm,
    };
    use switch_program_sdk::text;

    const NETFLIX_LIVE: u32 = 0x0a11_48c8;
    const TCP: u8 = 6;
    const UDP: u8 = 17;

    struct Pipeline {
        stages: Vec<StageProgram>,
        state: TinyVmState,
    }

    impl Pipeline {
        fn new() -> Self {
            let program = text::parse_tiny_program(&program()).expect("program assembles");
            let stages: Vec<StageProgram> = program.stages.iter().map(wire_to_vm::stage).collect();
            let mut state = TinyVmState::default();
            state.registers.push(RegisterArray::new(RegisterArrayId::new(KEYS_REGISTER), SLOTS));
            state.counters.push(CounterArray::new(CounterArrayId::new(KEYS_COUNTER), SLOTS));
            state.counters.push(CounterArray::new(CounterArrayId::new(COUNTS_COUNTER), SLOTS));
            state.counters.push(CounterArray::new(CounterArrayId::new(OVERFLOW_COUNTER), BUCKETS));
            state.counters.push(CounterArray::new(CounterArrayId::new(BYTES_COUNTER), SLOTS));
            // The server took one stage with several arrays in claims 14, 16 and 19; the kit's default allows one.
            let limits = vm::ValidatorLimits { max_memory_resources_per_stage: 5, ..Default::default() };
            vm::validate(&TinyProgram { stages: stages.clone() }, &state, &limits).expect("program validates");
            Self { stages, state }
        }

        fn send(&mut self, ip: u32, port: u16, proto: u8, kind: PacketKind) {
            self.send_sized(ip, port, proto, kind, 1000);
        }

        fn send_sized(&mut self, ip: u32, port: u16, proto: u8, kind: PacketKind, size: u64) {
            let mut packet = Packet::new(PacketId::new(0), std::time::Duration::ZERO, size);
            packet.ip_src = IpAddr(ip);
            packet.ingress_port = Some(PortId::new(port));
            packet.ip_proto = proto;
            packet.kind = kind;
            for stage in &self.stages {
                vm::run_stage(stage, &mut packet, &mut self.state, &mut vm::PipelineResult::default());
            }
        }

        fn tcp(&mut self, ip: u32, packets: usize) {
            (0..packets).for_each(|_| self.send(ip, 104, TCP, PacketKind::Data));
        }

        /// Packets counted for `ip`, wherever its slot is.
        fn counted(&self, ip: u32) -> u64 {
            let keys = &self.state.counters[0].data;
            let slot = keys.iter().position(|&key| key == ip as u64 + 1);
            slot.map_or(0, |slot| self.state.counters[1].data[slot])
        }

        /// Bytes counted for `ip`, wherever its slot is.
        fn bytes(&self, ip: u32) -> u64 {
            let keys = &self.state.counters[0].data;
            let slot = keys.iter().position(|&key| key == ip as u64 + 1);
            slot.map_or(0, |slot| self.state.counters[3].data[slot])
        }

        fn overflow(&self) -> u64 {
            self.state.counters[2].data.iter().sum()
        }
    }

    #[test]
    fn tcp_data_from_a_host_port_is_counted_per_source() {
        let mut p = Pipeline::new();
        p.tcp(NETFLIX_LIVE, 3);
        p.tcp(NETFLIX_LIVE - 1, 2);
        p.send(NETFLIX_LIVE, 131, TCP, PacketKind::Data);
        assert_eq!((p.counted(NETFLIX_LIVE), p.counted(NETFLIX_LIVE - 1)), (4, 2));
    }

    #[test]
    fn tcp_data_bytes_are_counted_per_source() {
        let mut p = Pipeline::new();
        (0..3).for_each(|_| p.send_sized(NETFLIX_LIVE, 104, TCP, PacketKind::Data, 988));
        p.send_sized(NETFLIX_LIVE - 1, 105, TCP, PacketKind::Data, 500);
        p.send_sized(NETFLIX_LIVE - 1, 105, TCP, PacketKind::Ack, 64);
        assert_eq!((p.bytes(NETFLIX_LIVE), p.bytes(NETFLIX_LIVE - 1)), (3 * 988, 500));
    }

    #[test]
    fn an_overflowing_source_adds_no_bytes() {
        let mut p = Pipeline::new();
        let same_bucket: Vec<u32> = (0..6).map(|k| NETFLIX_LIVE + 64 * k).collect();
        same_bucket.iter().for_each(|&ip| p.send_sized(ip, 104, TCP, PacketKind::Data, 700));
        assert_eq!(p.state.counters[3].data.iter().sum::<u64>(), WAYS as u64 * 700);
    }

    #[test]
    fn udp_acks_and_switch_ports_are_not_counted() {
        let mut p = Pipeline::new();
        p.send(NETFLIX_LIVE, 104, UDP, PacketKind::Data);
        p.send(NETFLIX_LIVE, 104, TCP, PacketKind::Ack);
        for port in [0, 3, 99] {
            p.send(NETFLIX_LIVE, port, TCP, PacketKind::Data);
        }
        assert!(p.state.counters.iter().all(|c| c.data.iter().all(|&n| n == 0)));
        assert!(p.state.registers[0].data.iter().all(|&n| n == 0));
    }

    #[test]
    fn five_sources_share_a_bucket_and_a_sixth_overflows() {
        let mut p = Pipeline::new();
        let same_bucket: Vec<u32> = (0..6).map(|k| NETFLIX_LIVE + 64 * k).collect();
        same_bucket.iter().for_each(|&ip| p.tcp(ip, 2));
        assert!(same_bucket[..WAYS].iter().all(|&ip| p.counted(ip) == 2));
        assert_eq!((p.counted(same_bucket[WAYS]), p.overflow()), (0, 2));
    }

    #[test]
    fn source_zero_is_a_key_like_any_other() {
        let mut p = Pipeline::new();
        p.tcp(0, 3);
        assert_eq!(p.counted(0), 3);
    }
}
