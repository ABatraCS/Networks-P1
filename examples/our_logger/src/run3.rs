//! Run-3 controller records. All volume rows are exact cumulative observations;
//! subtract only two available readings, never treat a missing row as zero.
use super::*;
use crate::run3_discovery as discovery;

pub const TAG: u8 = 51;
pub const PAIR_LOG_BYTES: usize = 4096;
pub const CAMERA_SLOTS: usize = 8;
pub const CAMERA_SWITCH: u32 = 6;
pub const CAMERA_PORTS: [u16; 2] = [101, 102];
pub const GENERAL_CAMERA_SLOTS: usize = CAMERA_SLOTS - CAMERA_PORTS.len();
pub const MEASUREMENT_END: u16 = 390;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rows {
    Pairs(Vec<(u32, u32, u8)>),
    Destinations(Vec<(u32, u64, u64)>),
    Basic(Vec<(u16, [u64; 4])>),
    /// Legacy subtype 3: program-observed (post-decrement) TTL.
    Interfaces(Vec<(u16, [u64; 4])>),
    /// Subtype 13: arrival TTL before this switch decrements it.
    ArrivalInterfaces(Vec<(u16, [u64; 4])>),
    Repeats(Vec<(u16, [u64; 2])>),
    Acks(Vec<(u16, [u64; 2])>),
    Manifest(Vec<u16>),
    CounterResets(Vec<(u8, u32, u16)>),
    SummaryEnd([u64; 4]),
    DictionaryFull(u64),
    Status([u64; 10]),
    CameraCandidates(Vec<(u32, u64)>),
    CameraSelection(Vec<(u32, u64)>),
    /// S6 attachment candidates; collector emits its final resolved/missing map.
    CameraPins(Vec<(u16, Option<u32>)>),
    SelectionStatus([u64; 4]),
    TimingBounds([u64; 2]),
    SourcePorts(Vec<(u32, u16)>),
    PairCoverage([u64; 3]),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub switch: u8,
    pub tick: u16,
    pub offset_ns: u32,
    pub rows: Rows,
}
pub(super) fn var(b: &mut Vec<u8>, mut n: u64) {
    loop {
        let x = (n & 127) as u8;
        n >>= 7;
        b.push(x | if n != 0 { 128 } else { 0 });
        if n == 0 {
            break;
        }
    }
}
pub(super) fn read_var(r: &mut Reader<'_>) -> Option<u64> {
    let mut n = 0;
    for i in 0..10 {
        let b = r.u8()?;
        if i == 9 && b > 1 {
            return None;
        }
        n |= ((b & 127) as u64) << (7 * i);
        if b < 128 {
            if i > 0 && b == 0 {
                return None;
            }
            return Some(n);
        }
    }
    None
}
impl Report {
    pub fn encode(&self) -> Vec<u8> {
        let (kind, n) = match &self.rows {
            Rows::Pairs(v) => (0, v.len()),
            Rows::Destinations(v) => (1, v.len()),
            Rows::Basic(v) => (2, v.len()),
            Rows::Interfaces(v) => (3, v.len()),
            Rows::ArrivalInterfaces(v) => (13, v.len()),
            Rows::Repeats(v) => (4, v.len()),
            Rows::Acks(v) => (15, v.len()),
            Rows::Manifest(v) => (16, v.len()),
            Rows::CounterResets(v) => (17, v.len()),
            Rows::SummaryEnd(_) => (18, 1),
            Rows::DictionaryFull(_) => (19, 1),
            Rows::Status(_) => (5, 1),
            Rows::CameraCandidates(v) => (6, v.len()),
            Rows::CameraSelection(v) => (7, v.len()),
            Rows::CameraPins(v) => (14, v.len()),
            Rows::SelectionStatus(_) => (8, 1),
            Rows::TimingBounds(_) => (9, 1),
            Rows::SourcePorts(v) => (10, v.len()),
            Rows::PairCoverage(_) => (11, 1),
        };
        assert!(n <= 255);
        let mut b = vec![TAG, kind, self.switch];
        b.extend(self.tick.to_le_bytes());
        var(&mut b, self.offset_ns as u64);
        b.push(n as u8);
        match &self.rows {
            Rows::Pairs(v) => {
                for (s, d, c) in v {
                    b.extend(s.to_le_bytes());
                    b.extend(d.to_le_bytes());
                    b.push(*c)
                }
            }
            Rows::Destinations(v) => {
                for (ip, p, bytes) in v {
                    b.extend(ip.to_le_bytes());
                    var(&mut b, *p);
                    var(&mut b, *bytes)
                }
            }
            Rows::Basic(v) | Rows::Interfaces(v) | Rows::ArrivalInterfaces(v) => {
                for (p, values) in v {
                    b.extend(p.to_le_bytes());
                    for v in values {
                        var(&mut b, *v)
                    }
                }
            }
            Rows::Repeats(v) | Rows::Acks(v) => {
                for (p, values) in v {
                    b.extend(p.to_le_bytes());
                    for v in values {
                        var(&mut b, *v)
                    }
                }
            }
            Rows::Manifest(v) => { for p in v { b.extend(p.to_le_bytes()); } }
            Rows::CounterResets(v) => { for (kind,id,tick) in v { b.push(*kind); b.extend(id.to_le_bytes()); b.extend(tick.to_le_bytes()); } }
            Rows::DictionaryFull(limit) => var(&mut b,*limit),
            Rows::SummaryEnd(v) => { for x in v {var(&mut b,*x);} }
            Rows::Status(v) => {
                for v in v {
                    var(&mut b, *v)
                }
            }
            Rows::SelectionStatus(v) => {
                for x in v {
                    var(&mut b, *x)
                }
            }
            Rows::TimingBounds(v) => {
                for x in v {
                    var(&mut b, *x)
                }
            }
            Rows::PairCoverage(v) => {
                for x in v {
                    var(&mut b, *x)
                }
            }
            Rows::CameraPins(v) => {
                for (port, ip) in v {
                    b.extend(port.to_le_bytes());
                    b.push(u8::from(ip.is_some()));
                    if let Some(ip) = ip {
                        b.extend(ip.to_le_bytes());
                    }
                }
            }
            Rows::SourcePorts(v) => {
                for (ip, port) in v {
                    b.extend(ip.to_le_bytes());
                    b.extend(port.to_le_bytes());
                }
            }
            Rows::CameraCandidates(v) | Rows::CameraSelection(v) => {
                for (ip, score) in v {
                    b.extend(ip.to_le_bytes());
                    var(&mut b, *score)
                }
            }
        }
        b
    }
    pub(super) fn read(r: &mut Reader<'_>) -> Option<Self> {
        let kind = r.u8()?;
        let switch = r.u8()?;
        let tick = r.u16()?;
        let offset_ns = u32::try_from(read_var(r)?).ok()?;
        if offset_ns as u64 >= TICK_NS {
            return None;
        }
        let n = r.u8()? as usize;
        if tick > 400 {
            return None;
        }
        let rows = match kind {
            0 => Rows::Pairs(
                (0..n)
                    .map(|_| {
                        let s = r.u32()?;
                        let d = r.u32()?;
                        let c = r.u8()?;
                        if c > 3 {
                            return None;
                        }
                        Some((s, d, c))
                    })
                    .collect::<Option<_>>()?,
            ),
            1 => Rows::Destinations(
                (0..n)
                    .map(|_| Some((r.u32()?, read_var(r)?, read_var(r)?)))
                    .collect::<Option<_>>()?,
            ),
            2 | 3 | 13 => {
                let v = (0..n)
                    .map(|_| {
                        Some((
                            r.u16()?,
                            [read_var(r)?, read_var(r)?, read_var(r)?, read_var(r)?],
                        ))
                    })
                    .collect::<Option<_>>()?;
                if kind == 2 {
                    Rows::Basic(v)
                } else if kind == 13 {
                    Rows::ArrivalInterfaces(v)
                } else {
                    Rows::Interfaces(v)
                }
            }
            4 => Rows::Repeats(
                (0..n)
                    .map(|_| Some((r.u16()?, [read_var(r)?, read_var(r)?])))
                    .collect::<Option<_>>()?,
            ),
            15 => Rows::Acks((0..n).map(|_|Some((r.u16()?,[read_var(r)?,read_var(r)?]))).collect::<Option<_>>()?),
            16 => Rows::Manifest((0..n).map(|_|r.u16()).collect::<Option<_>>()?),
            17 => Rows::CounterResets((0..n).map(|_|Some((r.u8()?,r.u32()?,r.u16()?))).collect::<Option<_>>()?),
            19 => {if n!=1 {return None;} Rows::DictionaryFull(read_var(r)?)},
            18 => { if n != 1 {return None;} Rows::SummaryEnd([read_var(r)?,read_var(r)?,read_var(r)?,read_var(r)?]) },
            5 => {
                if n != 1 {
                    return None;
                }
                let mut v = [0; 10];
                for x in &mut v {
                    *x = read_var(r)?
                }
                Rows::Status(v)
            }
            11 => {
                if n != 1 {
                    return None;
                }
                Rows::PairCoverage([read_var(r)?, read_var(r)?, read_var(r)?])
            }
            10 => Rows::SourcePorts(
                (0..n)
                    .map(|_| Some((r.u32()?, r.u16()?)))
                    .collect::<Option<_>>()?,
            ),
            9 => {
                if n != 1 {
                    return None;
                }
                Rows::TimingBounds([read_var(r)?, read_var(r)?])
            }
            8 => {
                if n != 1 {
                    return None;
                }
                Rows::SelectionStatus([read_var(r)?, read_var(r)?, read_var(r)?, read_var(r)?])
            }
            14 => {
                if n > CAMERA_PORTS.len() {
                    return None;
                }
                let mut rows = Vec::new();
                for _ in 0..n {
                    let port = r.u16()?;
                    if !CAMERA_PORTS.contains(&port) || rows.iter().any(|(p, _)| *p == port) {
                        return None;
                    }
                    let ip = match r.u8()? {
                        0 => None,
                        1 => Some(r.u32()?),
                        _ => return None,
                    };
                    rows.push((port, ip));
                }
                Rows::CameraPins(rows)
            }
            6 | 7 => {
                if kind == 7 && n > CAMERA_SLOTS {
                    return None;
                }
                let v = (0..n)
                    .map(|_| Some((r.u32()?, read_var(r)?)))
                    .collect::<Option<_>>()?;
                if kind == 6 {
                    Rows::CameraCandidates(v)
                } else {
                    Rows::CameraSelection(v)
                }
            }
            _ => return None,
        };
        Some(Self {
            switch,
            tick,
            offset_ns,
            rows,
        })
    }
}
pub struct State {
    pub learner: discovery::Learner,
    pub layout: discovery::Layout,
    pub history: crate::fine_series::State,
    pub summaries: crate::run3_summary::Cache,
    pub classes: crate::fine_series::ClassState,
    early_selected: bool,
    pair_late_bytes: usize,
    pairs_sent: std::collections::BTreeSet<discovery::Pair>,
    source_ports_sent: std::collections::BTreeSet<(u32, u16)>,
    dest_sent: BTreeMap<u32, (u64, u64)>,
    candidates: BTreeMap<u32, u64>,
    pinned_candidates: BTreeMap<u16, u32>,
    pub selection: Vec<(u32, u64)>,
    selection_done: bool,
    finalized: bool,
    pub(super) last_tick: Option<u16>,
    last_now: Option<u64>,
    cached_control: Vec<Action>,
    min_offset: u64,
    max_offset: u64,
    pub skipped: u64,
    pair_log_bytes: usize,
    pair_logged: u64,
    pair_skipped: u64,
    final_dest_seen: std::collections::HashSet<Vec<u8>>,
    malformed: u64,
    control: Vec<Action>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            learner: Default::default(),
            layout: discovery::Layout::new(discovery::DEFAULT_BUCKETS),
            history: Default::default(),
            summaries: Default::default(),
            classes: Default::default(),
            early_selected: false,
            pair_late_bytes: 0,
            pairs_sent: Default::default(),
            source_ports_sent: Default::default(),
            dest_sent: Default::default(),
            candidates: Default::default(),
            pinned_candidates: Default::default(),
            selection: vec![],
            selection_done: false,
            finalized: false,
            last_tick: None,
            last_now: None,
            cached_control: vec![],
            min_offset: u64::MAX,
            max_offset: 0,
            skipped: 0,
            pair_log_bytes: 0,
            pair_logged: 0,
            pair_skipped: 0,
            final_dest_seen: Default::default(),
            malformed: 0,
            control: vec![],
        }
    }
}
fn wrap(sw: u8, tick: u16, rows: Rows) -> Record {
    Record::Run3(Report {
        switch: sw,
        tick,
        offset_ns: 0,
        rows,
    })
}
/// No counter-array declaration is added to the old profile.
pub fn setup(local_ports: &[u16]) -> ProgramSetup {
    assert!(
        local_ports.iter().all(|p| *p < 4 || (100..116).contains(p)),
        "run3 supports interswitch ports0..3 and app ports100..115; refusing alias"
    );
    discovery::Pipeline::new(discovery::DEFAULT_BUCKETS, 16).setup
}
fn iface(p: u16) -> usize {
    if p < 4 {
        p as usize
    } else {
        4 + (p - 100) as usize
    }
}
fn get<const N: usize>(v: &[u64], start: usize) -> [u64; N] {
    v[start..start + N].try_into().unwrap()
}
fn actions_fit(out: &[Action]) -> bool {
    switch_program_sdk::__export::postcard::to_allocvec(out)
        .unwrap()
        .len()
        <= REPORT_ACTION_BYTES
}

/// Inspect controls at every forwarding hop. Only the collector can publish the
/// global camera selection; one stable map prevents slot reuse across sources.
pub fn receive(me: &mut OurLogger, origin: u32, r: &Record) {
    let Some(state) = me.run3.as_mut() else {
        return;
    };
    let Record::Run3(r) = r else { return };
    match &r.rows {
        Rows::CameraCandidates(v) if me.me == LOGGER && u32::from(r.switch) == origin => {
            for (ip, score) in v {
                state
                    .candidates
                    .entry(*ip)
                    .and_modify(|s| *s = (*s).max(*score))
                    .or_insert(*score);
            }
        }
        Rows::CameraPins(rows)
            if me.me == LOGGER
                && origin == CAMERA_SWITCH
                && u32::from(r.switch) == CAMERA_SWITCH
                && !state.early_selected =>
        {
            for (port, ip) in rows {
                if !CAMERA_PORTS.contains(port) {
                    continue;
                }
                if let Some(ip) = ip {
                    state
                        .pinned_candidates
                        .entry(*port)
                        .and_modify(|old| *old = (*old).min(*ip))
                        .or_insert(*ip);
                    state.candidates.entry(*ip).or_insert(0);
                }
            }
        }
        Rows::CameraSelection(v) if origin == LOGGER && u32::from(r.switch) == LOGGER => {
            // The early pinned prefix is immutable. Later general slots append,
            // never repoint/reset a running counter or duplicate table installs.
            if v.len()>=state.selection.len() && v[..state.selection.len()]==state.selection[..] {
                for (slot,(ip,_)) in v.iter().enumerate().skip(state.selection.len()) {
                    state.control.extend(discovery::camera_actions(*ip,slot).into_iter().filter(|a|matches!(a,wire::ActionW::InstallTableEntry{..})));
                }
                state.selection=v.clone();
                if r.tick<130 {state.history.reserve_camera_ips(&v.iter().map(|x|x.0).collect::<Vec<_>>());}
                state.selection_done=r.tick>=130;
            }
        }
        _ => {}
    }
}
pub fn log(me: &mut OurLogger, r: &Record, out: &mut Vec<Action>) -> bool {
    if let Record::Run3(report) = r {
        if matches!(report.rows, Rows::CameraCandidates(_))
            || matches!(report.rows, Rows::CameraPins(_))
                && u32::from(report.switch) == CAMERA_SWITCH
        {
            // Remote controls were already authenticated by on_report using
            // their envelope origin. Only local candidates need this path.
            if u32::from(report.switch) == me.me {
                receive(me, me.me, r);
            }
            return true;
        }
    }
    if let Record::Run3(report) = r {
        if me.run3.as_mut().unwrap().summaries.accept(report) { return true; }
        if let Rows::Pairs(rows) = &report.rows {
            // Reserve a separate 512-byte pool for UDP identities first discovered
            // at/after 10s at their source. Envelope arrival time is irrelevant.
            for late in [false,true] {
                let selected:Vec<_>=rows.iter().copied().filter(|row|(report.tick>=100 && row.2==2)==late).collect();
                let mut at=0;
                let mut reserved=false;
                while at<selected.len() {
                    let state=me.run3.as_ref().unwrap();
                    let used=if reserved {state.pair_late_bytes}else{state.pair_log_bytes-state.pair_late_bytes};
                    let limit=if reserved {512}else{PAIR_LOG_BYTES-512};
                    // ID-only size grows monotonically with each added row:
                    // three bytes plus any first-use definitions. Binary search
                    // avoids up to40 allocation-heavy re-encodes per rejection.
                    let mut low=0;let mut high=(selected.len()-at).min(40);
                    while low<high {
                        let n=(low+high+1)/2;
                        let candidate=Record::Run3(Report{rows:Rows::Pairs(selected[at..at+n].to_vec()),..report.clone()});
                        let bytes=me.written.encode(&candidate);
                        if !bytes.is_empty() && bytes.len()<=limit.saturating_sub(used) {low=n;} else {high=n-1;}
                    }
                    let n=low;
                    if n==0 {
                        let first=Record::Run3(Report{rows:Rows::Pairs(vec![selected[at]]),..report.clone()});
                        if me.written.encode(&first).is_empty() {
                            me.write_leaving(&first,crate::run3_summary::RESERVE,out); // exhaustion marker
                            break;
                        }
                        if late && !reserved {reserved=true;continue;} break;
                    }
                    let candidate=Record::Run3(Report{rows:Rows::Pairs(selected[at..at+n].to_vec()),..report.clone()});
                    let wrote=me.write_leaving(&candidate,crate::run3_summary::RESERVE,out);
                    if wrote==0 {break;}
                    let state=me.run3.as_mut().unwrap();
                    state.pair_log_bytes+=wrote;
                    if reserved {state.pair_late_bytes+=wrote;}
                    state.pair_logged+=n as u64;
                    at+=n;
                }
                let state=me.run3.as_mut().unwrap();
                state.pair_skipped+=(selected.len()-at) as u64;
            }
            return true;
        }
    }
    let final_dest = matches!(r,Record::Run3(Report{tick,rows:Rows::Destinations(_),..}) if *tick>=MEASUREMENT_END);
    if final_dest
        && me
            .run3
            .as_ref()
            .unwrap()
            .final_dest_seen
            .contains(&r.encode())
    {
        return true;
    }
    if matches!(r, Record::Run3(_) | Record::Fine(_)) {
        let reserve = if matches!(
            r,
            Record::Fine(crate::fine_series::Report::End { .. })
                | Record::Run3(Report {
                    rows: Rows::SelectionStatus(_)
                        | Rows::TimingBounds(_)
                        | Rows::PairCoverage(_)
                        | Rows::CameraPins(_),
                    ..
                })
        ) {
            0
        } else if matches!(r, Record::Fine(_)) {
            crate::run3_summary::RESERVE
        } else if matches!(r,Record::Run3(Report{tick,rows:Rows::Destinations(_)|Rows::Basic(_)|Rows::Interfaces(_)|Rows::ArrivalInterfaces(_)|Rows::Repeats(_)|Rows::Status(_),..}) if *tick>=MEASUREMENT_END)
        {
            2 * 1024
        } else {
            crate::run3_summary::RESERVE
        };
        if me.write_leaving(r, reserve, out) == 0 {
            if let Some(state) = me.run3.as_mut() {
                state.skipped += 1;
            }
        } else if final_dest {
            me.run3.as_mut().unwrap().final_dest_seen.insert(r.encode());
        }
        return true;
    }
    false
}
pub fn timer(me: &mut OurLogger, ev: TimerEvent) -> Vec<Action> {
    let mut state = me.run3.take().unwrap();
    let mut out = Vec::new();
    let mut made = Vec::new();
    let tick = (ev.now_ns / TICK_NS).min(400) as u16;
    let sw = me.me as u8;
    if state.last_tick.is_some_and(|last| tick <= last) {
        let mut retry = if state.last_now == Some(ev.now_ns) {
            state.cached_control.clone()
        } else {
            vec![]
        };
        if state.last_now.is_some_and(|last| ev.now_ns > last) && tick <= MEASUREMENT_END {
            if let Some(v) = ev
                .counters
                .iter()
                .find(|c| c.id.0 == 7)
                .map(|c| c.values.as_slice())
            {
                if let Ok(actions) = state
                    .learner
                    .timer(v, discovery::DEFAULT_BUCKETS, ev.now_ns)
                {
                    retry = actions;
                    state.cached_control = retry.clone();
                    state.last_now = Some(ev.now_ns);
                }
            }
        }
        retry.push(actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS));
        me.run3 = Some(state);
        return retry;
    }
    state.last_now = Some(ev.now_ns);
    state.cached_control.clear();
    state.last_tick = Some(tick);
    if me.me==LOGGER {state.summaries.freeze(tick);}
    if me.me == LOGGER {
        if me.ticks == 0 {
            out.push(actions::name_logging_switch())
        } else if me.ticks == 1 {
            made.push(Record::Customers(me.customers.clone()))
        }
    }
    if me.ticks == CAPACITY_TICK && !me.capacity_kbps.is_empty() {
        made.push(Record::Capacity {
            switch: sw,
            ports: me
                .local_ports
                .iter()
                .copied()
                .zip(me.capacity_kbps.iter().copied())
                .collect(),
        })
    }
    me.ticks += 1;
    me.watch_links(ev.now_ns, &mut made);
    me.report_latency(ev.now_ns, &mut made);
    me.count_drops(&ev.port_drops);
    let snapshot = ev
        .counters
        .iter()
        .find(|c| c.id.0 == 7)
        .map(|c| c.values.as_slice());
    let final_due = tick >= MEASUREMENT_END && !state.finalized;
    if tick <= MEASUREMENT_END || (final_due && tick <= 395) {
        if let Some(v) = snapshot.filter(|v| v.len() == state.layout.counter_len()) {
            match state
                .learner
                .timer(v, discovery::DEFAULT_BUCKETS, ev.now_ns)
            {
                Ok(actions) => {
                    state.cached_control = actions.clone();
                    out.extend(actions)
                }
                Err(_) => {
                    state.malformed += 1;
                    state.history.observe(tick, &[], &[]);
                    state.history.observe_ips(tick, &[]);
                    me.run3 = Some(state);
                    me.queue_reports(made, ev.now_ns, &mut out);
                    drain_summaries(me,tick,&mut out);
                    out.push(actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS));
                    return out;
                }
            }
            out.append(&mut state.control);
            let mut fresh = Vec::new();
            for pair in state.learner.pairs.keys() {
                if state.pairs_sent.insert(*pair) {
                    fresh.push((pair.src, pair.dst, pair.class))
                }
            }
            for rows in fresh.chunks(40) {
                made.push(wrap(sw, tick, Rows::Pairs(rows.to_vec())))
            }
            let mut mappings = vec![];
            for (ip, ports) in &state.learner.source_ports {
                for port in ports {
                    if state.source_ports_sent.insert((*ip, *port)) {
                        mappings.push((*ip, *port));
                    }
                }
            }
            for rows in mappings.chunks(40) {
                made.push(wrap(sw, tick, Rows::SourcePorts(rows.to_vec())));
            }
            let sources: Vec<_> = me
                .local_ports
                .iter()
                .filter(|p| **p >= 100)
                .map(|p| {
                    let i = (*p - 100) as usize;
                    let c = get::<2>(v, state.layout.classes() + i * 2);
                    crate::fine_series::SourceSample {
                        id: *p,
                        tcp: Some(c[0]),
                        udp: Some(c[1]),
                        route_ports: 0,
                    }
                })
                .collect();
            state.min_offset = state.min_offset.min(ev.now_ns % TICK_NS);
            state.max_offset = state.max_offset.max(ev.now_ns % TICK_NS);
            state.history.observe(tick, &sources, &[]);
            if me.me==1 {
                state.classes.select_ports(&[101,102]);
                let mut samples=Vec::new();
                for (slot,port) in [101u16,102].into_iter().enumerate() {
                    for direction in 0..2 {for class in 0..4 {
                        samples.push(crate::fine_series::ClassSample{port,direction:direction as u8,class:class as u8,packets:Some(v[state.layout.sync()+slot*8+direction*4+class])});
                    }}
                }
                state.classes.observe(tick,&samples);
            }

            let ips: Vec<_> = state
                .selection
                .iter()
                .enumerate()
                .map(|(i, (ip, _))| {
                    let c = get::<2>(v, state.layout.cameras() + i * 2);
                    crate::fine_series::IpSample {
                        ip: *ip,
                        emitted: (c[0] > 0).then_some(c[0]),
                        host_offered: (c[1] > 0).then_some(c[1]),
                    }
                })
                .collect();
            state.history.observe_ips(tick, &ips);
            if (1..=5).contains(&tick) || (tick % 10 == 0 && (100..=120).contains(&tick)) {
                let scores: BTreeMap<_, _> =
                    state.history.camera_candidates().into_iter().collect();
                let source_for_port = |port: u16| {
                    state
                        .learner
                        .source_ports
                        .iter()
                        .find(|(ip, ports)| {
                            ports.contains(&port)
                                && state
                                    .learner
                                    .pairs
                                    .keys()
                                    .any(|pair| pair.src == **ip && pair.class == 1)
                        })
                        .map(|(ip, _)| *ip)
                };
                let candidates: Vec<_> = scores
                    .iter()
                    .filter_map(|(port, score)| source_for_port(*port).map(|ip| (ip, *score)))
                    .collect();
                if me.me == CAMERA_SWITCH {
                    // Fixed attachments bypass the steady-TCP qualification and
                    // global traffic ranking. They still require an observed TCP source.
                    let pins = CAMERA_PORTS
                        .iter()
                        .map(|p| (*p, source_for_port(*p)))
                        .collect();
                    made.push(wrap(sw, tick, Rows::CameraPins(pins)));
                }
                for v in candidates.chunks(40) {
                    made.push(wrap(sw, tick, Rows::CameraCandidates(v.to_vec())))
                }
            }
            if tick % 40 == 0 && tick <= 360 {
                if tick % 80 == 0 {
                    let mut dest = Vec::new();
                    for (ip, id) in &state.learner.ips {
                        let counts = get::<2>(v, state.layout.ips() + (*id as usize - 1) * 2);
                        let counts = (counts[0], counts[1]);
                        {
                            state.dest_sent.insert(*ip, counts);
                            dest.push((*ip, counts.0, counts.1));
                        }
                    }
                    for v in dest.chunks(40) {
                        made.push(wrap(sw, tick, Rows::Destinations(v.to_vec())))
                    }
                }
                let basic = me
                    .local_ports
                    .iter()
                    .filter(|p| **p >= 100)
                    .map(|p| {
                        (
                            *p,
                            get::<4>(v, state.layout.basic() + (*p - 100) as usize * 4),
                        )
                    })
                    .collect();
                made.push(wrap(sw, tick, Rows::Basic(basic)));
                let acks=me.local_ports.iter().filter(|p|**p>=100).map(|p|(*p,get::<2>(v,state.layout.acks()+(*p-100) as usize*2))).collect();
                made.push(wrap(sw,tick,Rows::Acks(acks)));
                let interfaces=me.local_ports.iter().map(|p|(*p,get::<4>(v,state.layout.interfaces()+iface(*p)*4))).collect();
                made.push(wrap(sw,tick,Rows::ArrivalInterfaces(interfaces)));
                made.push(wrap(sw,tick,Rows::Manifest(me.local_ports.clone())));
                made.push(wrap(sw,tick,Rows::TimingBounds([state.min_offset.min(TICK_NS-1),state.max_offset])));

                {
                    made.push(wrap(
                        sw,
                        tick,
                        Rows::Status([
                            state.learner.generation() as u64,
                            state.learner.ips.len() as u64,
                            state.learner.pairs.len() as u64,
                            v[state.layout.full_attempts()],
                            v[state.layout.untracked()],
                            v[state.layout.untracked() + 1],
                            v[state.layout.unknown_destination()],
                            v[state.layout.unknown_destination() + 1],
                            u64::from(state.learner.generation_exhausted)
                                | (u64::from(state.malformed > 0) << 1)
                                | (u64::from(state.learner.capacity_rejections > 0) << 2)
                                | (u64::from(me.export.rejected_packets()>0) << 3),
                            state.skipped.saturating_add(me.export.rejected_packets()),
                        ]),
                    ));
                }
            }
            if tick > 0 && (tick % 10 == 0 || final_due) {
                let repeats = me
                    .local_ports
                    .iter()
                    .filter(|p| **p >= 100)
                    .map(|p| {
                        (
                            *p,
                            get::<2>(v, state.layout.repeats() + (*p - 100) as usize * 2),
                        )
                    })
                    .collect();
                let repeats: Vec<_> = repeats;
                let repeats: Vec<_> = repeats
                    .into_iter()
                    .filter(|(_, v)| v.iter().any(|v| *v > 0) || final_due)
                    .collect();
                if !repeats.is_empty() {
                    made.push(wrap(sw, tick, Rows::Repeats(repeats)));
                }
                let ports = std::mem::take(&mut me.drops)
                    .into_iter()
                    .map(|(port, (customer, report))| Dropped {
                        port,
                        customer: customer.min(u32::MAX as u64) as u32,
                        report: report.min(u32::MAX as u64) as u32,
                    })
                    .collect();
                made.push(Record::Drops {
                    switch: sw,
                    sec: tick / 10 - 1,
                    ports,
                });
            }
            if final_due { state.finalized = true; made.push(wrap(sw,tick,Rows::TimingBounds([state.min_offset.min(TICK_NS-1),state.max_offset]))); }
        } else {
            state.malformed += 1;
            state.history.observe(tick, &[], &[]);
            state.history.observe_ips(tick, &[]);
        }
    }
    if me.me==LOGGER && tick>=5 && !state.early_selected {
        state.early_selected=true;
        let pins:Vec<_>=CAMERA_PORTS.iter().map(|p|(*p,state.pinned_candidates.get(p).copied())).collect();
        for (_,ip) in &pins {
            if let Some(ip)=ip {
                if !state.selection.iter().any(|(old,_)|old==ip) {
                    let slot=state.selection.len();state.selection.push((*ip,0));
                    state.control.extend(discovery::camera_actions(*ip,slot).into_iter().filter(|a|matches!(a,wire::ActionW::InstallTableEntry{..})));
                }
            }
        }
        state.history.reserve_camera_ips(&state.selection.iter().map(|x|x.0).collect::<Vec<_>>());
        made.push(wrap(sw,tick,Rows::CameraPins(pins)));
        made.push(wrap(sw,tick,Rows::CameraSelection(state.selection.clone())));
    }
    // Wait through 12s for candidates forwarded in normal staggered batches.
    if me.me == LOGGER && tick >= 130 && !state.selection_done {
        let mut candidates: Vec<_> = state
            .candidates
            .iter()
            .map(|(ip, score)| (*ip, *score))
            .collect();
        candidates.sort_by_key(|(ip, score)| (std::cmp::Reverse(*score), *ip));
        let pins: Vec<_> = CAMERA_PORTS
            .iter()
            .map(|port| (*port, state.pinned_candidates.get(port).copied()))
            .collect();
        let reserved: std::collections::BTreeSet<_> =
            pins.iter().filter_map(|(_, ip)| *ip).collect();
        candidates.retain(|(ip, _)| !reserved.contains(ip));
        candidates.truncate(GENERAL_CAMERA_SLOTS);
        let old_len=state.selection.len();
        state.selection.extend(candidates);
        made.push(wrap(sw, tick, Rows::CameraPins(pins)));
        state.selection_done = true;
        made.push(wrap(
            sw,
            tick,
            Rows::CameraSelection(state.selection.clone()),
        ));
        for (i, (ip, _)) in state.selection.iter().enumerate().skip(old_len) {
            state.control.extend(
                discovery::camera_actions(*ip, i)
                    .into_iter()
                    .filter(|a| matches!(a, wire::ActionW::InstallTableEntry { .. })),
            );
        }
    }
    if me.me == LOGGER && ((state.early_selected && (5..=10).contains(&tick)) || (state.selection_done && (130..=250).contains(&tick) && tick % 10 == 0)) {
        let record = wrap(sw, tick, Rows::CameraSelection(state.selection.clone()));
        let mut payload = me.me.to_le_bytes().to_vec();
        let seq = me.seq + 1;
        payload.extend(seq.to_le_bytes());
        payload.extend(record.encode());
        let before = out.len();
        me.flood(&payload, None, &mut out);
        if actions_fit(&out) {
            me.seq = seq;
            me.seen.insert((me.me, seq));
        } else {
            out.truncate(before)
        }
    }
    // Drain history in small batches to share network/action capacity with exact totals.
    if tick >= 20 {
        made.extend(
            state
                .history
                .drain(sw, 480, tick >= MEASUREMENT_END)
                .into_iter()
                .map(Record::Fine),
        );
    }
    if me.me==1 && tick>=180 {
        made.extend(state.classes.drain(sw,320,tick>=380).into_iter().map(Record::Fine));
    }
    if tick >= 397 {
        if let Some(r) = state.history.finish(sw) {
            made.push(Record::Fine(r))
        }
    }
    if me.me == LOGGER && tick >= 398 {
        made.push(wrap(
            sw,
            tick,
            Rows::PairCoverage([
                state.pair_log_bytes as u64,
                state.pair_logged,
                state.pair_skipped,
            ]),
        ));
        made.push(wrap(
            sw,
            tick,
            Rows::SelectionStatus([
                state.candidates.len() as u64,
                state.selection.len() as u64,
                state.candidates.len().saturating_sub(state.selection.len()) as u64,
                state.skipped,
            ]),
        ));
    }
    for r in &mut made {
        if let Record::Run3(r) = r {
            if r.tick == tick {
                r.offset_ns = (ev.now_ns % TICK_NS) as u32;
            }
        }
    }
    if me.me==CAMERA_SWITCH && tick<=5 {
        made.retain(|r| {
            if !matches!(r,Record::Run3(Report{rows:Rows::CameraPins(_),..})) {return true;}
            let seq=me.seq+1;let mut payload=me.me.to_le_bytes().to_vec();payload.extend(seq.to_le_bytes());payload.extend(r.encode());
            let before=out.len();me.flood(&payload,None,&mut out);
            if actions_fit(&out) {me.seq=seq;me.seen.insert((me.me,seq));false}else{out.truncate(before);true}
        });
    }
    me.run3 = Some(state);
    me.queue_reports(made, ev.now_ns, &mut out);
    drain_summaries(me,tick,&mut out);
    if me.me == LOGGER
        && switch_program_sdk::__export::postcard::to_allocvec(&out)
            .unwrap()
            .len()
            < 400
    {
        me.flush_latency(ev.now_ns, &mut out);
    }
    out.push(actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS));
    out
}

fn drain_summaries(me: &mut OurLogger, tick:u16, out:&mut Vec<Action>) {
    if me.me==LOGGER && tick>=crate::run3_summary::FREEZE_TICK {
        let mut cache=std::mem::take(&mut me.run3.as_mut().unwrap().summaries);
        cache.prepare(128);
        let mut bytes=0;
        while let Some(r)=cache.pending.front() {
            let size=me.written.encode(r).len();
            let used=switch_program_sdk::__export::postcard::to_allocvec(&*out).unwrap().len();
            if bytes+size>2400 || used+size+32>REPORT_ACTION_BYTES {break;}
            if me.write_leaving(r,2048,out)==0 {break;}
            cache.wrote_front();bytes+=size;
        }
        if !cache.ended && (cache.is_drained() || tick>=399) {
            let r=wrap(me.me as u8,tick,Rows::SummaryEnd([cache.freeze_tick as u64,cache.total,cache.written,cache.pending_count()]));
            let used=switch_program_sdk::__export::postcard::to_allocvec(&*out).unwrap().len();
            if used+r.encode().len()+32<=REPORT_ACTION_BYTES && me.write(&r,out)>0 {cache.ended=true;}
        }
        me.run3.as_mut().unwrap().summaries=cache;
    }
}
