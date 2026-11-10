//! Bounded 100 ms histories. Selection uses exact deltas; serialization uses
//! the same logarithmic packet codec as bursts. Missing observations have their
//! own bitmap and are never an encoded zero. Camera fallback joins outgoing
//! queue offers with incoming arrivals at the *other* switch, not reverse traffic.
use crate::bursts;
use std::collections::{BTreeMap, BTreeSet};

pub const TAG: u8 = 50;
pub const RUN_BINS: usize = 400;
pub const SLICE_START: usize = 150;
pub const SLICE_END: usize = 250;
pub const CHUNK_BINS: usize = 20;
pub const FORTNITE_BINS: usize = 200;
pub const MEASUREMENT_END: usize = 390;
pub const REFERENCE_START: usize = 10;
pub const REFERENCE_END: usize = 60;
pub const SYNC_START: usize = 180;
pub const SYNC_END: usize = 280;
pub const MAX_SELECTED: usize = 12;
pub const MAX_SOURCES: usize = 350;
pub const MAX_LINKS: usize = 20;
pub const HISTORY_RESERVE: usize = 12 * 1024;
pub const FINAL: u8 = 1;
pub const TRUNCATED: u8 = 2;
pub const INCOMPLETE: u8 = 4;
pub const UNKNOWN_PEER: u8 = 255;

#[derive(Clone, Debug)]
pub struct SourceSample {
    /// Source selection identity supplied by the integration (app ingress port
    /// or customer/range slot). Never silently interpret this as an IP.
    pub id: u16,
    pub udp: Option<u64>,
    pub tcp: Option<u64>,
    /// Outgoing physical switch ports from the observed source route.
    pub route_ports: u64,
}
#[derive(Clone, Debug)]
pub struct LinkSample {
    pub port: u16,
    pub peer_switch: Option<u8>,
    pub offered: Option<u64>,
    pub received: Option<u64>,
}

/// Bounded camera SOURCE IP counters. Both counters are keyed by the same
/// source IP: emission at source-host ingress and queue offer at destination
/// host egress. The latter is not confirmed host receipt. None means that this
/// observation is unavailable/uninstalled on this switch.
#[derive(Clone, Debug)]
pub struct IpSample {
    pub ip: u32,
    pub emitted: Option<u64>,
    pub host_offered: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// Source-host ingress slot (run3 physical app port), UDP packets only.
    Fortnite {
        switch: u8,
        id: u16,
        start: u16,
        flags: u8,
        bins: Vec<Option<u8>>,
    },
    /// Network-only candidate: each half is this physical port's observation.
    /// The collector joins offered here with received at the far end.
    CameraCandidate {
        switch: u8,
        port: u16,
        peer: u8,
        relevant: bool,
        offered: Vec<Option<u8>>,
        received: Vec<Option<u8>>,
    },
    /// A directed link. Receiving is arrival at (to_switch,to_port).
    Camera {
        from_switch: u8,
        from_port: u16,
        to_switch: u8,
        to_port: u16,
        flags: u8,
        offered: Vec<Option<u8>>,
        received: Vec<Option<u8>>,
    },
    /// Same source IP at one switch's source-ingress and destination-host queue
    /// observation points. Join identical IP/time windows across switches; do
    /// not confuse this switch-local pair with a complete end-to-end path.
    CameraIp {
        switch: u8,
        ip: u32,
        flags: u8,
        emitted: Vec<Option<u8>>,
        host_offered: Vec<Option<u8>>,
    },
    /// Explicitly placed reserved-IP reference. Legacy CameraIp stays [15,25).
    CameraIpWindow {
        switch: u8,
        ip: u32,
        start: u16,
        flags: u8,
        emitted: Vec<Option<u8>>,
        host_offered: Vec<Option<u8>>,
    },
    /// Attachment class history; total sums only covered exact deltas in this
    /// chunk, never logarithmic code midpoints or missing intervals.
    ClassHistory {
        switch: u8,
        port: u16,
        direction: u8,
        class: u8,
        start: u16,
        flags: u8,
        total: u64,
        bins: Vec<Option<u8>>,
    },
    /// Final production coverage, not an acknowledgement of log delivery.
    End {
        switch: u8,
        cutoff: u16,
        selected: u16,
        rejected: u16,
        camera_selected: u16,
        camera_rejected: u16,
        flags: u8,
    },
}
fn put_bins(out: &mut Vec<u8>, bins: &[Option<u8>]) {
    out.push(bins.len() as u8);
    for group in bins.chunks(8) {
        out.push(
            group
                .iter()
                .enumerate()
                .fold(0, |mask, (i, v)| mask | (u8::from(v.is_some()) << i)),
        );
    }
    out.extend(bins.iter().map(|v| v.unwrap_or(0)));
}
fn read_bins(r: &mut super::Reader<'_>, max: usize) -> Option<Vec<Option<u8>>> {
    let n = r.u8()? as usize;
    if n > max {
        return None;
    }
    let masks = (0..n.div_ceil(8))
        .map(|_| r.u8())
        .collect::<Option<Vec<_>>>()?;
    if n % 8 != 0 && masks.last().is_some_and(|m| *m >> (n % 8) != 0) {
        return None;
    }
    (0..n)
        .map(|i| {
            let code = r.u8()?;
            let valid = masks[i / 8] & (1 << (i % 8)) != 0;
            if !valid && code != 0 {
                return None;
            }
            Some(valid.then_some(code))
        })
        .collect()
}
fn put_compressed_bins(out: &mut Vec<u8>, bins: &[Option<u8>]) {
    let mut packed = vec![0];
    put_bins(&mut packed, bins);
    let mut rle = vec![1, bins.len() as u8];
    let mut at = 0;
    while at < bins.len() {
        let value = bins[at];
        let start = at;
        while at < bins.len() && bins[at] == value {
            at += 1;
        }
        rle.extend([
            (at - start) as u8,
            u8::from(value.is_some()),
            value.unwrap_or(0),
        ]);
    }
    out.extend(if rle.len() < packed.len() {
        rle
    } else {
        packed
    });
}
fn read_compressed_bins(r: &mut super::Reader<'_>) -> Option<Vec<Option<u8>>> {
    match r.u8()? {
        0 => read_bins(r, CHUNK_BINS),
        1 => {
            let n = r.u8()? as usize;
            if n == 0 || n > CHUNK_BINS {
                return None;
            }
            let mut bins = Vec::with_capacity(n);
            while bins.len() < n {
                let count = r.u8()? as usize;
                let valid = r.u8()?;
                let code = r.u8()?;
                if count == 0 || count + bins.len() > n || valid > 1 || (valid == 0 && code != 0) {
                    return None;
                }
                let value = (valid == 1).then_some(code);
                if bins.last() == Some(&value) {
                    return None;
                }
                bins.extend(std::iter::repeat_n(value, count));
            }
            Some(bins)
        }
        _ => None,
    }
}
impl Report {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![TAG];
        match self {
            Self::Fortnite {
                switch,
                id,
                start,
                flags,
                bins,
            } => {
                assert!(bins.len() <= CHUNK_BINS && *start as usize + bins.len() <= RUN_BINS);
                b.extend([0, *switch]);
                b.extend(id.to_le_bytes());
                b.extend(start.to_le_bytes());
                b.push(*flags);
                put_bins(&mut b, bins);
            }
            Self::CameraCandidate {
                switch,
                port,
                peer,
                relevant,
                offered,
                received,
            } => {
                assert_eq!(offered.len(), SLICE_END - SLICE_START);
                assert_eq!(offered.len(), received.len());
                b.extend([1, *switch]);
                b.extend(port.to_le_bytes());
                b.extend([*peer, u8::from(*relevant)]);
                put_bins(&mut b, offered);
                put_bins(&mut b, received);
            }
            Self::Camera {
                from_switch,
                from_port,
                to_switch,
                to_port,
                flags,
                offered,
                received,
            } => {
                assert_eq!(offered.len(), SLICE_END - SLICE_START);
                assert_eq!(offered.len(), received.len());
                b.extend([2, *from_switch]);
                b.extend(from_port.to_le_bytes());
                b.push(*to_switch);
                b.extend(to_port.to_le_bytes());
                b.push(*flags);
                put_bins(&mut b, offered);
                put_bins(&mut b, received);
            }
            Self::CameraIp {
                switch,
                ip,
                flags,
                emitted,
                host_offered,
            } => {
                assert_eq!(emitted.len(), 100);
                assert_eq!(host_offered.len(), 100);
                let unavailable = emitted.iter().chain(host_offered).all(Option::is_none);
                b.extend([if unavailable { 5 } else { 4 }, *switch]);
                b.extend(ip.to_le_bytes());
                b.push(*flags);
                if !unavailable {
                    put_bins(&mut b, emitted);
                    put_bins(&mut b, host_offered);
                }
            }
            Self::CameraIpWindow {
                switch,
                ip,
                start,
                flags,
                emitted,
                host_offered,
            } => {
                assert!(!emitted.is_empty() && emitted.len() <= 100);
                assert_eq!(emitted.len(), host_offered.len());
                assert!(*start as usize + emitted.len() <= RUN_BINS);
                b.extend([6, *switch]);
                b.extend(ip.to_le_bytes());
                b.extend(start.to_le_bytes());
                b.push(*flags);
                put_bins(&mut b, emitted);
                put_bins(&mut b, host_offered);
            }
            Self::ClassHistory {
                switch,
                port,
                direction,
                class,
                start,
                flags,
                total,
                bins,
            } => {
                assert!(
                    *direction < 2 && *class < 4 && !bins.is_empty() && bins.len() <= CHUNK_BINS
                );
                assert!(*start as usize + bins.len() <= RUN_BINS);
                b.extend([7, *switch]);
                b.extend(port.to_le_bytes());
                b.extend([*direction, *class]);
                b.extend(start.to_le_bytes());
                b.push(*flags);
                b.extend(total.to_le_bytes());
                put_compressed_bins(&mut b, bins);
            }
            Self::End {
                switch,
                cutoff,
                selected,
                rejected,
                camera_selected,
                camera_rejected,
                flags,
            } => {
                b.extend([3, *switch]);
                b.extend(cutoff.to_le_bytes());
                b.extend(selected.to_le_bytes());
                b.extend(rejected.to_le_bytes());
                b.extend(camera_selected.to_le_bytes());
                b.extend(camera_rejected.to_le_bytes());
                b.push(*flags);
            }
        }
        b
    }
    pub(super) fn read(r: &mut super::Reader<'_>) -> Option<Self> {
        Some(match r.u8()? {
            0 => {
                let switch = r.u8()?;
                let id = r.u16()?;
                let start = r.u16()?;
                let flags = r.u8()?;
                let bins = read_bins(r, CHUNK_BINS)?;
                if flags & !(FINAL | TRUNCATED | INCOMPLETE) != 0
                    || start as usize + bins.len() > RUN_BINS
                    || bins.is_empty()
                {
                    return None;
                }
                Self::Fortnite {
                    switch,
                    id,
                    start,
                    flags,
                    bins,
                }
            }
            1 => {
                let switch = r.u8()?;
                let port = r.u16()?;
                let peer = r.u8()?;
                let relevant = r.u8()?;
                let offered = read_bins(r, 100)?;
                let received = read_bins(r, 100)?;
                if relevant > 1 || offered.len() != 100 || received.len() != 100 {
                    return None;
                }
                Self::CameraCandidate {
                    switch,
                    port,
                    peer,
                    relevant: relevant == 1,
                    offered,
                    received,
                }
            }
            2 => {
                let from_switch = r.u8()?;
                let from_port = r.u16()?;
                let to_switch = r.u8()?;
                let to_port = r.u16()?;
                let flags = r.u8()?;
                let offered = read_bins(r, 100)?;
                let received = read_bins(r, 100)?;
                if flags & !(FINAL | TRUNCATED | INCOMPLETE) != 0
                    || offered.len() != 100
                    || received.len() != 100
                {
                    return None;
                }
                Self::Camera {
                    from_switch,
                    from_port,
                    to_switch,
                    to_port,
                    flags,
                    offered,
                    received,
                }
            }
            3 => {
                let switch = r.u8()?;
                let cutoff = r.u16()?;
                let selected = r.u16()?;
                let rejected = r.u16()?;
                let camera_selected = r.u16()?;
                let camera_rejected = r.u16()?;
                let flags = r.u8()?;
                if cutoff as usize > RUN_BINS || flags & !(FINAL | TRUNCATED | INCOMPLETE) != 0 {
                    return None;
                }
                Self::End {
                    switch,
                    cutoff,
                    selected,
                    rejected,
                    camera_selected,
                    camera_rejected,
                    flags,
                }
            }
            4 => {
                let switch = r.u8()?;
                let ip = r.u32()?;
                let flags = r.u8()?;
                let emitted = read_bins(r, 100)?;
                let host_offered = read_bins(r, 100)?;
                if flags & !(FINAL | TRUNCATED | INCOMPLETE) != 0
                    || emitted.len() != 100
                    || host_offered.len() != 100
                {
                    return None;
                }
                Self::CameraIp {
                    switch,
                    ip,
                    flags,
                    emitted,
                    host_offered,
                }
            }
            5 => {
                let switch = r.u8()?;
                let ip = r.u32()?;
                let flags = r.u8()?;
                if flags & !(FINAL | TRUNCATED | INCOMPLETE) != 0 {
                    return None;
                }
                Self::CameraIp {
                    switch,
                    ip,
                    flags,
                    emitted: vec![None; 100],
                    host_offered: vec![None; 100],
                }
            }
            6 => {
                let switch = r.u8()?;
                let ip = r.u32()?;
                let start = r.u16()?;
                let flags = r.u8()?;
                let emitted = read_bins(r, 100)?;
                let host_offered = read_bins(r, 100)?;
                if flags & !(FINAL | TRUNCATED | INCOMPLETE) != 0
                    || emitted.is_empty()
                    || emitted.len() != host_offered.len()
                    || start as usize + emitted.len() > RUN_BINS
                {
                    return None;
                }
                Self::CameraIpWindow {
                    switch,
                    ip,
                    start,
                    flags,
                    emitted,
                    host_offered,
                }
            }
            7 => {
                let switch = r.u8()?;
                let port = r.u16()?;
                let direction = r.u8()?;
                let class = r.u8()?;
                let start = r.u16()?;
                let flags = r.u8()?;
                let total = u64::from_le_bytes(r.take::<8>()?);
                let bins = read_compressed_bins(r)?;
                if direction > 1
                    || class > 3
                    || flags & !(FINAL | TRUNCATED | INCOMPLETE) != 0
                    || bins.is_empty()
                    || start as usize + bins.len() > RUN_BINS
                    || (bins.iter().all(Option::is_none) && total != 0)
                {
                    return None;
                }
                Self::ClassHistory {
                    switch,
                    port,
                    direction,
                    class,
                    start,
                    flags,
                    total,
                    bins,
                }
            }
            _ => return None,
        })
    }
}

#[derive(Default)]
struct Channel {
    previous: Option<u64>,
    bins: Vec<Option<u8>>,
    seconds: Vec<Option<u64>>,
    sum: u64,
    valid_bins: usize,
}
impl Channel {
    fn observe(
        &mut self,
        tick: usize,
        previous_tick: usize,
        cumulative: Option<u64>,
    ) -> Option<u64> {
        let delta = if tick == previous_tick + 1 {
            cumulative
                .zip(self.previous.or((tick == 1).then_some(0)))
                .and_then(|(now, old)| now.checked_sub(old))
        } else {
            None
        };
        self.previous = cumulative;
        self.bins.resize(tick, None);
        self.bins[tick - 1] = delta.map(bursts::encode_count);
        // A gap invalidates *all* crossed seconds, including a partially seen one.
        if previous_tick / 10 != (tick - 1) / 10 {
            self.sum = 0;
            self.valid_bins = 0;
        }
        if let Some(n) = delta {
            self.sum = self.sum.saturating_add(n);
            self.valid_bins += 1;
        }
        self.seconds.resize(tick / 10, None);
        if tick % 10 == 0 {
            self.seconds[tick / 10 - 1] = (self.valid_bins == 10).then_some(self.sum);
            self.sum = 0;
            self.valid_bins = 0;
        }
        delta
    }
}
/// Nine covered quiet bins, between immediately adjacent covered ten-bin
/// windows containing at least twenty exact UDP packets each. Either activity
/// window may include covered quiet padding. Search historical windows as well
/// as the latest so later missing samples cannot erase an earlier qualification.
fn first_pause(bins: &[Option<u64>]) -> Option<(usize, usize)> {
    let active = |window: &[Option<u64>]| {
        window
            .iter()
            .try_fold(0u128, |sum, n| n.map(|n| sum + n as u128))
            .is_some_and(|sum| sum >= 20)
    };
    let mut i = 0;
    while i < bins.len() {
        if bins[i] != Some(0) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bins.len() && bins[i] == Some(0) {
            i += 1;
        }
        // Activity windows can overlap the quiet run by up to nine bins;
        // a full ten-bin overlap would contain no active packets. This bounds
        // the search to at most100 window pairs per zero run.
        for left in start.max(10)..=i.saturating_sub(9).min(start + 9) {
            if !active(&bins[left - 10..left]) {
                continue;
            }
            for right in (left + 9).max(i.saturating_sub(9))..=i.min(bins.len().saturating_sub(10))
            {
                if active(&bins[right..right + 10]) {
                    return Some((left, right + 10));
                }
            }
        }
    }
    None
}
#[cfg(test)]
fn fortnite(bins: &[Option<u64>]) -> bool {
    first_pause(bins).is_some()
}
fn camera(seconds: &[Option<u64>]) -> bool {
    seconds.windows(10).any(|w| {
        let Some(counts) = w.iter().copied().collect::<Option<Vec<_>>>() else {
            return false;
        };
        if counts.contains(&0) {
            return false;
        }
        let total: u128 = counts.iter().map(|n| *n as u128).sum();
        if total < 200 {
            return false;
        }
        // Exact integer inequality: population stddev < 0.3 * mean.
        // Bounded saturation conservatively rejects pathological u64 values.
        let squared: u128 = counts
            .iter()
            .map(|n| (*n as u128).saturating_mul(*n as u128))
            .fold(0, u128::saturating_add);
        let lhs = squared.saturating_mul(1000);
        let rhs = total.saturating_mul(total).saturating_mul(109);
        lhs < rhs && lhs != u128::MAX && rhs != u128::MAX
    })
}
#[derive(Default)]
struct Source {
    udp: Channel,
    udp_exact: Vec<Option<u64>>,
    tcp: Channel,
    selected: bool,
    rejected: bool,
    camera: bool,
    routes: u64,
    cursor: usize,
    sample_end: usize,
    sample_truncated: bool,
}
#[derive(Default)]
struct Link {
    offered: Channel,
    received: Channel,
    peer: Option<u8>,
    relevant: bool,
    emitted: bool,
}
#[derive(Default)]
struct IpHistory {
    emitted: Channel,
    host_offered: Channel,
    emitted_record: bool,
    reference_record: bool,
}
#[derive(Default)]
pub struct State {
    sources: BTreeMap<u16, Source>,
    links: BTreeMap<u16, Link>,
    tick: usize,
    rejected: u16,
    selected: usize,
    ended: bool,
    source_overflow: bool,
    link_overflow: bool,
    ips: BTreeMap<u32, IpHistory>,
    ip_tick: usize,
    ip_overflow: bool,
    rejected_ips: BTreeSet<u32>,
    next_source: u16,
    reserved_ips: BTreeSet<u32>,
}
impl State {
    /// Reserve at most two stable camera identities for the early [1,6) sample.
    /// Call at every observation switch as soon as binding is known. Late calls
    /// preserve any actually observed history, and missing bins stay missing.
    pub fn reserve_camera_ips(&mut self, ips: &[u32]) {
        for ip in ips.iter().copied().collect::<BTreeSet<_>>() {
            if self.reserved_ips.contains(&ip) || self.reserved_ips.len() < 2 {
                self.reserved_ips.insert(ip);
                if self.ips.len() < MAX_SELECTED {
                    self.ips.entry(ip).or_default();
                }
            }
        }
    }
    /// Behavior-qualified aggregate source slots, in deterministic ID order.
    /// Integration resolves their observed full source IPs before installing the
    /// bounded per-IP observation counters. A slot is not itself an IP identity.
    pub fn camera_sources(&self) -> Vec<u16> {
        self.sources
            .iter()
            .filter_map(|(&id, s)| s.camera.then_some(id))
            .collect()
    }
    /// (qualified source slot, exact packets in its latest qualifying ten-second
    /// window). Ranking remains the caller's explicit policy; IDs are tie-breaks.
    pub fn camera_candidates(&self) -> Vec<(u16, u64)> {
        self.sources
            .iter()
            .filter_map(|(&id, s)| {
                s.tcp
                    .seconds
                    .windows(10)
                    .rev()
                    .find(|w| camera(w))
                    .map(|w| (id, w.iter().flatten().copied().fold(0, u64::saturating_add)))
            })
            .collect()
    }
    /// `tick` is the shared simulation-time boundary (now_ns / 100 ms).
    /// Duplicate/old snapshots are ignored. Missing arrays must be passed as None.
    pub fn observe(&mut self, tick: u16, sources: &[SourceSample], links: &[LinkSample]) {
        if tick as usize > RUN_BINS {
            return;
        }
        let tick = tick as usize;
        if tick <= self.tick || self.ended {
            return;
        }
        // Stable identity order determines simultaneous selection, independent of
        // input iteration order. Existing picks remain selected until final drain.
        let inputs: BTreeMap<_, _> = sources.iter().map(|s| (s.id, s)).collect();
        for &id in inputs.keys() {
            if self.sources.len() < MAX_SOURCES || self.sources.contains_key(&id) {
                self.sources.entry(id).or_default();
            } else {
                self.source_overflow = true;
            }
        }
        for (&id, s) in &mut self.sources {
            let input = inputs.get(&id);
            let delta = s.udp.observe(tick, self.tick, input.and_then(|x| x.udp));
            s.udp_exact.resize(tick, None);
            s.udp_exact[tick - 1] = delta;
            s.tcp.observe(tick, self.tick, input.and_then(|x| x.tcp));
            if let Some(input) = input {
                s.routes |= input.route_ports;
            }
            if let Some((pause, recovered)) = (!s.selected && !s.rejected)
                .then(|| first_pause(&s.udp_exact))
                .flatten()
            {
                if self.selected < MAX_SELECTED {
                    s.selected = true;
                    // Center on the first qualifying quiet interval, then shift
                    // right if required to retain its observed recovery. Clamp
                    // to the production [0,39) interval, never wait twenty
                    // additional seconds after a late selection.
                    s.cursor = pause
                        .saturating_sub(FORTNITE_BINS / 2)
                        .max(recovered.saturating_sub(FORTNITE_BINS))
                        .min(MEASUREMENT_END - FORTNITE_BINS);
                    s.sample_end = s.cursor + FORTNITE_BINS;
                    s.sample_truncated =
                        pause.saturating_sub(10) < s.cursor || recovered > s.sample_end;
                    self.selected += 1;
                } else {
                    s.rejected = true;
                    self.rejected = self.rejected.saturating_add(1);
                }
            }
            if tick % 10 == 0 {
                s.camera |= camera(&s.tcp.seconds);
            }
        }
        let inputs: BTreeMap<_, _> = links.iter().map(|s| (s.port, s)).collect();
        for &port in inputs.keys() {
            if self.links.len() < MAX_LINKS || self.links.contains_key(&port) {
                self.links.entry(port).or_default();
            } else {
                self.link_overflow = true;
            }
        }
        for (&port, l) in &mut self.links {
            let input = inputs.get(&port);
            l.offered
                .observe(tick, self.tick, input.and_then(|x| x.offered));
            l.received
                .observe(tick, self.tick, input.and_then(|x| x.received));
            if let Some(peer) = input.and_then(|x| x.peer_switch) {
                l.peer = Some(peer);
            }
            l.relevant |= port < 64
                && self
                    .sources
                    .values()
                    .any(|s| s.camera && s.routes & (1 << port) != 0);
        }
        self.tick = tick;
    }
    /// Observe selected camera source-IP counters independently of app/route
    /// selection. Call once per tick, including an empty slice on missing data.
    /// First late-installed counters establish a baseline, never attribute prior
    /// packets to a bin. Deterministic admission bounds memory to twelve IPs.
    pub fn observe_ips(&mut self, tick: u16, samples: &[IpSample]) {
        if tick as usize > RUN_BINS {
            return;
        }
        let tick = tick as usize;
        if tick <= self.ip_tick || self.ended {
            return;
        }
        let samples: BTreeMap<_, _> = samples.iter().map(|s| (s.ip, s)).collect();
        for &ip in samples.keys() {
            if self.ips.len() < MAX_SELECTED || self.ips.contains_key(&ip) {
                self.ips.entry(ip).or_default();
            } else {
                self.ip_overflow = true;
                if self.rejected_ips.len() < MAX_SOURCES {
                    self.rejected_ips.insert(ip);
                }
            }
        }
        for (&ip, h) in &mut self.ips {
            let s = samples.get(&ip);
            h.emitted
                .observe(tick, self.ip_tick, s.and_then(|s| s.emitted));
            h.host_offered
                .observe(tick, self.ip_tick, s.and_then(|s| s.host_offered));
        }
        self.ip_tick = tick;
    }
    /// Bounded backlog-first chunks. Call every report slot and every final-drain
    /// tick with the available payload budget. Repeated calls drain more backlog.
    /// Camera candidates are sent after 25 s; the logger chooses directed links.
    pub fn drain(&mut self, switch: u8, byte_budget: usize, final_drain: bool) -> Vec<Report> {
        if self.ended {
            return vec![];
        }
        let mut out = vec![];
        let mut left = byte_budget;
        // Rotate across calls too: a one-chunk report budget must not let an
        // always-active low-ID source starve later selected sources.
        loop {
            let mut progress = false;
            let pivot = self.next_source;
            let ids: Vec<_> = self
                .sources
                .range(pivot..)
                .chain(self.sources.range(..pivot))
                .map(|(&id, _)| id)
                .collect();
            for id in ids {
                let s = self.sources.get_mut(&id).unwrap();
                let available_end = self.tick.min(s.sample_end);
                if !s.selected || s.cursor >= available_end {
                    continue;
                }
                let end = (s.cursor + CHUNK_BINS).min(available_end);
                let bins = s.udp.bins[s.cursor..end].to_vec();
                let flags = if bins.contains(&None) { INCOMPLETE } else { 0 }
                    | if s.sample_truncated || (final_drain && self.tick < s.sample_end) {
                        TRUNCATED
                    } else {
                        0
                    }
                    | if end == s.sample_end || (final_drain && end == available_end) {
                        FINAL
                    } else {
                        0
                    };
                let r = Report::Fortnite {
                    switch,
                    id,
                    start: s.cursor as u16,
                    flags,
                    bins,
                };
                let size = r.encode().len();
                if size <= left {
                    left -= size;
                    out.push(r);
                    s.cursor = end;
                    self.next_source = id.wrapping_add(1);
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        if self.ip_tick >= REFERENCE_END || final_drain {
            for &ip in &self.reserved_ips {
                let Some(h) = self.ips.get_mut(&ip) else {
                    continue;
                };
                if h.reference_record {
                    continue;
                }
                let slice = |c: &Channel| {
                    (REFERENCE_START..REFERENCE_END)
                        .map(|i| c.bins.get(i).copied().flatten())
                        .collect::<Vec<_>>()
                };
                let emitted = slice(&h.emitted);
                let host_offered = slice(&h.host_offered);
                let flags = FINAL
                    | if emitted.contains(&None) || host_offered.contains(&None) {
                        INCOMPLETE
                    } else {
                        0
                    }
                    | if self.ip_tick < REFERENCE_END {
                        TRUNCATED
                    } else {
                        0
                    };
                let r = Report::CameraIpWindow {
                    switch,
                    ip,
                    start: REFERENCE_START as u16,
                    flags,
                    emitted,
                    host_offered,
                };
                let size = r.encode().len();
                if size <= left {
                    left -= size;
                    out.push(r);
                    h.reference_record = true;
                }
            }
        }
        if self.tick.max(self.ip_tick) >= SLICE_END || final_drain {
            for (&ip, h) in &mut self.ips {
                if h.emitted_record {
                    continue;
                }
                let slice = |c: &Channel| {
                    (SLICE_START..SLICE_END)
                        .map(|i| c.bins.get(i).copied().flatten())
                        .collect::<Vec<_>>()
                };
                let emitted = slice(&h.emitted);
                let host_offered = slice(&h.host_offered);
                let flags = FINAL
                    | if emitted.contains(&None) || host_offered.contains(&None) {
                        INCOMPLETE
                    } else {
                        0
                    };
                let r = Report::CameraIp {
                    switch,
                    ip,
                    flags,
                    emitted,
                    host_offered,
                };
                let size = r.encode().len();
                if size <= left {
                    left -= size;
                    out.push(r);
                    h.emitted_record = true;
                }
            }
            for (&port, l) in &mut self.links {
                if l.emitted {
                    continue;
                }
                let slice = |c: &Channel| {
                    (SLICE_START..SLICE_END)
                        .map(|i| c.bins.get(i).copied().flatten())
                        .collect()
                };
                let r = Report::CameraCandidate {
                    switch,
                    port,
                    peer: l.peer.unwrap_or(UNKNOWN_PEER),
                    relevant: l.relevant,
                    offered: slice(&l.offered),
                    received: slice(&l.received),
                };
                let size = r.encode().len();
                if size <= left {
                    left -= size;
                    out.push(r);
                    l.emitted = true;
                }
            }
        }
        if final_drain
            && self
                .sources
                .values()
                .all(|s| !s.selected || s.cursor == self.tick.min(s.sample_end))
            && self.links.values().all(|l| l.emitted)
            && self.ips.values().all(|h| h.emitted_record)
            && self
                .reserved_ips
                .iter()
                .all(|ip| self.ips.get(ip).is_some_and(|h| h.reference_record))
        {
            let truncated = self
                .sources
                .values()
                .any(|s| s.selected && (self.tick < s.sample_end || s.sample_truncated));
            let r = self.end_record(switch, truncated);
            let size = r.encode().len();
            if size <= left {
                out.push(r);
                self.ended = true;
            }
        }
        out
    }
    /// Last-chance final record explicitly marks remaining backlog as truncated.
    /// Caller must reserve this tiny record and distinguish log-cap truncation too.
    pub fn finish(&mut self, switch: u8) -> Option<Report> {
        if self.ended {
            return None;
        }
        let truncated = self.sources.values().any(|s| {
            s.selected
                && (s.cursor < self.tick.min(s.sample_end)
                    || self.tick < s.sample_end
                    || s.sample_truncated)
        }) || self.links.values().any(|l| !l.emitted)
            || self.ips.values().any(|h| !h.emitted_record)
            || self
                .reserved_ips
                .iter()
                .any(|ip| !self.ips.get(ip).is_some_and(|h| h.reference_record));
        self.ended = true;
        Some(self.end_record(switch, truncated))
    }
    fn end_record(&self, switch: u8, truncated: bool) -> Report {
        Report::End {
            switch,
            cutoff: self.tick.max(self.ip_tick) as u16,
            selected: self.selected as u16,
            rejected: self.rejected,
            camera_selected: self.ips.len() as u16,
            camera_rejected: self.rejected_ips.len() as u16,
            flags: FINAL
                | if truncated { TRUNCATED } else { 0 }
                | if self.source_overflow
                    || self.link_overflow
                    || self.ip_overflow
                    || self.tick.max(self.ip_tick) < RUN_BINS
                {
                    INCOMPLETE
                } else {
                    0
                },
        }
    }
}

/// Mutually exclusive attachment classes: 0 other, 1 TCP data, 2 UDP data,
/// 3 ACK. Direction 0 is app ingress; 1 is destination-host queue offer.
#[derive(Clone, Debug)]
pub struct ClassSample {
    pub port: u16,
    pub direction: u8,
    pub class: u8,
    pub packets: Option<u64>,
}
struct ClassChannel {
    previous: Option<u64>,
    exact: Vec<Option<u64>>,
    cursor: usize,
}
impl Default for ClassChannel {
    fn default() -> Self {
        Self {
            previous: None,
            exact: vec![None; SYNC_END - SYNC_START],
            cursor: SYNC_START,
        }
    }
}
/// Two attachments, eight directional classes each, fixed [18,28) sample.
/// Missing calls and missing/reset counters invalidate deltas. A late initial
/// counter establishes a baseline without attributing its entire value to a bin.
#[derive(Default)]
pub struct ClassState {
    ports: BTreeSet<u16>,
    channels: BTreeMap<(u16, u8, u8), ClassChannel>,
    tick: usize,
    next_channel: usize,
}
impl ClassState {
    /// Bind the explicit two attachment ports before capture, including when
    /// counters are unavailable, so unknown histories are still represented.
    pub fn select_ports(&mut self, ports: &[u16]) {
        for port in ports.iter().copied().collect::<BTreeSet<_>>() {
            if self.ports.contains(&port) || self.ports.len() < 2 {
                self.ports.insert(port);
                for direction in 0..2 {
                    for class in 0..4 {
                        self.channels.entry((port, direction, class)).or_default();
                    }
                }
            }
        }
    }
    pub fn observe(&mut self, tick: u16, samples: &[ClassSample]) {
        let tick = tick as usize;
        if tick <= self.tick || tick > RUN_BINS || self.tick >= SYNC_END {
            return;
        }
        let inputs: BTreeMap<_, _> = samples
            .iter()
            .filter(|s| s.direction < 2 && s.class < 4)
            .map(|s| ((s.port, s.direction, s.class), s.packets))
            .collect();
        for (key, channel) in &mut self.channels {
            let now = inputs.get(key).copied().flatten();
            let delta = if tick == self.tick + 1 {
                now.zip(channel.previous)
                    .and_then(|(n, p)| n.checked_sub(p))
            } else {
                None
            };
            if tick > SYNC_START && tick <= SYNC_END {
                channel.exact[tick - SYNC_START - 1] = delta;
            }
            channel.previous = now;
        }
        self.tick = tick;
    }
    /// Emit complete 20-bin chunks through ordinary report batches. Final drain
    /// pads the nominal window with explicit missing bins and marks truncation.
    pub fn drain(&mut self, switch: u8, byte_budget: usize, final_drain: bool) -> Vec<Report> {
        let keys: Vec<_> = self.channels.keys().copied().collect();
        if keys.is_empty() {
            return vec![];
        }
        let mut out = Vec::new();
        let mut left = byte_budget;
        loop {
            let mut progress = false;
            let pivot = self.next_channel;
            for offset in 0..keys.len() {
                let index = (pivot + offset) % keys.len();
                let (port, direction, class) = keys[index];
                let channel = self.channels.get_mut(&keys[index]).unwrap();
                let end = (channel.cursor + CHUNK_BINS).min(SYNC_END);
                if channel.cursor >= SYNC_END || (!final_drain && end > self.tick) {
                    continue;
                }
                let mut total = 0u64;
                let mut bins = Vec::new();
                for value in &channel.exact[channel.cursor - SYNC_START..end - SYNC_START] {
                    // Never silently saturate an allegedly exact total. A
                    // pathological overflow becomes an explicitly missing bin.
                    let covered = value.and_then(|n| {
                        total.checked_add(n).map(|sum| {
                            total = sum;
                            n
                        })
                    });
                    bins.push(covered.map(bursts::encode_count));
                }
                let flags = if end == SYNC_END { FINAL } else { 0 }
                    | if bins.contains(&None) { INCOMPLETE } else { 0 }
                    | if final_drain && self.tick < end {
                        TRUNCATED
                    } else {
                        0
                    };
                let r = Report::ClassHistory {
                    switch,
                    port,
                    direction,
                    class,
                    start: channel.cursor as u16,
                    flags,
                    total,
                    bins,
                };
                let size = r.encode().len();
                if size <= left {
                    left -= size;
                    out.push(r);
                    channel.cursor = end;
                    self.next_channel = (index + 1) % keys.len();
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        out
    }
    pub fn pending(&self) -> bool {
        self.channels.values().any(|c| c.cursor < SYNC_END)
    }
}

/// Candidates are deliberately network-only. At finalization choose at most 12
/// directed links by stable endpoint order. Unresolved/ambiguous remote ports
/// retain an explicit missing receive half; no fabricated topology or counts.
#[derive(Default)]
pub struct Collector {
    candidates: BTreeMap<(u8, u16), Report>,
    done: bool,
}
impl Collector {
    pub fn accept(&mut self, r: Report) {
        if self.done {
            return;
        }
        if let Report::CameraCandidate { switch, port, .. } = r {
            // Conflicting retries invalidate coverage instead of silently choosing.
            if let Some(old) = self.candidates.get_mut(&(switch, port)) {
                if *old != r {
                    if let Report::CameraCandidate {
                        offered, received, ..
                    } = old
                    {
                        offered.fill(None);
                        received.fill(None);
                    }
                }
            } else if self.candidates.len() < MAX_LINKS * 256 {
                self.candidates.insert((switch, port), r);
            }
        }
    }
    pub fn finish(&mut self) -> Vec<Report> {
        if self.done {
            return vec![];
        };
        self.done = true;
        let eligible: Vec<_> = self
            .candidates
            .values()
            .filter(|r| matches!(r, Report::CameraCandidate { relevant: true, .. }))
            .collect();
        let truncated = eligible.len() > MAX_SELECTED;
        eligible.into_iter().take(MAX_SELECTED).map(|r| {
            let Report::CameraCandidate{switch,port,peer,offered,..}=r else{unreachable!()};
            let far:Vec<_>=self.candidates.values().filter(|x|matches!(x,Report::CameraCandidate{switch:s,peer:p,..} if *s==*peer && *p==*switch && *peer!=UNKNOWN_PEER)).collect();
            let (to_port,received)=if far.len()==1 {
                let Report::CameraCandidate{port,received,..}=far[0] else{unreachable!()};(*port,received.clone())
            } else {(u16::MAX,vec![None;100])};
            let flags=FINAL|if truncated{TRUNCATED}else{0}|if offered.contains(&None)||received.contains(&None){INCOMPLETE}else{0};
            Report::Camera{from_switch:*switch,from_port:*port,to_switch:*peer,to_port,flags,offered:offered.clone(),received}
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(id: u16, tcp: u64, udp: u64) -> SourceSample {
        SourceSample {
            id,
            tcp: Some(tcp),
            udp: Some(udp),
            route_ports: 1,
        }
    }
    fn records(state: &mut State) -> Vec<Report> {
        state.drain(1, 100_000, true)
    }
    #[test]
    fn codec_roundtrip_truncation_zero_missing_and_large_counts() {
        let bins = vec![
            Some(bursts::encode_count(0)),
            None,
            Some(bursts::encode_count(256)),
            Some(bursts::encode_count(10000)),
            Some(bursts::encode_count(u64::MAX)),
        ];
        let report = Report::Fortnite {
            switch: 2,
            id: 349,
            start: 300,
            flags: INCOMPLETE,
            bins,
        };
        let bytes = report.encode();
        assert_eq!(
            Report::read(&mut crate::Reader { b: &bytes, at: 1 }),
            Some(report)
        );
        for cut in 1..bytes.len() {
            assert!(
                Report::read(&mut crate::Reader {
                    b: &bytes[..cut],
                    at: 1
                })
                .is_none()
            );
        }
        for n in [0, 1, 255, 256, 10000, u64::MAX] {
            let c = bursts::encode_count(n);
            assert!(bursts::lower(c) <= n);
            if c < 255 {
                assert!(n < bursts::lower(c + 1));
            }
        }
    }
    #[test]
    fn every_wire_kind_roundtrips_through_shared_network_log_decoder() {
        let bins = vec![Some(bursts::encode_count(600)); 100];
        let reports = vec![
            Report::Fortnite {
                switch: 1,
                id: 100,
                start: 380,
                flags: FINAL,
                bins: bins[..20].to_vec(),
            },
            candidate(1, 0, 2, true, 33, 34),
            Report::Camera {
                from_switch: 1,
                from_port: 0,
                to_switch: 2,
                to_port: 3,
                flags: FINAL,
                offered: bins.clone(),
                received: bins.clone(),
            },
            Report::CameraIp {
                switch: 2,
                ip: 0x12345678,
                flags: INCOMPLETE,
                emitted: vec![None; 100],
                host_offered: bins,
            },
            Report::End {
                switch: 1,
                cutoff: 390,
                selected: 12,
                rejected: 1,
                camera_selected: 8,
                camera_rejected: 3,
                flags: FINAL | INCOMPLETE,
            },
        ];
        let mut reports = reports;
        reports.push(Report::CameraIp {
            switch: 3,
            ip: 0x12345678,
            flags: FINAL | INCOMPLETE,
            emitted: vec![None; 100],
            host_offered: vec![None; 100],
        });
        assert_eq!(reports.last().unwrap().encode().len(), 8);
        for r in reports {
            let record = crate::Record::Fine(r.clone());
            let b = record.encode();
            assert_eq!(b, r.encode());
            assert_eq!(crate::Record::decode(&b), vec![record]);
            for cut in 0..b.len() {
                assert_eq!(crate::Record::decode_with_consumed(&b[..cut]), (vec![], 0));
            }
        }
    }
    #[test]
    fn exact_rules_and_near_misses() {
        let qualified = [vec![Some(2); 10], vec![Some(0); 9], vec![Some(2); 10]].concat();
        assert!(fortnite(&qualified));
        for a in [
            vec![Some(20); 4],
            vec![Some(20), Some(20), Some(0)],
            vec![Some(20), None, Some(20)],
            vec![Some(19), Some(0), Some(20)],
        ] {
            assert!(!fortnite(&a));
        }
        assert!(camera(&[Some(20); 10]));
        assert!(!camera(&[Some(19); 10]));
        assert!(!camera(
            &(0..10)
                .map(|i| Some(if i % 2 == 0 { 14 } else { 26 }))
                .collect::<Vec<_>>()
        ));
        assert!(camera(
            &(0..10)
                .map(|i| Some(if i % 2 == 0 { 15 } else { 25 }))
                .collect::<Vec<_>>()
        ));
        assert!(!camera(
            &(0..20)
                .map(|i| Some(if i % 4 == 3 { 0 } else { 30 }))
                .collect::<Vec<_>>()
        ));
        assert!(!camera(&[Some(20); 9]));
        let mut late = vec![Some(0); 18];
        late.extend([Some(20); 10]);
        assert!(camera(&late));
        let mut stopped = vec![Some(20); 18];
        stopped.extend([Some(0); 10]);
        assert!(camera(&stopped));
        // Values straddling logarithmic thresholds remain an exact selection.
        assert!(!fortnite(&[Some(19), Some(0), Some(20)]));
    }
    #[test]
    fn nine_bin_pause_crosses_seconds_and_preserves_exact_threshold_and_near_misses() {
        for phase in 0..10 {
            let mut bins = vec![Some(2); 10 + phase];
            bins.extend(vec![Some(0); 9]);
            bins.extend(vec![Some(2); 10]);
            assert!(fortnite(&bins), "phase {phase}");
            let mut state = State::default();
            let mut total = 0;
            for (i, n) in bins.iter().enumerate() {
                total += n.unwrap();
                state.observe(i as u16 + 1, &[source(100, 0, total)], &[]);
            }
            assert_eq!(
                state.selected, 1,
                "selection checks every100ms, phase {phase}"
            );
        }
        for quiet in [0, 1, 8] {
            assert!(!fortnite(
                &[vec![Some(2); 10], vec![Some(0); quiet], vec![Some(2); 10]].concat()
            ));
        }
        for quiet in [9, 10, 21] {
            assert!(fortnite(
                &[vec![Some(2); 10], vec![Some(0); quiet], vec![Some(2); 10]].concat()
            ));
        }
        let valid = [vec![Some(2); 10], vec![Some(0); 9], vec![Some(2); 10]].concat();
        for missing in [0, 9, 10, 14, 18, 19, 28] {
            let mut bins = valid.clone();
            bins[missing] = None;
            assert!(!fortnite(&bins));
        }
        for low in [0, 19] {
            let mut before = vec![Some(0); 10];
            before[9] = Some(low);
            assert!(!fortnite(
                &[before, vec![Some(0); 9], vec![Some(2); 10]].concat()
            ));
        }
        assert!(!fortnite(&[vec![Some(2); 10], vec![Some(0); 100]].concat()));
        assert!(!fortnite(&[vec![Some(0); 100], vec![Some(2); 10]].concat()));
        assert!(!fortnite(&valid[..28])); // Requires the complete following window.
    }
    #[test]
    fn final_burst_uses_only_observed_quiet_padding_and_selection_is_monotone() {
        let mut bins = vec![Some(0); 30];
        bins[9] = Some(20);
        bins[29] = Some(20);
        assert!(!fortnite(&bins[..29]));
        assert!(fortnite(&bins)); // No invented samples beyond the last burst.
        let mut s = State::default();
        let mut cumulative = 0;
        for (i, n) in bins.iter().enumerate() {
            cumulative += n.unwrap();
            s.observe(i as u16 + 1, &[source(100, 0, cumulative)], &[]);
        }
        assert_eq!(s.selected, 1);
        for tick in 31..=50 {
            bins.push(None);
            s.observe(tick, &[], &[]);
            assert!(fortnite(&bins));
            assert_eq!(s.selected, 1);
        }
        // Missing early samples can be outside the covered preceding window.
        let mut shifted = vec![Some(0); 31];
        shifted[0] = None;
        shifted[1] = Some(20);
        shifted[30] = Some(20);
        assert!(fortnite(&shifted));
        // Eight quiet bins remain insufficient even with activity padding.
        assert!(!fortnite(
            &[vec![Some(2); 10], vec![Some(0); 8], vec![Some(2); 10]].concat()
        ));
    }
    #[test]
    fn late_pick_retrospective_live_same_codec_bounded_chunks_and_missing() {
        let mut s = State::default();
        let mut total = 0;
        for tick in 1..=390 {
            let n = if (tick - 1) / 10 == 36 { 0 } else { 10000 };
            total += n;
            s.observe(tick, &[source(1, 0, total)], &[]);
        }
        let mut all = vec![];
        loop {
            let batch = s.drain(1, 70, true);
            if batch.is_empty() {
                break;
            }
            assert!(batch.iter().map(|x| x.encode().len()).sum::<usize>() <= 70);
            all.extend(batch);
        }
        let bins: Vec<_> = all
            .iter()
            .flat_map(|r| {
                if let Report::Fortnite { bins, .. } = r {
                    bins.clone()
                } else {
                    vec![]
                }
            })
            .collect();
        assert_eq!(bins.len(), 200);
        assert_eq!(bins[0], Some(bursts::encode_count(10000)));
        assert_eq!(bins[170], Some(0)); // Absolute bin 360, sample starts at 190.
        assert!(matches!(
            all.first(),
            Some(Report::Fortnite { start: 190, .. })
        ));
        assert!(
            all.iter()
                .any(|r| matches!(r,Report::End{flags,..} if flags&TRUNCATED==0))
        );
        let mut gap = State::default();
        gap.observe(1, &[source(1, 0, 100)], &[]);
        gap.observe(3, &[source(1, 0, 200)], &[]);
        gap.observe(4, &[source(1, 0, 300)], &[]);
        assert_eq!(
            gap.sources[&1].udp.bins,
            vec![
                Some(bursts::encode_count(100)),
                None,
                None,
                Some(bursts::encode_count(100))
            ]
        );
    }
    #[test]
    fn deterministic_selection_limit_and_final_truncation() {
        let mut a = State::default();
        let mut b = State::default();
        for tick in 1..=30 {
            let total = if tick <= 10 {
                tick as u64 * 2
            } else if tick <= 20 {
                20
            } else {
                20 + (tick as u64 - 20) * 2
            };
            let mut rows: Vec<_> = (0..15).map(|id| source(id, 0, total)).collect();
            a.observe(tick, &rows, &[]);
            rows.reverse();
            b.observe(tick, &rows, &[]);
        }
        assert_eq!(records(&mut a), records(&mut b));
        assert_eq!(a.selected, 12);
        assert_eq!(a.rejected, 3);
        let mut s = State::default();
        for tick in 1..=30 {
            s.observe(
                tick,
                &[source(
                    1,
                    0,
                    if tick <= 10 {
                        20
                    } else if tick <= 20 {
                        20
                    } else {
                        40
                    },
                )],
                &[],
            );
        }
        assert!(matches!(s.finish(1),Some(Report::End{flags,..}) if flags&TRUNCATED!=0));
        assert!(s.finish(1).is_none());
    }
    #[test]
    fn retries_old_callbacks_and_counter_resets_preserve_coverage() {
        let mut s = State::default();
        s.observe(1, &[source(1, 0, 5)], &[]);
        s.observe(1, &[source(1, 0, 1000)], &[]);
        s.observe(0, &[source(1, 0, 1000)], &[]);
        s.observe(2, &[source(1, 0, 10)], &[]);
        s.observe(3, &[source(1, 0, 1)], &[]); // Reset is not an enormous wrapped delta.
        s.observe(4, &[source(1, 0, 2)], &[]);
        s.observe(5, &[], &[]);
        s.observe(6, &[source(1, 0, 4)], &[]); // First recovered snapshot is baseline.
        s.observe(7, &[source(1, 0, 5)], &[]);
        assert_eq!(
            s.sources[&1].udp.bins,
            vec![
                Some(bursts::encode_count(5)),
                Some(bursts::encode_count(5)),
                None,
                Some(bursts::encode_count(1)),
                None,
                None,
                Some(bursts::encode_count(1))
            ]
        );
    }
    #[test]
    fn candidate_scores_are_exact_and_small_report_budgets_rotate() {
        let mut s = State::default();
        for tick in 1..=100 {
            let udp = if tick <= 10 {
                tick as u64 * 2
            } else if tick <= 20 {
                20
            } else {
                20 + (tick as u64 - 20) * 2
            };
            s.observe(
                tick,
                &[
                    source(10, tick as u64 * 256, udp),
                    source(11, tick as u64 * 257, udp),
                    source(12, tick as u64 * 258, udp),
                ],
                &[],
            );
        }
        assert_eq!(
            s.camera_candidates(),
            vec![(10, 25600), (11, 25700), (12, 25800)]
        );
        let mut ids = vec![];
        for _ in 0..3 {
            let rows = s.drain(1, 32, false);
            assert_eq!(rows.len(), 1);
            if let Report::Fortnite { id, .. } = rows[0] {
                ids.push(id);
            }
        }
        assert_eq!(ids, vec![10, 11, 12]);
    }
    #[test]
    fn live_and_retrospective_serialization_agree_and_postcutoff_is_ignored() {
        let (mut live, mut late) = (State::default(), State::default());
        let mut cumulative = 0;
        let mut streamed = vec![];
        for tick in 1..=400 {
            cumulative += if (tick - 1) / 10 == 1 { 0 } else { 256 };
            for s in [&mut live, &mut late] {
                s.observe(tick, &[source(1, 0, cumulative)], &[]);
            }
            if tick % 20 == 0 {
                streamed.extend(live.drain(1, 1000, false));
            }
        }
        live.observe(410, &[source(1, 0, u64::MAX)], &[]);
        assert_eq!(live.tick, 400);
        streamed.extend(records(&mut live));
        let retrospective = records(&mut late);
        let flatten = |rows: &[Report]| {
            rows.iter()
                .filter_map(|r| {
                    if let Report::Fortnite { bins, .. } = r {
                        Some(bins.clone())
                    } else {
                        None
                    }
                })
                .flatten()
                .collect::<Vec<_>>()
        };
        assert_eq!(flatten(&streamed), flatten(&retrospective));
        assert_eq!(flatten(&streamed).len(), 200);
    }
    #[test]
    fn ip_limit_reports_rejected_candidates_and_zero_is_not_missing() {
        let mut s = State::default();
        for tick in 1..=250 {
            s.observe(tick, &[], &[]);
            let samples = (0..15)
                .rev()
                .map(|ip| IpSample {
                    ip,
                    emitted: Some(tick as u64),
                    host_offered: Some(0),
                })
                .collect::<Vec<_>>();
            s.observe_ips(tick, &samples);
        }
        let rows = records(&mut s);
        assert_eq!(
            rows.iter()
                .filter(|r| matches!(r, Report::CameraIp { .. }))
                .count(),
            12
        );
        assert!(rows.iter().any(|r|matches!(r,Report::End{camera_selected:12,camera_rejected:3,flags,..} if flags&INCOMPLETE!=0)));
        for r in rows {
            if let Report::CameraIp {
                ip, host_offered, ..
            } = r
            {
                assert!(ip < 12);
                assert_eq!(host_offered, vec![Some(0); 100]);
            }
        }
    }
    fn candidate(switch: u8, port: u16, peer: u8, relevant: bool, send: u8, recv: u8) -> Report {
        Report::CameraCandidate {
            switch,
            port,
            peer,
            relevant,
            offered: vec![Some(send); 100],
            received: vec![Some(recv); 100],
        }
    }
    #[test]
    fn camera_joins_far_end_not_reverse_traffic_and_marks_missing() {
        let mut c = Collector::default();
        c.accept(candidate(1, 0, 2, true, 10, 11));
        c.accept(candidate(2, 3, 1, false, 20, 21));
        let r = c.finish();
        assert!(
            matches!(&r[0],Report::Camera{from_port:0,to_port:3,offered,received,..} if offered==&vec![Some(10);100] && received==&vec![Some(21);100])
        );
        assert!(c.finish().is_empty());
        let mut c = Collector::default();
        c.accept(candidate(1, 0, 2, true, 10, 11));
        assert!(
            matches!(&c.finish()[0],Report::Camera{to_port:u16::MAX,received,flags,..} if received==&vec![None;100] && flags&INCOMPLETE!=0)
        );
    }
    #[test]
    fn camera_slice_common_windows_and_optional_receive_coverage() {
        let mut s = State::default();
        for tick in 1..=260 {
            s.observe(
                tick,
                &[source(2, tick as u64 * 3, 0)],
                &[LinkSample {
                    port: 0,
                    peer_switch: Some(2),
                    offered: Some(tick as u64 * 400),
                    received: if tick == 180 {
                        None
                    } else {
                        Some(tick as u64 * 350)
                    },
                }],
            );
        }
        let rows = records(&mut s);
        let r = rows
            .iter()
            .find(|r| matches!(r, Report::CameraCandidate { .. }))
            .unwrap();
        let Report::CameraCandidate {
            offered,
            received,
            relevant,
            ..
        } = r
        else {
            unreachable!()
        };
        assert!(*relevant);
        assert_eq!(offered.len(), 100);
        assert!(
            offered
                .iter()
                .all(|x| *x == Some(bursts::encode_count(400)))
        );
        assert_eq!(received[29], None);
        assert_eq!(received[30], None);
        assert_eq!(received[31], Some(bursts::encode_count(350)));
        let bytes = r.encode();
        assert!(bytes.len() < 250);
        assert_eq!(
            Report::read(&mut crate::Reader { b: &bytes, at: 1 }),
            Some(r.clone())
        );
    }
    #[test]
    fn per_ip_source_identity_and_late_install_coverage() {
        let mut s = State::default();
        for tick in 160..=250 {
            s.observe(tick, &[], &[]);
            s.observe_ips(
                tick,
                &[IpSample {
                    ip: 0x12345678,
                    emitted: Some((tick as u64 - 160) * 300),
                    host_offered: None,
                }],
            );
        }
        let rows = records(&mut s);
        let r = rows
            .iter()
            .find(|r| matches!(r, Report::CameraIp { .. }))
            .unwrap();
        let Report::CameraIp {
            ip,
            emitted,
            host_offered,
            ..
        } = r
        else {
            unreachable!()
        };
        assert_eq!(*ip, 0x12345678);
        assert!(emitted[..10].iter().all(Option::is_none));
        assert_eq!(emitted[10], Some(bursts::encode_count(300)));
        assert!(host_offered.iter().all(Option::is_none));
        let b = r.encode();
        assert_eq!(
            Report::read(&mut crate::Reader { b: &b, at: 1 }),
            Some(r.clone())
        );
        for cut in 1..b.len() {
            assert!(
                Report::read(&mut crate::Reader {
                    b: &b[..cut],
                    at: 1
                })
                .is_none()
            );
        }
    }
    #[test]
    fn collectors_limit_ties_and_conflicting_retry() {
        let mut c = Collector::default();
        for switch in (0..15).rev() {
            c.accept(candidate(switch, 0, 100, true, 1, 2));
        }
        let rows = c.finish();
        assert_eq!(rows.len(), 12);
        assert!(matches!(rows[0],Report::Camera{from_switch:0,flags,..} if flags&TRUNCATED!=0));
        let mut c = Collector::default();
        c.accept(candidate(1, 0, 2, true, 10, 11));
        c.accept(candidate(1, 0, 2, true, 12, 11));
        assert!(
            matches!(&c.finish()[0],Report::Camera{offered,..} if offered.iter().all(Option::is_none))
        );
    }
}

#[cfg(all(test, feature = "run3"))]
#[path = "run3_camera_tests.rs"]
mod run3_camera_tests;

#[cfg(test)]
mod bounded_window_tests {
    use super::*;
    fn roundtrip(report: &Report) {
        let bytes = report.encode();
        assert_eq!(
            Report::read(&mut crate::Reader { b: &bytes, at: 1 }),
            Some(report.clone())
        );
        for cut in 1..bytes.len() {
            assert!(
                Report::read(&mut crate::Reader {
                    b: &bytes[..cut],
                    at: 1
                })
                .is_none()
            );
        }
    }
    #[test]
    fn class_codec_selects_shortest_and_rejects_malformed_rle() {
        for bins in [
            vec![Some(0); 20],
            (0..20).map(|i| Some(bursts::encode_count(i))).collect(),
            [vec![None; 5], vec![Some(0); 5], vec![Some(9); 10]].concat(),
        ] {
            let report = Report::ClassHistory {
                switch: 1,
                port: 101,
                direction: 1,
                class: 3,
                start: 180,
                flags: INCOMPLETE,
                total: 0,
                bins: bins.clone(),
            };
            roundtrip(&report);
            let encoded = report.encode();
            assert_eq!(
                encoded[18],
                if bins.windows(2).all(|w| w[0] == w[1]) {
                    1
                } else if bins[0] == Some(0) {
                    0
                } else {
                    1
                }
            );
        }
        for bytes in [
            vec![1, 20, 0, 1, 0],
            vec![1, 20, 21, 1, 0],
            vec![1, 20, 20, 2, 0],
            vec![1, 20, 20, 0, 7],
            vec![1, 20, 10, 1, 0, 10, 1, 0],
        ] {
            assert!(read_compressed_bins(&mut crate::Reader { b: &bytes, at: 0 }).is_none());
        }
    }
    #[test]
    fn sync_exact_totals_missing_reset_and_bounded_delivery() {
        let mut state = ClassState::default();
        state.select_ports(&[102, 101, 103]);
        assert_eq!(state.channels.len(), 16);
        let mut cumulative = 0;
        for tick in 1..=280 {
            if tick == 225 {
                continue;
            } // Crossed gap invalidates bins224 and225.
            if tick == 240 {
                cumulative = 0;
            } else {
                cumulative += 3;
            }
            let value = (tick != 210).then_some(cumulative);
            state.observe(
                tick,
                &[ClassSample {
                    port: 101,
                    direction: 1,
                    class: 3,
                    packets: value,
                }],
            );
        }
        let mut reports = Vec::new();
        while state.pending() {
            let batch = state.drain(1, 100, true);
            assert!(!batch.is_empty());
            assert!(batch.iter().map(|r| r.encode().len()).sum::<usize>() <= 100);
            reports.extend(batch);
        }
        assert_eq!(reports.len(), 80);
        let selected: Vec<_> = reports
            .iter()
            .filter(|r| {
                matches!(
                    r,
                    Report::ClassHistory {
                        port: 101,
                        direction: 1,
                        class: 3,
                        ..
                    }
                )
            })
            .collect();
        let mut bins = Vec::new();
        let mut total = 0;
        for report in selected {
            roundtrip(report);
            if let Report::ClassHistory {
                total: n, bins: b, ..
            } = report
            {
                total += n;
                bins.extend(b.iter().copied());
            }
        }
        assert_eq!(bins.len(), 100);
        assert_eq!(bins.iter().filter(|b| b.is_none()).count(), 5);
        assert_eq!(total, 95 * 3);
        for i in [29, 30, 44, 45, 59] {
            assert_eq!(bins[i], None);
        }
        assert!(state.drain(1, 1000, true).is_empty());
    }
    #[test]
    fn sync_late_baseline_and_partial_final_are_explicit() {
        let mut state = ClassState::default();
        state.select_ports(&[101]);
        state.observe(
            190,
            &[ClassSample {
                port: 101,
                direction: 0,
                class: 1,
                packets: Some(900),
            }],
        );
        state.observe(
            191,
            &[ClassSample {
                port: 101,
                direction: 0,
                class: 1,
                packets: Some(910),
            }],
        );
        let reports = state.drain(1, 10000, true);
        let first = reports
            .iter()
            .find(|r| {
                matches!(
                    r,
                    Report::ClassHistory {
                        direction: 0,
                        class: 1,
                        start: 180,
                        ..
                    }
                )
            })
            .unwrap();
        assert!(
            matches!(first, Report::ClassHistory { total: 10, flags, bins, .. } if flags & TRUNCATED != 0 && bins[9].is_none() && bins[10] == Some(bursts::encode_count(10)))
        );
    }
    #[test]
    fn only_reserved_cameras_get_early_reference_and_missing_is_preserved() {
        let mut state = State::default();
        state.reserve_camera_ips(&[11, 22]);
        for tick in 1..=250 {
            let samples = [11, 22, 33].map(|ip| IpSample {
                ip,
                emitted: (ip != 22 || tick > 30).then_some(tick as u64 * 2),
                host_offered: Some(tick as u64),
            });
            state.observe_ips(tick, &samples);
        }
        let reports = state.drain(6, 10000, true);
        let refs: Vec<_> = reports
            .iter()
            .filter(|r| matches!(r, Report::CameraIpWindow { .. }))
            .collect();
        assert_eq!(refs.len(), 2);
        assert_eq!(
            reports
                .iter()
                .filter(|r| matches!(r, Report::CameraIp { .. }))
                .count(),
            3
        );
        for report in refs {
            roundtrip(report);
            if let Report::CameraIpWindow {
                ip,
                start,
                emitted,
                host_offered,
                flags,
                ..
            } = report
            {
                assert_eq!(*start, 10);
                assert_eq!(emitted.len(), 50);
                assert!(host_offered.iter().all(Option::is_some));
                assert_eq!(
                    emitted.iter().filter(|x| x.is_none()).count(),
                    if *ip == 22 { 21 } else { 0 }
                );
                assert_eq!(*flags & INCOMPLETE != 0, *ip == 22);
            }
        }
    }
    #[test]
    fn first_pause_sample_is_sticky_and_long_pause_marks_truncation() {
        for (quiet_start, quiet_end) in [(110, 120), (20, 350)] {
            let mut state = State::default();
            let mut cumulative = 0;
            for tick in 1..=390 {
                if !(quiet_start..quiet_end).contains(&(tick - 1)) {
                    cumulative += 2;
                }
                state.observe(
                    tick,
                    &[SourceSample {
                        id: 100,
                        udp: Some(cumulative),
                        tcp: None,
                        route_ports: 0,
                    }],
                    &[],
                );
            }
            let rows = state.drain(2, 10000, true);
            let histories: Vec<_> = rows
                .iter()
                .filter_map(|r| {
                    if let Report::Fortnite {
                        start, flags, bins, ..
                    } = r
                    {
                        Some((*start, *flags, bins.len()))
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(histories.iter().map(|r| r.2).sum::<usize>(), 200);
            assert!(
                histories
                    .windows(2)
                    .all(|r| r[0].0 as usize + r[0].2 == r[1].0 as usize)
            );
            assert_eq!(
                histories.iter().any(|r| r.1 & TRUNCATED != 0),
                quiet_end == 350
            );
            assert_eq!(histories.last().unwrap().1 & FINAL, FINAL);
        }
    }
}
