//! Ten-second, network-wide top-five summaries. Only local top fives travel;
//! the logger ranks exact scores before writing logarithmic rows once at 39.8 s.
use super::*;
pub const ENABLED: bool = cfg!(all(feature = "routes", feature = "links", feature = "ttl"));
pub const TOP: usize = 5;
pub const WINDOW_S: u64 = 10;
const WINDOW_BINS: u64 = WINDOW_S * 10;
const WINDOWS: u8 = 4;
const FINAL_BINS: u8 = 90;
/// Leave one final timer after selection; remote candidates have 800 ms to arrive.
pub const FINALIZE_NS: u64 = RUN_NS - 2 * TICK_NS;
pub const LOG_BUDGET: usize = WINDOWS as usize * (14 + TOP * (9 + 14));
pub const LINK_COUNTERS: u32 = 3 * LINK_SLOTS;
const INCOMPLETE: u8 = 1;
const PARTIAL: u8 = 2;

// Eight steps per doubling: 1..254 cover integers through ~3.3 billion.
// Bucket bounds are authoritative; integer boundaries avoid floating point
// disagreement in the encoder and printer. 0 is exact zero, 255 overflow.
pub fn lower(code: u8) -> u64 {
    if code == 0 {
        return 0;
    }
    (2f64.powf((code as f64 - 1.0) / 8.0).ceil()) as u64
}
pub fn encode_count(n: u64) -> u8 {
    if n == 0 {
        return 0;
    }
    let mut lo = 1u16;
    let mut hi = 255u16;
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if lower(mid as u8) <= n {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo as u8
}
pub fn range(code: u8) -> String {
    match code {
        0 => "0".into(),
        255 => format!(">={}", lower(255)),
        c => {
            let (a, b) = (lower(c), lower(c + 1) - 1);
            if a == b {
                a.to_string()
            } else {
                format!("{a}..{b}")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub switch: u8,
    /// Customer ID or outgoing port.
    pub id: u16,
    /// Total packets/bytes, peak packets/bytes, peak bins, active bins.
    pub traffic: [u8; 7],
    /// Total drops, peak drops, peak bin, active drop bins (links only).
    pub drops: [u8; 4],
    /// Exact peak bytes (customer) or total drops (link), network only.
    pub score: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub candidates: bool,
    pub links: bool,
    pub switch: u8,
    pub window: u8,
    pub bins: u8,
    pub flags: u8,
    /// Distinct contributing switches; does not assert complete network coverage.
    pub sources: u8,
    pub rows: Vec<Row>,
}
impl Report {
    pub fn encode(&self) -> Vec<u8> {
        let tag = 33 + u8::from(self.links) + 2 * u8::from(!self.candidates);
        let mut b = vec![
            tag,
            self.switch,
            self.window,
            self.bins,
            self.flags,
            self.sources,
            self.rows.len() as u8,
        ];
        for r in &self.rows {
            b.push(r.switch);
            b.push(r.id as u8);
            if self.links {
                b.push((r.id >> 8) as u8);
            }
            b.extend(r.traffic);
            if self.links {
                b.extend(r.drops);
            }
            if self.candidates {
                b.extend(r.score.to_le_bytes());
            }
        }
        b
    }
    pub(super) fn read(tag: u8, r: &mut Reader<'_>) -> Option<Self> {
        let mut out = Self {
            candidates: tag < 35,
            links: (tag - 33) % 2 == 1,
            switch: r.u8()?,
            window: r.u8()?,
            bins: r.u8()?,
            flags: r.u8()?,
            sources: r.u8()?,
            rows: vec![],
        };
        let count = r.u8()?;
        if count as usize > TOP || out.window >= WINDOWS || out.bins as u64 > WINDOW_BINS {
            return None;
        }
        for _ in 0..count {
            out.rows.push(Row {
                switch: r.u8()?,
                id: if out.links { r.u16()? } else { r.u8()? as u16 },
                traffic: r.take()?,
                drops: if out.links { r.take()? } else { [0; 4] },
                score: if out.candidates {
                    u64::from_le_bytes(r.take()?)
                } else {
                    0
                },
            });
        }
        Some(out)
    }
}
fn select(rows: &mut Vec<Row>) {
    rows.sort_by_key(|r| (std::cmp::Reverse(r.score), r.switch, r.id));
    rows.truncate(TOP);
}
#[derive(Default, Clone)]
struct Stats {
    packets: u64,
    bytes: u64,
    peak_packets: u64,
    peak_bytes: u64,
    packet_bin: u8,
    byte_bin: u8,
    active: u8,
    drops: u64,
    peak_drops: u64,
    drop_bin: u8,
    drop_active: u8,
}
impl Stats {
    fn add(&mut self, bin: u8, p: u64, b: u64, d: u64) {
        self.packets += p;
        self.bytes += b;
        self.drops += d;
        if p > self.peak_packets {
            self.peak_packets = p;
            self.packet_bin = bin;
        }
        if b > self.peak_bytes {
            self.peak_bytes = b;
            self.byte_bin = bin;
        }
        if d > self.peak_drops {
            self.peak_drops = d;
            self.drop_bin = bin;
        }
        self.active += u8::from(p > 0);
        self.drop_active += u8::from(d > 0);
    }
    fn row(&self, switch: u8, id: u16, links: bool) -> Row {
        Row {
            switch,
            id,
            traffic: [
                encode_count(self.packets),
                encode_count(self.bytes),
                encode_count(self.peak_packets),
                encode_count(self.peak_bytes),
                if self.peak_packets > 0 {
                    self.packet_bin
                } else {
                    255
                },
                if self.peak_bytes > 0 {
                    self.byte_bin
                } else {
                    255
                },
                self.active,
            ],
            drops: [
                encode_count(self.drops),
                encode_count(self.peak_drops),
                if self.drops > 0 { self.drop_bin } else { 255 },
                self.drop_active,
            ],
            score: if links { self.drops } else { self.peak_bytes },
        }
    }
}
#[derive(Default)]
pub struct State {
    last_tick: u64,
    window: u8,
    flags: u8,
    done: bool,
    previous: BTreeMap<(u32, usize), u64>,
    customers: BTreeMap<u16, Stats>,
    links: BTreeMap<u16, Stats>,
}
impl State {
    fn delta(&mut self, id: u32, slot: usize, counters: &[CounterSnapshot]) -> Option<u64> {
        let value = *counters.iter().find(|c| c.id.0 == id)?.values.get(slot)?;
        let old = self.previous.insert((id, slot), value).unwrap_or(0);
        value.checked_sub(old)
    }
    fn emit(&mut self, switch: u8, bins: u8) -> Vec<Record> {
        let mut out = vec![];
        for links in [false, true] {
            let stats = if links { &self.links } else { &self.customers };
            let mut rows: Vec<_> = stats
                .iter()
                .filter(|(_, s)| if links { s.drops > 0 } else { s.bytes > 0 })
                .map(|(&id, s)| s.row(switch, id, links))
                .collect();
            select(&mut rows);
            out.push(Record::Bursts(Report {
                candidates: true,
                links,
                switch,
                window: self.window,
                bins,
                flags: self.flags
                    | if (bins as u64) < WINDOW_BINS {
                        PARTIAL
                    } else {
                        0
                    },
                sources: 1,
                rows,
            }));
        }
        self.customers.clear();
        self.links.clear();
        self.flags = 0;
        self.window += 1;
        out
    }
    pub fn tick(
        &mut self,
        switch: u8,
        packet_base: usize,
        base: usize,
        blocks: usize,
        ev: &TimerEvent,
    ) -> Vec<Record> {
        let tick = ev.now_ns / TICK_NS;
        if self.done || tick == self.last_tick {
            return vec![];
        }
        let mut out = vec![];
        if tick > 390 {
            // A delayed final callback cannot recover the 39-second boundary.
            // Flush only already observed bins; never include post-cutoff traffic.
            while self.window < WINDOWS - 1 {
                self.flags |= INCOMPLETE;
                out.extend(self.emit(switch, WINDOW_BINS as u8));
            }
            self.flags |= INCOMPLETE;
            out.extend(self.emit(switch, FINAL_BINS));
            self.done = true;
            return out;
        }
        let target = ((tick.saturating_sub(1)) / WINDOW_BINS).min((WINDOWS - 1) as u64) as u8;
        // Never label a multi-bin delta as a 100 ms peak. Missing windows
        // remain explicitly incomplete, with no fabricated counts.
        let contiguous = tick == self.last_tick + 1;
        while self.window < target {
            self.flags |= INCOMPLETE;
            out.extend(self.emit(switch, WINDOW_BINS as u8));
        }
        if !contiguous {
            self.flags |= INCOMPLETE;
        }
        let bin = ((tick - 1) % WINDOW_BINS) as u8;
        for id in 0..blocks {
            let p = self.delta(C_PKTS, packet_base + id, &ev.counters);
            let b = self.delta(C_BYTES, base + id, &ev.counters);
            if let (Some(p), Some(b)) = (p, b) {
                if contiguous {
                    self.customers
                        .entry(id as u16)
                        .or_default()
                        .add(bin, p, b, 0);
                }
            } else {
                self.flags |= INCOMPLETE;
            }
        }
        for port in 0..LINK_SLOTS as u16 {
            let slot = LINK_SLOTS as usize + 2 * port as usize;
            let p = self.delta(C_LINK, slot, &ev.counters);
            let b = self.delta(C_LINK, slot + 1, &ev.counters);
            let d = ev
                .port_drops
                .iter()
                .filter(|d| d.port == port)
                .map(|d| {
                    (d.dropped as u64).saturating_sub(d.queues.get(1).copied().unwrap_or(0) as u64)
                })
                .sum();
            if let (Some(p), Some(b)) = (p, b) {
                if contiguous {
                    self.links.entry(port).or_default().add(bin, p, b, d);
                }
            } else {
                self.flags |= INCOMPLETE;
            }
        }
        self.last_tick = tick;
        if tick >= 390 {
            self.done = true;
            out.extend(self.emit(switch, FINAL_BINS));
        } else if tick % WINDOW_BINS == 0 {
            out.extend(self.emit(switch, WINDOW_BINS as u8));
        }
        out
    }
}
#[derive(Default)]
pub struct Collector {
    reports: BTreeMap<(u8, bool, u8), Report>,
    pub finished: bool,
}
impl Collector {
    pub fn accept(&mut self, r: Report) {
        if !self.finished && r.candidates && r.window < WINDOWS {
            self.reports
                .entry((r.window, r.links, r.switch))
                .or_insert(r);
        }
    }
    pub fn finish(&mut self) -> Vec<Report> {
        if self.finished {
            return vec![];
        }
        self.finished = true;
        let mut grouped: BTreeMap<(u8, bool), Report> = BTreeMap::new();
        for ((window, links, _), r) in std::mem::take(&mut self.reports) {
            let g = grouped.entry((window, links)).or_insert(Report {
                candidates: false,
                links,
                switch: 255,
                window,
                bins: r.bins,
                flags: 0,
                sources: 0,
                rows: vec![],
            });
            g.flags |= r.flags;
            g.sources = g.sources.saturating_add(1);
            if g.bins != r.bins {
                g.flags |= INCOMPLETE;
                g.bins = g.bins.min(r.bins);
            }
            g.rows.extend(r.rows);
        }
        grouped
            .into_values()
            .map(|mut g| {
                select(&mut g.rows);
                for r in &mut g.rows {
                    r.score = 0;
                }
                g
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn candidate(switch: u8, links: bool, window: u8, scores: &[u64]) -> Report {
        Report {
            candidates: true,
            links,
            switch,
            window,
            bins: WINDOW_BINS as u8,
            flags: 0,
            sources: 1,
            rows: scores
                .iter()
                .enumerate()
                .map(|(id, &score)| Row {
                    switch,
                    id: id as u16,
                    traffic: [0; 7],
                    drops: [0; 4],
                    score,
                })
                .collect(),
        }
    }
    #[test]
    fn logarithmic_buckets_contain_values_including_small_exact_counts() {
        for n in (0..100_000).chain([1 << 20, 1 << 30, u32::MAX as u64, u64::MAX]) {
            let c = encode_count(n);
            assert!(lower(c) <= n);
            if c < 255 {
                assert!(n < lower(c + 1));
            }
            assert_eq!(c == 0, n == 0);
        }
    }
    #[test]
    fn records_roundtrip_truncation_and_full_run_budget() {
        let mut size = 0;
        for window in 0..WINDOWS {
            for links in [false, true] {
                let mut r = candidate(7, links, window, &[123456; TOP]);
                for candidates in [true, false] {
                    r.candidates = candidates;
                    if !candidates {
                        for row in &mut r.rows {
                            row.score = 0;
                        }
                    }
                    let record = Record::Bursts(r.clone());
                    let bytes = record.encode();
                    assert_eq!(Record::decode(&bytes), vec![record]);
                    for cut in 0..bytes.len() {
                        assert_eq!(Record::decode_with_consumed(&bytes[..cut]), (vec![], 0));
                    }
                    if !candidates {
                        size += bytes.len();
                    }
                }
            }
        }
        assert_eq!(size, LOG_BUDGET);
    }
    #[test]
    fn global_top_five_uses_exact_scores_deduplicates_and_is_order_independent() {
        let reports = (0..15)
            .map(|s| {
                candidate(
                    s,
                    false,
                    0,
                    &(0..TOP as u64)
                        .map(|i| 1000 + s as u64 * 10 + i)
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>();
        let mut a = Collector::default();
        let mut b = Collector::default();
        for r in &reports {
            a.accept(r.clone());
            a.accept(r.clone());
        }
        for r in reports.into_iter().rev() {
            b.accept(r);
        }
        let x = a.finish();
        assert_eq!(x, b.finish());
        assert_eq!(x[0].sources, 15);
        assert_eq!(x[0].rows.len(), TOP);
        assert!(x[0].rows.iter().all(|r| r.switch == 14));
        assert_eq!(x[0].rows[0].id, (TOP - 1) as u16);
        assert!(a.finish().is_empty());
        a.accept(candidate(99, false, 0, &[u64::MAX]));
        assert!(a.finish().is_empty());
    }
    fn event(tick: u64, p: u64, b: u64, d: u32) -> TimerEvent {
        let mut links = vec![0; LINK_COUNTERS as usize];
        links[LINK_SLOTS as usize] = p;
        links[LINK_SLOTS as usize + 1] = b;
        TimerEvent {
            now_ns: tick * TICK_NS,
            counters: vec![
                CounterSnapshot {
                    id: wire::CounterArrayIdW(C_PKTS),
                    values: vec![p],
                },
                CounterSnapshot {
                    id: wire::CounterArrayIdW(C_BYTES),
                    values: vec![b],
                },
                CounterSnapshot {
                    id: wire::CounterArrayIdW(C_LINK),
                    values: links,
                },
            ],
            port_drops: vec![PortDrops {
                port: 0,
                dropped: d + 3,
                policy: 0,
                queues: vec![d, 3],
            }],
        }
    }
    #[test]
    fn bins_peaks_empty_coverage_final_window_and_report_drops() {
        let mut s = State::default();
        let mut reports = vec![];
        let (mut p, mut b) = (0, 0);
        for tick in 1..=400 {
            if tick == 2 {
                p += 20;
                b += 200;
            }
            if tick == 4 {
                p += 2;
                b += 2000;
            }
            reports.extend(s.tick(
                3,
                0,
                0,
                1,
                &event(tick, p, b, if tick == 3 { 7 } else { 0 }),
            ));
        }
        assert_eq!(reports.len(), 2 * WINDOWS as usize);
        let Record::Bursts(c) = &reports[0] else {
            panic!()
        };
        assert_eq!(c.rows.len(), 1);
        assert_eq!(c.rows[0].traffic[4..], [1, 3, 2]);
        assert_eq!(c.rows[0].score, 2000);
        let Record::Bursts(l) = &reports[1] else {
            panic!()
        };
        assert_eq!(l.rows[0].score, 7);
        assert_eq!(l.rows[0].drops[2..], [2, 1]);
        let Record::Bursts(last) = reports.last().unwrap() else {
            panic!()
        };
        assert_eq!(
            (last.window, last.bins, last.flags),
            (WINDOWS - 1, FINAL_BINS, PARTIAL)
        );
        assert!(last.rows.is_empty());
    }
    #[test]
    fn missed_ticks_do_not_fabricate_100ms_peaks() {
        let mut s = State::default();
        s.tick(1, 0, 0, 1, &event(1, 1, 10, 0));
        s.tick(1, 0, 0, 1, &event(99, 10000, 10000, 1000));
        let r = s.tick(1, 0, 0, 1, &event(100, 10001, 10010, 0));
        let Record::Bursts(c) = &r[0] else { panic!() };
        assert_eq!(c.flags, INCOMPLETE);
        assert_eq!(c.rows[0].score, 10);
    }
    #[test]
    #[cfg(not(feature = "run3"))]
    fn actual_pipeline_counts_sources_including_ack_senders_and_offered_transit() {
        if !ENABLED {
            return;
        }
        use competitive_net_sim::{tinyvm as vm, *};
        let contract = vec![
            Customer {
                prefix_addr: 0x0a000000,
                prefix_len: 24,
                cca: wire::CcaW::Withheld,
                ask_bps: None,
            },
            Customer {
                prefix_addr: 0x0a000100,
                prefix_len: 24,
                cca: wire::CcaW::Withheld,
                ask_bps: None,
            },
        ];
        let (logger, setup) = OurLogger::new(3, vec![0, 1, 100], &contract);
        let setup = setup.into_wire();
        let mut state = TinyVmState::default();
        for t in &setup.tables {
            let mut table = MatchActionTable::new(
                TableId::new(t.id.0),
                match t.kind {
                    wire::MatchKindW::Exact => vm::MatchKind::Exact,
                    wire::MatchKindW::Lpm => vm::MatchKind::Lpm,
                },
                t.max_entries as usize,
            );
            for e in &t.initial_entries {
                let wire::TableActionW::SetMeta { key, value } = e.action else {
                    panic!()
                };
                table
                    .install(vm::TableEntry {
                        id: EntryId::new(e.id.0),
                        key: e.key,
                        prefix_len: e.prefix_len,
                        priority: e.priority,
                        action: vm::TableAction::SetMeta {
                            key: MetaKey::new(key.0),
                            value,
                        },
                    })
                    .unwrap();
            }
            state.tables.push(table);
        }
        for r in &setup.registers {
            state.registers.push(RegisterArray::new(
                RegisterArrayId::new(r.id.0),
                r.size as usize,
            ));
        }
        for c in &setup.counters {
            state.counters.push(CounterArray::new(
                CounterArrayId::new(c.id.0),
                c.size as usize,
            ));
        }
        let program = TinyProgram {
            stages: setup
                .program
                .stages
                .iter()
                .map(low_ttl::tests::decode_wire_stage)
                .collect(),
        };
        vm::validate(&program, &state, &vm::ValidatorLimits::default()).unwrap();
        let mut send = |src: u32,
                        dst: u32,
                        ingress: u16,
                        egress: u16,
                        kind: PacketKind,
                        proto: u8,
                        size: u64| {
            let mut p = Packet::new(PacketId::new(0), std::time::Duration::ZERO, size);
            p.write_field(PacketField::IpSrc, src as u64);
            p.write_field(PacketField::IpDst, dst as u64);
            p.kind = kind;
            p.ip_proto = proto;
            p.ip_ttl = 63;
            p.ingress_port = Some(PortId::new(ingress));
            p.harness_egress = Some(PortId::new(egress));
            for stage in &program.stages {
                if vm::run_stage(
                    stage,
                    &mut p,
                    &mut state,
                    &mut vm::PipelineResult::default(),
                ) != vm::StageDecision::Continue
                {
                    break;
                }
            }
        };
        send(0x0a000001, 0x0a000101, 100, 0, PacketKind::Data, 6, 1000);
        send(0x0a000101, 0x0a000001, 100, 0, PacketKind::Ack, 6, 40);
        send(0x0a000001, 0x0a000101, 1, 0, PacketKind::Data, 6, 500);
        send(0x0a000001, 0x0a000101, 100, 100, PacketKind::Data, 6, 80); // announcement
        send(0x0a000001, 0x0a000101, 100, 0, PacketKind::Keepalive, 0, 64);
        send(
            0x0a000001,
            0x0a000101,
            100,
            0,
            PacketKind::Data,
            PROTO_REPORT,
            100,
        );
        send(0xc0000201, 0x0a000101, 100, 0, PacketKind::Data, 17, 100);
        let count = |id: u32, slot: u32| {
            state
                .counters
                .iter()
                .find(|c| c.id.raw() == if id == C_LINK && DELTA_CUSTOMERS { C_ROUTE } else { id })
                .unwrap()
                .data[slot as usize]
        };
        for (customer, bytes) in [(0, 100), (1, 1000), (2, 40)] {
            assert_eq!(
                count(C_PKTS, logger.slots() + customer),
                1,
                "customer {customer}"
            );
            assert_eq!(
                count(C_BYTES, logger.byte_slots() + customer),
                bytes,
                "customer {customer}"
            );
        }
        let link_array = if DELTA_CUSTOMERS { C_ROUTE } else { C_LINK };
        assert_eq!(count(link_array, LINK_SLOTS), 4);
        assert_eq!(count(link_array, LINK_SLOTS + 1), 1640);
    }
    #[test]
    #[cfg(not(feature = "run3"))]
    fn final_summaries_fit_the_action_budget_and_latency_waits_one_tick() {
        if !ENABLED {
            return;
        }
        let mut logger = OurLogger::new(LOGGER, vec![], &[]).0;
        logger.burst_state.done = true;
        for w in 0..WINDOWS {
            for links in [false, true] {
                logger
                    .burst_collector
                    .accept(candidate(0, links, w, &[100; TOP]));
            }
        }
        logger.held_latency = (1..100)
            .map(|end_s| Record::Latency {
                switch: 0,
                end_s,
                ports: vec![PortLatency {
                    port: 0,
                    neighbour: 1,
                    count: 10,
                    p1: 1,
                    p50: 2,
                    p99: 3,
                }],
            })
            .collect();
        let actions = logger.on_timer(TimerEvent {
            now_ns: FINALIZE_NS,
            counters: vec![],
            port_drops: vec![],
        });
        assert!(
            switch_program_sdk::__export::postcard::to_allocvec(&actions)
                .unwrap()
                .len()
                < 4096
        );
        let records: Vec<_> = actions
            .iter()
            .flat_map(|a| {
                if let Action::LogWrite { bytes } = a {
                    Record::decode(bytes)
                } else {
                    vec![]
                }
            })
            .collect();
        assert_eq!(
            records
                .iter()
                .filter(|r| matches!(r, Record::Bursts(_)))
                .count(),
            2 * WINDOWS as usize
        );
        assert!(!records.iter().any(|r| matches!(r, Record::Latency { .. })));
        let actions = logger.on_timer(TimerEvent {
            now_ns: FINALIZE_NS + TICK_NS,
            counters: vec![],
            port_drops: vec![],
        });
        assert!(actions.iter().any(|a| matches!(a, Action::LogWrite { .. })));
        assert!(
            switch_program_sdk::__export::postcard::to_allocvec(&actions)
                .unwrap()
                .len()
                < 4096
        );
    }

    #[test]
    fn delayed_final_callback_excludes_post_cutoff_traffic() {
        let mut s = State::default();
        for tick in 1..390 {
            s.tick(1, 0, 0, 1, &event(tick, tick, tick * 10, 0));
        }
        let records = s.tick(1, 0, 0, 1, &event(400, 1000000, 1000000, 100000));
        let Record::Bursts(r) = &records[0] else {
            panic!()
        };
        assert_eq!(
            (r.window, r.bins, r.flags),
            (WINDOWS - 1, FINAL_BINS, INCOMPLETE | PARTIAL)
        );
        assert_eq!(r.rows[0].score, 10);
        assert!(
            s.tick(1, 0, 0, 1, &event(401, 1000001, 1000010, 0))
                .is_empty()
        );
    }
}
