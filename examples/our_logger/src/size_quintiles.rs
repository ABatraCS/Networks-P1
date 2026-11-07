//! Up to four stratified priority samples per ingress customer and five-second window.
//! Sampled quartiles use fixed logarithmic bytes (16 steps per doubling).
use super::*;
pub const ENABLED: bool = cfg!(all(feature = "routes", feature = "ttl"));
pub fn samples(blocks: u32) -> u32 {
    if blocks <= 40 { 4 } else if blocks <= 56 { 2 } else { 1 }
}
pub const WINDOW_META: u32 = 20;
pub const INDEX_META: u32 = 21;
pub const DELTA_META: u32 = 22;
pub const SKIP_META: u32 = 24;
pub const SIZE_META: u32 = 25;
pub const WINDOW_S: u64 = 5;
pub const SEEN_SLOTS: u32 = (SEEN_MASK + 1) / 2;
// Increasing epochs outrank all priorities from an earlier window.
pub fn epoch_base(now_ns: u64) -> u64 {
    (now_ns / (WINDOW_S * SECOND_NS) + 1) * 65536
}

pub fn sampling_stage(blocks: u32, _switch: u32) -> String {
    let samples = samples(blocks);
    let rng = SEEN_SLOTS + blocks * samples * 2;
    let scale = "add r7, r7, r7\n".repeat(samples.ilog2() as usize);
    low_ttl::stage(&format!("
        const r0, 0
        const r1, 1
        loadm r2, m{M_EDGE}
        eq r2, r2, r0
        bif r2 -> @end
        loadm r2, m{M_ACK}
        bif r2 -> @end
        load r3, ip_src
        load r4, ip_dst
        const r5, {PAIR_MIX}
        xor r4, r4, r5
        add r4, r3, r4
        const r5, {seen_mask}
        and r8, r4, r5
        const r5, {SEEN_SLOTS}
        and r5, r4, r5
        lt r5, r0, r5
        add r5, r5, r1
        rread a{R_SEEN}[r8] -> r6
        and r7, r6, r5
        bif r7 -> @sample
        or r6, r6, r5
        rwrite a{R_SEEN}[r8], r6
        storem m{M_NEW}, r1
        sample:
        loadm r5, m{SKIP_META}
        bif r5 -> @end
        loadm r3, m{SIZE_META}
        const r4, 65535
        const r5, {rng}
        rread a{R_SEEN}[r5] -> r6
        const r7, 32768
        lt r7, r6, r7
        add r6, r6, r6
        and r6, r6, r4
        bif r7 -> @feedback
        bif r1 -> @random_done
        feedback:
        const r7, 4107
        xor r6, r6, r7
        random_done:
        rwrite a{R_SEEN}[r5], r6
        loadm r7, m{M_CUSTOMER}
        {scale}
        const r8, {bucket_mask}
        and r8, r6, r8
        add r7, r7, r8
        storem m{INDEX_META}, r7
        add r8, r7, r7
        const r9, {base}
        add r8, r8, r9
        loadm r9, m{WINDOW_META}
        add r6, r6, r9
        rread a{R_SEEN}[r8] -> r10
        lt r11, r10, r6
        eq r11, r11, r0
        bif r11 -> @end
        accept:
        rwrite a{R_SEEN}[r8], r6
        add r8, r8, r1
        rread a{R_SEEN}[r8] -> r10
        add r3, r3, r9
        rwrite a{R_SEEN}[r8], r3
        sub r3, r3, r10
        storem m{DELTA_META}, r3
        end:
        noop
    ", base = SEEN_SLOTS, bucket_mask = samples - 1, seen_mask = SEEN_SLOTS - 1))
}

#[cfg(test)]
pub fn quintiles(values: &mut [u16]) -> [u16; 5] {
    assert!(!values.is_empty());
    values.sort_unstable();
    std::array::from_fn(|i| values[((i + 1) * values.len()).div_ceil(5) - 1])
}

/// First integer byte size whose rounded logarithmic step requires overflow.
pub const LOG_SIZE_OVERFLOW_BYTES: u32 = 58_810;
pub fn encode_log_size(bytes: u16) -> u8 {
    if bytes == 0 { return 0; }
    let step = (16.0 * (bytes as f64).log2()).round() as u32;
    if step >= 254 { 255 } else { (step + 1) as u8 }
}
/// Approximate bytes; None is an explicit overflow, never a finite size.
pub fn decode_log_size(code: u8) -> Option<f64> {
    match code { 0 => Some(0.0), 255 => None, _ => Some(2.0f64.powf((code as f64 - 1.0) / 16.0)) }
}
pub fn quartiles(values: &mut [u16]) -> [u8; 3] {
    assert!(!values.is_empty());
    values.sort_unstable();
    std::array::from_fn(|i| encode_log_size(values[((i + 1) * values.len()).div_ceil(4) - 1]))
}

pub fn rows(counters: &[u64], base: u64, blocks: u32) -> Vec<SizeQuartile> {
    let samples = samples(blocks);
    (0..blocks).filter_map(|customer| {
        let mut values: Vec<u16> = counters.iter().skip((customer * samples) as usize).take(samples as usize)
            .filter(|&&v| v >= base && v < base + 65536).map(|&v| (v - base) as u16).collect();
        if values.is_empty() { return None; }
        Some(SizeQuartile { customer: customer as u8, samples: values.len() as u8, codes: quartiles(&mut values) })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use competitive_net_sim::{tinyvm as vm, Packet, PacketId, PacketField, MetaKey, RegisterArray, RegisterArrayId, TinyVmState, TinyProgram};

    #[test]
    fn nearest_rank_quintiles_keep_byte_resolution() {
        assert_eq!(quintiles(&mut [1501]), [1501; 5]);
        assert_eq!(quintiles(&mut [1501, 63, 1000, 64, 255]), [63, 64, 255, 1000, 1501]);
        assert_eq!(quintiles(&mut [8, 7, 6, 5, 4, 3, 2, 1]), [2, 4, 5, 7, 8]);
    }

    struct Sampler {
        stage: competitive_net_sim::StageProgram,
        state: TinyVmState,
        counters: Vec<u64>,
        blocks: u32,
    }
    impl Sampler {
        fn new(blocks: u32) -> Self {
            let stage = low_ttl::tests::decode_stage(&sampling_stage(blocks, 3));
            let mut state = TinyVmState::default();
            state.registers.push(RegisterArray::new(RegisterArrayId::new(R_SEEN),
                (SEEN_SLOTS + blocks * samples(blocks) * 2 + 1) as usize));
            vm::validate(&TinyProgram { stages: vec![stage.clone()] }, &state, &vm::ValidatorLimits::default()).unwrap();
            Self { stage, state, counters: vec![0; (blocks * samples(blocks)) as usize], blocks }
        }
        fn packet(&mut self, sec: u64, customer: u8, size: u64, edge: bool, ack: bool) -> bool {
            let mut packet = Packet::new(PacketId::new(0), std::time::Duration::ZERO, size);
            packet.write_field(PacketField::IpSrc, 0x0a000001 + customer as u64 * 2048);
            packet.write_field(PacketField::IpDst, 0x0a000101);
            for (key, value) in [(M_EDGE, edge as u64), (M_ACK, ack as u64),
                (M_CUSTOMER, customer as u64), (SKIP_META, 0), (SIZE_META, size.min(65535)), (WINDOW_META, epoch_base(sec * SECOND_NS))] {
                packet.metadata.insert(MetaKey::new(key), value);
            }
            assert_eq!(vm::run_stage(&self.stage, &mut packet, &mut self.state, &mut vm::PipelineResult::default()), vm::StageDecision::Continue);
            // The following C_BYTES stage applies precisely these two metadata fields.
            let index = packet.metadata.get(&MetaKey::new(INDEX_META)).copied().unwrap_or(0) as usize;
            let delta = packet.metadata.get(&MetaKey::new(DELTA_META)).copied().unwrap_or(0);
            self.counters[index] = self.counters[index].wrapping_add(delta);
            packet.metadata.get(&MetaKey::new(M_NEW)).copied().unwrap_or(0) != 0
        }
        fn rows(&self, sec: u64) -> Vec<SizeQuartile> { rows(&self.counters, epoch_base(sec * SECOND_NS), self.blocks) }
    }

    #[test]
    fn actual_dataplane_samples_per_customer_and_discards_stale_windows() {
        for blocks in [4, 54, 64] {
            let mut s = Sampler::new(blocks);
            for i in 0..2000 {
                s.packet(0, 1, if i % 2 == 0 { 63 } else { 1501 }, true, false);
                s.packet(0, 2, 900, true, false);
            }
            let rows = s.rows(0);
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].samples, samples(blocks) as u8);
            assert!(rows[0].codes.iter().all(|&n| n == encode_log_size(63) || n == encode_log_size(1501)));
            assert_eq!(rows[1].codes, [encode_log_size(900); 3]);
            assert!(s.rows(5).is_empty(), "a quiet window must not reuse old samples");
            s.packet(5, 1, 1001, true, false);
            assert_eq!(s.rows(5), vec![SizeQuartile { customer: 1, samples: 1, codes: [encode_log_size(1001); 3] }]);
        }
    }

    #[test]
    fn transit_and_acks_are_excluded_and_large_sizes_report_overflow() {
        let mut s = Sampler::new(3);
        s.packet(0, 1, 1500, false, false);
        s.packet(0, 1, 40, true, true);
        assert!(s.rows(0).is_empty());
        s.packet(0, 1, u64::MAX, true, false);
        assert_eq!(s.rows(0)[0].codes, [255; 3]);
        s.packet(0, 0, 0, true, false);
        assert_eq!(s.rows(0)[0].codes, [0; 3]);
    }

    #[test]
    fn bit_packing_preserves_both_connection_hash_entries_per_register() {
        let mut s = Sampler::new(4);
        assert!(s.packet(0, 1, 1000, true, false));
        assert!(s.packet(0, 2, 1000, true, false));
        assert!(!s.packet(0, 1, 1000, true, false));
        assert!(!s.packet(0, 2, 1000, true, false));
    }

    #[test]
    fn record_roundtrip_and_truncated_input() {
        let record = Record::SizeQuintiles { switch: 4, start_s: 5, end_s: 10,
            rows: vec![SizeQuintile { customer: 255, samples: 8, bytes: [0, 255, 256, 1501, 65535] }] };
        let encoded = record.encode();
        assert_eq!(encoded.len(), 16);
        assert_eq!(Record::decode(&encoded), vec![record]);
        for cut in 0..encoded.len() { assert_eq!(Record::decode_with_consumed(&encoded[..cut]), (vec![], 0)); }
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    #[test]
    #[cfg(not(feature = "run3"))]
    fn windows_emit_once_with_explicit_partial_final_interval() {
        if !ENABLED { return; }
        let contract = vec![Customer { prefix_addr: 0x0a000000, prefix_len: 24, cca: wire::CcaW::Withheld, ask_bps: None }];
        let mut logger = OurLogger::new(LOGGER, vec![], &contract).0;
        let mut bytes = vec![0; logger.byte_slots() as usize];
        let offset = (logger.slots() + logger.blocks + samples(logger.blocks)) as usize;
        let mut emit = |time: u64, start: u64, sizes: &[u16]| {
            bytes.fill(0);
            for (i, &size) in sizes.iter().enumerate() { bytes[offset + i] = epoch_base(start * SECOND_NS) + size as u64; }
            logger.on_timer(TimerEvent { now_ns: time * SECOND_NS, port_drops: vec![],
                counters: vec![CounterSnapshot { id: wire::CounterArrayIdW(C_BYTES), values: bytes.clone() }] })
                .iter().flat_map(|a| if let Action::LogWrite { bytes } = a { Record::decode(bytes) } else { vec![] })
                .filter(|r| matches!(r, Record::SizeQuartiles { .. })).collect::<Vec<_>>()
        };
        assert!(emit(4, 0, &[63, 1501]).is_empty());
        let record = emit(5, 0, &[63, 1501]);
        assert!(matches!(&record[..], [Record::SizeQuartiles { window: 0, rows, .. }] if rows[0].samples == 2));
        assert!(emit(5, 0, &[63, 1501]).is_empty());
        assert!(emit(10, 0, &[63, 1501]).is_empty(), "old samples cannot leak into a quiet window");
        for sec in [15, 20, 25, 30, 35] { assert!(emit(sec, 0, &[]).is_empty()); }
        let record = emit(39, 35, &[1001]);
        assert!(matches!(&record[..], [Record::SizeQuartiles { window: 7, rows, .. }] if rows[0].codes == [encode_log_size(1001); 3]));
        assert!(emit(39, 35, &[1001]).is_empty());
    }
}

#[cfg(test)]
mod compact_window_tests {
    use super::*;
    #[test]
    fn compact_windows_preserve_bounds_and_other_intervals_use_long_format() {
        for (start_s, end_s) in [(0, 5), (5, 10), (10, 15), (15, 20), (20, 25), (25, 30), (30, 35), (35, 39), (35, 40), (1, 4)] {
            let record = Record::SizeQuintiles { switch: 7, start_s, end_s, rows: vec![] };
            let bytes = record.encode();
            let short = start_s % 5 == 0 && (end_s <= 35 || end_s == 39);
            assert_eq!(bytes.len(), if short { 4 } else { 7 });
            assert_eq!(Record::decode(&bytes), vec![record]);
            for cut in 0..bytes.len() { assert_eq!(Record::decode_with_consumed(&bytes[..cut]), (vec![], 0)); }
        }
        assert!(Record::decode(&[TAG_SIZE_QUINTILES_WINDOW, 7, 8, 0]).is_empty());
        assert_eq!(Record::decode(&[TAG_SIZE_QUINTILES, 7, 0, 0, 5, 0, 0]),
            vec![Record::SizeQuintiles { switch: 7, start_s: 0, end_s: 5, rows: vec![] }]);
    }
}

#[cfg(test)]
mod log_quartile_tests {
    use super::*;
    #[test]
    fn logarithmic_codes_are_monotonic_and_bounded_for_every_u16_size() {
        assert_eq!(encode_log_size(0), 0);
        assert_eq!(decode_log_size(0), Some(0.0));
        assert_eq!(decode_log_size(255), None);
        let mut previous = 0;
        for bytes in 1..=u16::MAX {
            let code = encode_log_size(bytes);
            assert!(code >= previous);
            previous = code;
            if let Some(decoded) = decode_log_size(code) {
                assert!(bytes < LOG_SIZE_OVERFLOW_BYTES as u16);
                assert!((decoded / bytes as f64 - 1.0).abs() < 0.022, "{bytes} -> {code} -> {decoded}");
            } else {
                assert!(bytes >= LOG_SIZE_OVERFLOW_BYTES as u16);
            }
        }
        for exponent in 0..=15 {
            let bytes = 1u16 << exponent;
            assert_eq!(encode_log_size(bytes), 1 + 16 * exponent);
            assert_eq!(decode_log_size(encode_log_size(bytes)), Some(bytes as f64));
        }
    }
    #[test]
    fn quartiles_use_nearest_rank_and_preserve_small_sample_counts() {
        assert_eq!(quartiles(&mut [1501]), [encode_log_size(1501); 3]);
        assert_eq!(quartiles(&mut [1501, 63, 1000, 64, 255]), [64, 255, 1000].map(encode_log_size));
        assert_eq!(quartiles(&mut [8, 7, 6, 5, 4, 3, 2, 1]), [2, 4, 6].map(encode_log_size));
    }
    #[test]
    fn rows_are_fixed_five_bytes_with_explicit_zero_and_overflow() {
        let record = Record::SizeQuartiles { switch: 7, window: 7,
            rows: vec![SizeQuartile { customer: 255, samples: 2, codes: [0, 161, 255] }] };
        let encoded = record.encode();
        assert_eq!(encoded, [TAG_SIZE_QUARTILES_LOG, 7, 7, 1, 255, 2, 0, 161, 255]);
        assert_eq!(Record::decode(&encoded), vec![record.clone()]);
        for cut in 0..encoded.len() { assert_eq!(Record::decode_with_consumed(&encoded[..cut]), (vec![], 0)); }
        let mut logger = OurLogger::new(LOGGER, vec![], &[]).0;
        let mut out = vec![];
        logger.write(&record, &mut out);
        assert!(matches!(&out[..], [Action::LogWrite { bytes }] if *bytes == encoded));
        assert!(Record::decode(&[TAG_SIZE_QUARTILES_LOG, 7, 8, 0]).is_empty());
    }
}
