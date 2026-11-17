//! Decodes our switches' diary (examples/a4_switch/src/diary.rs) from the
//! website's log text: one line per write, `<t_ms> <switch> <bytes>\n`,
//! with every byte escaped like Python repr (see `website_log`). Format 3's
//! encoder also doubled backslashes; formats 4 and 5 do not. Varints carry
//! 6 data bits per byte up to format 4 (0x40 = more) and 7 from format 5
//! (0x80 = more). Records are self-delimiting and lines from any switches
//! interleave.
use crate::website_log;

/// The newest diary format; formats 3 and 4 also decode.
pub const VERSION: u8 = 7;
/// One wasm memory page, the unit of the selfcheck's memory reading.
pub const WASM_PAGE_BYTES: u64 = 65_536;

#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    /// `every`: packets per sample for each class (web, video, calls, trading).
    Header { version: u8, build: u32, window_ms: u64, every: [u64; 4] },
    Link { port: u16, up: bool, cause: Cause, origin: u32 },
    Border { known: bool },
    Counts(Vec<(Counter, u64)>),
    /// `everything: false` means only the periodic records stopped.
    Full { everything: bool },
    OrdinaryFull,
    AuditFull,
    Drops(Vec<PortDrop>),
    Inject { refused: Vec<(Proto, u64)> },
    Routes { added: u32, removed: u32, default: Option<u16> },
    /// The website's text for our bytes 0x00..=0x7f.
    EscapeProbe { rendered: Vec<u8> },
    Fill { seq: u64 },
    /// Cumulative; `first_trace_ms` 0 means no trace reply came back.
    /// `memory_pages`: the program's wasm memory in 64 KiB pages; `None` before format 6.
    SelfCheck { counters_seen: bool, first_trace_ms: u64, rejected_replies: u64, inject_refusals: u64, memory_pages: Option<u64> },
    /// Cumulative records omitted, as (record kind, count).
    Coverage(Vec<(u8, u64)>),
    /// DSCPs the switch drops at a Tier-1 exit, one bit each.
    Tier1Drop { dscp_mask: u64 },
    /// Every route a neighbour offered our AS (cut at the end if too long).
    RoutesOffered(Vec<OfferedRoute>),
    /// Cumulative sampled traces by class, direction, our port and remote switch.
    Delivery(Vec<DeliveryRow>),
    /// Cumulative drops among sampled traces.
    DropCauses(Vec<DropCause>),
    /// Cumulative hellos and their one-way delay per internal port.
    LinkDelay(Vec<LinkDelayRow>),
    BorderRtt(Vec<BorderRttRow>),
    PeerHeartbeats(Vec<PeerHeartbeatRow>),
    PeerEvidence(Vec<PeerEvidenceRow>),
    /// Border ports and the per-port queue size in bytes.
    Ports { queue_bytes: u64, borders: Vec<OfferedBorder> },
    /// The website's end marker: the cap was hit and this many later writes
    /// were dropped.
    LogFull { dropped: u64 },
    /// The text ended inside this line, after `bytes` of it.
    Cut { bytes: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerHeartbeatRow {
    pub port: u16,
    pub peer_as: u32,
    pub received: u64,
    pub malformed: u64,
    pub attempted: u64,
    pub admitted: u64,
    pub last_rx_ms_plus_one: u64,
    pub max_gap_ms: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerEvidenceRow {
    pub port: u16,
    pub probe_ms: u64,
    pub previous_admission_ms: u64,
    pub last_admission_ms: u64,
    pub down: bool,
    pub fast_down: bool,
    pub helper_live: bool,
    pub down_since_ms: u64,
    pub probe_age_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryRow {
    /// 0 web, 1 video, 2 calls, 3 trading.
    pub class: u8,
    /// 0 outbound, 1 inbound, 2 transit.
    pub direction: u8,
    pub port: u16,
    /// 0: the packet never left our AS.
    pub remote_switch: u32,
    pub samples: u64,
    pub on_time: u64,
    pub late: u64,
    pub dropped: u64,
    /// Delay up to half the target, the target, twice it, more.
    pub bins: [u64; 4],
}

/// Keyed by the border switch; the helper that probed it counts `sent`,
/// the border switch counts `replied` and the round trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorderRttRow {
    pub switch: u32,
    pub port: u16,
    pub sent: u64,
    pub replied: u64,
    pub sum_us: u64,
    /// Since the previous snapshot of this switch.
    pub max_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDelayRow {
    pub port: u16,
    pub hellos: u64,
    pub sum_us: u64,
    /// Since the previous snapshot of this switch.
    pub max_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropCause {
    pub class: u8,
    pub switch: u32,
    pub reason: u8,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedRoute {
    pub addr: u32,
    pub len: u8,
    pub switch: u32,
    pub port: u16,
    pub rel: u8,
    /// The neighbour's entry-point hint (lower: nearer this link); `None` before format 6.
    pub med: Option<u32>,
    pub as_path: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedBorder {
    pub switch: u32,
    pub port: u16,
    pub peer_as: u32,
    pub rel: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortDrop {
    pub port: u16,
    pub dropped: u32,
    pub policy: u32,
    pub queues: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Hello,
    ProbeSilence,
    ProbeReply,
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    HelloRefused,
    LsaRefused,
    ProbeRefused,
    StatusRefused,
    ProbeReplyRejected,
    StatusRejected,
}

/// Our injected control protocols, by their inject-record id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proto {
    Hello,
    Lsa,
    Probe,
    Status,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub switch: u32,
    pub t_ms: u32,
    pub record: Record,
}

impl Cause {
    fn from_id(id: u8) -> Option<Self> {
        [Self::Hello, Self::ProbeSilence, Self::ProbeReply, Self::Status]
            .get(id as usize)
            .copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hello => "hello",
            Self::ProbeSilence => "probe_silence",
            Self::ProbeReply => "probe_reply",
            Self::Status => "status",
        }
    }
}

impl Counter {
    fn from_id(id: u8) -> Option<Self> {
        [
            Self::HelloRefused,
            Self::LsaRefused,
            Self::ProbeRefused,
            Self::StatusRefused,
            Self::ProbeReplyRejected,
            Self::StatusRejected,
        ]
        .get(id as usize)
        .copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::HelloRefused => "hello_refused",
            Self::LsaRefused => "lsa_refused",
            Self::ProbeRefused => "probe_refused",
            Self::StatusRefused => "status_refused",
            Self::ProbeReplyRejected => "probe_reply_rejected",
            Self::StatusRejected => "status_rejected",
        }
    }
}

impl Proto {
    fn from_id(id: u8) -> Option<Self> {
        [Self::Hello, Self::Lsa, Self::Probe, Self::Status].get(id as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hello => "hello",
            Self::Lsa => "lsa",
            Self::Probe => "probe",
            Self::Status => "status",
        }
    }
}

/// A record kind's name in the CSV; the number if the decoder has none.
pub fn kind_label(kind: u8) -> String {
    match kind {
        0 => "header",
        1 => "link",
        2 => "border",
        3 => "counts",
        4 => "full",
        5 => "drops",
        6 => "inject",
        7 => "routes",
        8 => "escape_probe",
        11 => "fill",
        12 => "selfcheck",
        14 => "routes_offered",
        15 => "ports",
        16 => "delivery",
        17 => "drop_causes",
        18 => "link_delay",
        19 => "border_rtt",
        20 => "coverage",
        21 => "tier1_drop",
        22 => "peer_heartbeats",
        23 => "peer_evidence",
        other => return other.to_string(),
    }
    .to_string()
}

/// What a neighbour is to us (`A4BorderW::rel`).
pub fn rel_label(rel: u8) -> String {
    match rel {
        1 => "customer",
        2 => "peer",
        3 => "provider",
        4 => "backup",
        5 => "tier1",
        other => return other.to_string(),
    }
    .to_string()
}

/// How the website stored the escape probe, byte by byte.
#[derive(Debug, PartialEq, Eq)]
pub struct ProbeReport {
    /// Bytes whose stored text is not the escape the website's rule gives,
    /// with what is there instead (`None`: the probe ended before it).
    pub changes: Vec<(u8, Option<Vec<u8>>)>,
    /// Stored characters beyond the 256 sent.
    pub extra: usize,
}

/// The stored text split into one piece per byte sent: an escape, a
/// multi-byte UTF-8 character, or a single character.
fn probe_pieces(rendered: &[u8]) -> Vec<&[u8]> {
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < rendered.len() {
        let len = match rendered[at] {
            b'\\' if rendered.get(at + 1) == Some(&b'x') => 4,
            b'\\' => 2,
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf7 => 4,
            _ => 1,
        };
        let end = (at + len).min(rendered.len());
        pieces.push(&rendered[at..end]);
        at = end;
    }
    pieces
}

/// Compares the probe's stored text with the escapes of 0x00..=0xff.
pub fn probe_report(rendered: &[u8]) -> ProbeReport {
    let pieces = probe_pieces(rendered);
    let changes = (0..=255u8)
        .filter_map(|byte| {
            let found = pieces.get(byte as usize).copied();
            (found != Some(&website_log::escape_byte(byte)[..])).then(|| (byte, found.map(<[u8]>::to_vec)))
        })
        .collect();
    ProbeReport { changes, extra: pieces.len().saturating_sub(256) }
}

/// Whether every byte 0x00..=0xff was stored as the escape rule says.
pub fn probe_intact(rendered: &[u8]) -> bool {
    probe_report(rendered) == ProbeReport { changes: vec![], extra: 0 }
}

/// Why a line stopped: the text ended, or it is not our diary.
enum Stop {
    End,
    Bad(String),
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    /// Format 3's encoder wrote every backslash twice; set by the header.
    doubled_backslashes: bool,
    /// Format 5 varints carry 7 data bits per byte, earlier ones 6; set by the header.
    seven_bit_varints: bool,
    /// Format 6 added the selfcheck's memory pages and each route's MED; set by the header.
    memory_and_med: bool,
    version: u8,
}

fn fit<T: TryFrom<u64>>(n: u64, what: &str) -> Result<T, Stop> {
    T::try_from(n).map_err(|_| Stop::Bad(format!("{what} {n} out of range")))
}

impl Reader<'_> {
    fn bad<T>(&self, at: usize, why: String) -> Result<T, Stop> {
        Err(Stop::Bad(format!("offset {at}: {why}")))
    }

    fn raw(&mut self) -> Result<u8, Stop> {
        let b = *self.text.get(self.at).ok_or(Stop::End)?;
        self.at += 1;
        Ok(b)
    }

    /// One byte as the website stored it, escapes undone.
    fn stored_byte(&mut self) -> Result<u8, Stop> {
        let (byte, next) = website_log::byte_at(self.text, self.at).map_err(|e| match e {
            website_log::Unescape::End => Stop::End,
            website_log::Unescape::Bad(why) => Stop::Bad(why),
        })?;
        self.at = next;
        Ok(byte)
    }

    /// One of our bytes, undoing format 3's doubled backslashes.
    fn byte(&mut self) -> Result<u8, Stop> {
        let at = self.at;
        let byte = self.stored_byte()?;
        if byte == b'\\' && self.doubled_backslashes && self.stored_byte()? != b'\\' {
            return self.bad(at, "a backslash that is not doubled (diary format 3 doubles them)".into());
        }
        Ok(byte)
    }

    fn varint(&mut self) -> Result<u64, Stop> {
        let at = self.at;
        let (bits, more) = if self.seven_bit_varints { (7, 0x80) } else { (6, 0x40) };
        let mut n = 0;
        for shift in (0..64).step_by(bits) {
            let b = self.byte()?;
            n |= ((b & (more - 1)) as u64) << shift;
            if b & more == 0 {
                return Ok(n);
            }
        }
        self.bad(at, "varint longer than 64 bits".into())
    }

    /// A count of items that each take at least one byte of what is left.
    fn count(&mut self) -> Result<u64, Stop> {
        let at = self.at;
        let n = self.varint()?;
        if n > (self.text.len() - self.at) as u64 {
            return self.bad(at, format!("count {n} exceeds the bytes left"));
        }
        Ok(n)
    }

    /// Decimal digits ended by `end`, which is consumed.
    fn decimal(&mut self, end: u8) -> Result<u64, Stop> {
        let at = self.at;
        let mut n: u64 = 0;
        let mut digits = 0;
        loop {
            match self.raw()? {
                b if b == end && digits > 0 => return Ok(n),
                b @ b'0'..=b'9' => {
                    n = n
                        .checked_mul(10)
                        .and_then(|n| n.checked_add((b - b'0') as u64))
                        .ok_or_else(|| Stop::Bad(format!("offset {at}: number too large")))?;
                    digits += 1;
                }
                b => return self.bad(self.at - 1, format!("expected a decimal number, found 0x{b:02x}")),
            }
        }
    }

    /// The escape probe's text: up to the LF that ends its line, the
    /// first one followed by the next line's digits or the end.
    fn probe(&mut self) -> Result<Record, Stop> {
        let start = self.at;
        let end = (start..self.text.len())
            .find(|&i| self.text[i] == b'\n' && self.text.get(i + 1).is_none_or(u8::is_ascii_digit))
            .ok_or(Stop::End)?;
        self.at = end;
        Ok(Record::EscapeProbe { rendered: self.text[start..end].to_vec() })
    }

    fn fill(&mut self) -> Result<Record, Stop> {
        let mut seq: u64 = 0;
        loop {
            match self.text.get(self.at) {
                None => return Err(Stop::End),
                Some(b'\n') => return Ok(Record::Fill { seq }),
                Some(&b) => {
                    if b.is_ascii_digit() {
                        let Some(next) = seq.checked_mul(10).and_then(|n| n.checked_add((b - b'0') as u64)) else {
                            return self.bad(self.at, "fill number too large".into());
                        };
                        seq = next;
                    } else if b != b'.' {
                        return self.bad(self.at, format!("fill byte 0x{b:02x}"));
                    }
                    self.at += 1;
                }
            }
        }
    }

    fn record(&mut self) -> Result<Record, Stop> {
        let at = self.at;
        let kind = self.byte()?;
        Ok(match kind {
            0 => {
                let version = self.byte()?;
                if version == 2 {
                    return self.bad(at, "diary version 2 logs are ambiguous on backslashes and cannot be decoded".into());
                }
                if !(3..=VERSION).contains(&version) {
                    return self.bad(at, format!("diary version {version} (decoder knows 3 to {VERSION})"));
                }
                self.doubled_backslashes = version == 3;
                self.seven_bit_varints = version >= 5;
                self.memory_and_med = version >= 6;
                self.version = version;
                let build = fit(self.varint()?, "build")?;
                let window_ms = self.varint()?;
                let mut every = [0; 4];
                for n in &mut every {
                    *n = self.varint()?;
                }
                Record::Header { version, build, window_ms, every }
            }
            1 => {
                let port = fit(self.varint()?, "port")?;
                let state = self.byte()?;
                let Some(cause) = Cause::from_id(state >> 1) else {
                    return self.bad(at, format!("unknown cause {}", state >> 1));
                };
                Record::Link { port, up: state & 1 == 1, cause, origin: fit(self.varint()?, "origin")? }
            }
            2 => Record::Border { known: self.byte()? != 0 },
            3 => Record::Counts(
                (0..self.count()?)
                    .map(|_| {
                        let id = self.byte()?;
                        let counter = Counter::from_id(id).ok_or_else(|| Stop::Bad(format!("offset {at}: unknown counter {id}")))?;
                        Ok((counter, self.varint()?))
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            4 => match self.byte()? {
                0 => Record::Full { everything: false },
                1 => Record::Full { everything: true },
                2 if self.version >= 7 => Record::OrdinaryFull,
                3 if self.version >= 7 => Record::AuditFull,
                scope => return self.bad(at, format!("unknown full scope {scope}")),
            },
            5 => Record::Drops(
                (0..self.count()?)
                    .map(|_| {
                        let port = fit(self.varint()?, "port")?;
                        let dropped = fit(self.varint()?, "dropped")?;
                        let policy = fit(self.varint()?, "policy")?;
                        let queues = (0..self.count()?)
                            .map(|_| fit(self.varint()?, "queue drops"))
                            .collect::<Result<_, Stop>>()?;
                        Ok(PortDrop { port, dropped, policy, queues })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            6 => {
                let refused = (0..self.count()?)
                    .map(|_| {
                        let id = self.byte()?;
                        let proto = Proto::from_id(id).ok_or_else(|| Stop::Bad(format!("offset {at}: unknown protocol {id}")))?;
                        Ok((proto, self.varint()?))
                    })
                    .collect::<Result<_, Stop>>()?;
                Record::Inject { refused }
            }
            7 => Record::Routes {
                added: fit(self.varint()?, "added")?,
                removed: fit(self.varint()?, "removed")?,
                default: match self.varint()? {
                    0 => None,
                    exit => Some(fit(exit - 1, "default port")?),
                },
            },
            8 => self.probe()?,
            11 => self.fill()?,
            12 => Record::SelfCheck {
                counters_seen: self.byte()? != 0,
                first_trace_ms: self.varint()?,
                rejected_replies: self.varint()?,
                inject_refusals: self.varint()?,
                memory_pages: if self.memory_and_med { Some(self.varint()?) } else { None },
            },
            14 => Record::RoutesOffered(
                (0..self.count()?)
                    .map(|_| {
                        Ok(OfferedRoute {
                            addr: fit(self.varint()?, "addr")?,
                            len: fit(self.varint()?, "len")?,
                            switch: fit(self.varint()?, "switch")?,
                            port: fit(self.varint()?, "port")?,
                            rel: fit(self.varint()?, "rel")?,
                            med: if self.memory_and_med { Some(fit(self.varint()?, "med")?) } else { None },
                            as_path: (0..self.count()?).map(|_| fit(self.varint()?, "AS")).collect::<Result<_, Stop>>()?,
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            15 => Record::Ports {
                queue_bytes: self.varint()?,
                borders: (0..self.count()?)
                    .map(|_| {
                        Ok(OfferedBorder {
                            switch: fit(self.varint()?, "switch")?,
                            port: fit(self.varint()?, "port")?,
                            peer_as: fit(self.varint()?, "peer AS")?,
                            rel: fit(self.varint()?, "rel")?,
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            },
            16 => Record::Delivery(
                (0..self.count()?)
                    .map(|_| {
                        Ok(DeliveryRow {
                            class: fit(self.varint()?, "class")?,
                            direction: fit(self.varint()?, "direction")?,
                            port: fit(self.varint()?, "port")?,
                            remote_switch: fit(self.varint()?, "remote switch")?,
                            samples: self.varint()?,
                            on_time: self.varint()?,
                            late: self.varint()?,
                            dropped: self.varint()?,
                            bins: [self.varint()?, self.varint()?, self.varint()?, self.varint()?],
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            17 => Record::DropCauses(
                (0..self.count()?)
                    .map(|_| {
                        Ok(DropCause {
                            class: fit(self.varint()?, "class")?,
                            switch: fit(self.varint()?, "switch")?,
                            reason: fit(self.varint()?, "reason")?,
                            count: self.varint()?,
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            18 => Record::LinkDelay(
                (0..self.count()?)
                    .map(|_| {
                        Ok(LinkDelayRow {
                            port: fit(self.varint()?, "port")?,
                            hellos: self.varint()?,
                            sum_us: self.varint()?,
                            max_us: self.varint()?,
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            19 => Record::BorderRtt(
                (0..self.count()?)
                    .map(|_| {
                        Ok(BorderRttRow {
                            switch: fit(self.varint()?, "switch")?,
                            port: fit(self.varint()?, "port")?,
                            sent: self.varint()?,
                            replied: self.varint()?,
                            sum_us: self.varint()?,
                            max_us: self.varint()?,
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            20 => Record::Coverage(
                (0..self.count()?)
                    .map(|_| Ok((self.byte()?, self.varint()?)))
                    .collect::<Result<_, Stop>>()?,
            ),
            21 => Record::Tier1Drop { dscp_mask: self.varint()? },
            22 => Record::PeerHeartbeats(
                (0..self.count()?)
                    .map(|_| {
                        Ok(PeerHeartbeatRow {
                            port: fit(self.varint()?, "port")?,
                            peer_as: fit(self.varint()?, "peer AS")?,
                            received: self.varint()?,
                            malformed: self.varint()?,
                            attempted: self.varint()?,
                            admitted: self.varint()?,
                            last_rx_ms_plus_one: self.varint()?,
                            max_gap_ms: self.varint()?,
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            23 => Record::PeerEvidence(
                (0..self.count()?)
                    .map(|_| {
                        Ok(PeerEvidenceRow {
                            port: fit(self.varint()?, "port")?,
                            probe_ms: self.varint()?,
                            previous_admission_ms: self.varint()?,
                            last_admission_ms: self.varint()?,
                            down: self.varint()? != 0,
                            fast_down: self.varint()? != 0,
                            helper_live: self.varint()? != 0,
                            down_since_ms: self.varint()?,
                            probe_age_ms: self.varint()?,
                        })
                    })
                    .collect::<Result<_, Stop>>()?,
            ),
            _ => return self.bad(at, format!("unknown record kind {kind}")),
        })
    }

    /// One line's records; `prefix` holds its time and switch once read.
    fn line(&mut self, prefix: &mut (u32, u32), out: &mut Vec<Entry>) -> Result<(), Stop> {
        let t_ms = fit(self.decimal(b' ')?, "t_ms")?;
        let switch = fit(self.decimal(b' ')?, "switch")?;
        *prefix = (t_ms, switch);
        loop {
            let record = self.record()?;
            out.push(Entry { switch, t_ms, record });
            // No record kind is LF, so an LF here ends the write.
            if self.text.get(self.at) == Some(&b'\n') {
                self.at += 1;
                return Ok(());
            }
        }
    }
}

pub fn decode(text: &[u8]) -> Result<Vec<Entry>, String> {
    let mut reader = Reader { text, at: 0, doubled_backslashes: false, seven_bit_varints: true, memory_and_med: true,
        version: VERSION,
    };
    let mut entries: Vec<Entry> = Vec::new();
    while reader.at < text.len() {
        let start = reader.at;
        if let Some(marker) = website_log::log_full(&text[start..]) {
            let (dropped, used) = marker.map_err(|why| format!("offset {start}: {why}"))?;
            let t_ms = entries.last().map_or(0, |e| e.t_ms);
            entries.push(Entry { switch: 0, t_ms, record: Record::LogFull { dropped } });
            reader.at += used;
            continue;
        }
        let mut prefix = (0, 0);
        match reader.line(&mut prefix, &mut entries) {
            Ok(()) => {}
            Err(Stop::End) => {
                entries.push(Entry { t_ms: prefix.0, switch: prefix.1, record: Record::Cut { bytes: text.len() - start } });
                reader.at = text.len();
            }
            Err(Stop::Bad(why)) => return Err(why),
        }
    }
    Ok(entries)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use crate::website_model as website_log;

    /// One write as the website stores it.
    pub(crate) fn line(t_ms: u32, switch: u32, bytes: &[u8]) -> Vec<u8> {
        website_log::line(t_ms as u64, switch, bytes)
    }

    fn at(t_ms: u32, switch: u32, record: Record) -> Entry {
        Entry { switch, t_ms, record }
    }

    fn link(port: u16, up: bool, cause: Cause, origin: u32) -> Record {
        Record::Link { port, up, cause, origin }
    }

    #[test]
    fn every_record_kind_decodes_from_the_encoders_bytes() {
        let period = [
            vec![3, 2, 0, 3, 5, 70],
            vec![5, 1, 2, 5, 1, 5, 0, 0, 0, 4, 1],
            vec![6, 2, 0, 3, 2, 1],
        ]
        .concat();
        let text = [
            line(0, 11, &[0, VERSION, 0xed, 0xc9, 0xa5, 5, 0xe8, 7, 8, 8, 8, 8]),
            line(5, 11, &[1, 0x64, 1, 0]),
            line(5, 12, &[1, 3, 6, 14]),
            line(6, 11, &[2, 0]),
            line(7, 11, &[7, 2, 1, 4]),
            line(7, 12, &[7, 0, 1, 0]),
            line(5_000, 11, &period),
            line(9_000, 11, &[4, 0]),
            line(9_001, 11, &[4, 1]),
        ]
        .concat();
        assert_eq!(
            decode(&text).unwrap(),
            vec![
                at(0, 11, Record::Header { version: VERSION, build: 11_101_421, window_ms: 1000, every: [8; 4] }),
                at(5, 11, link(100, true, Cause::Hello, 0)),
                at(5, 12, link(3, false, Cause::Status, 14)),
                at(6, 11, Record::Border { known: false }),
                at(7, 11, Record::Routes { added: 2, removed: 1, default: Some(3) }),
                at(7, 12, Record::Routes { added: 0, removed: 1, default: None }),
                at(5_000, 11, Record::Counts(vec![(Counter::HelloRefused, 3), (Counter::StatusRejected, 70)])),
                at(
                    5_000,
                    11,
                    Record::Drops(vec![PortDrop { port: 2, dropped: 5, policy: 1, queues: vec![0, 0, 0, 4, 1] }])
                ),
                at(5_000, 11, Record::Inject { refused: vec![(Proto::Hello, 3), (Proto::Probe, 1)] }),
                at(9_000, 11, Record::Full { everything: false }),
                at(9_001, 11, Record::Full { everything: true }),
            ]
        );
    }

    #[test]
    fn selfcheck_and_coverage_records_decode_to_their_cumulative_values() {
        let text = [
            line(5_000, 11, &[12, 1, 102, 2, 70, 17]),
            line(5_000, 11, &[20, 2, 5, 3, 6, 64]),
            line(9_000, 12, &[20, 0]),
        ]
        .concat();
        assert_eq!(
            decode(&text).unwrap(),
            vec![
                at(
                    5_000,
                    11,
                    Record::SelfCheck { counters_seen: true, first_trace_ms: 102, rejected_replies: 2, inject_refusals: 70, memory_pages: Some(17) }
                ),
                at(5_000, 11, Record::Coverage(vec![(5, 3), (6, 64)])),
                at(9_000, 12, Record::Coverage(vec![])),
            ]
        );
    }

    #[test]
    fn the_tier1_drop_record_decodes_to_its_dscp_mask() {
        let text = line(0, 11, &[21, 0b10110]);
        assert_eq!(decode(&text).unwrap(), vec![at(0, 11, Record::Tier1Drop { dscp_mask: 0b10110 })]);
    }

    #[test]
    fn delivery_and_drop_cause_records_decode_to_their_cumulative_values() {
        let text = [
            line(5_000, 11, &[16, 1, 2, 1, 3, 31, 5, 3, 1, 1, 1, 2, 1, 0]),
            line(5_000, 11, &[17, 1, 0, 22, 7, 2]),
            line(9_000, 12, &[16, 0]),
        ]
        .concat();
        let row = DeliveryRow {
            class: 2,
            direction: 1,
            port: 3,
            remote_switch: 31,
            samples: 5,
            on_time: 3,
            late: 1,
            dropped: 1,
            bins: [1, 2, 1, 0],
        };
        assert_eq!(
            decode(&text).unwrap(),
            vec![
                at(5_000, 11, Record::Delivery(vec![row])),
                at(5_000, 11, Record::DropCauses(vec![DropCause { class: 0, switch: 22, reason: 7, count: 2 }])),
                at(9_000, 12, Record::Delivery(vec![])),
            ]
        );
    }

    #[test]
    fn a_link_delay_record_decodes_to_cumulative_hellos_and_microseconds_and_the_max() {
        // 17,500 us is the varint [0xdc, 0x88, 1].
        let text = line(5_000, 11, &[18, 2, 1, 5, 0xdc, 0x88, 1, 0xe8, 0x20, 2, 1, 0xa0, 6, 0xa0, 6]);
        assert_eq!(
            decode(&text).unwrap(),
            vec![at(
                5_000,
                11,
                Record::LinkDelay(vec![
                    LinkDelayRow { port: 1, hellos: 5, sum_us: 17_500, max_us: 4_200 },
                    LinkDelayRow { port: 2, hellos: 1, sum_us: 800, max_us: 800 },
                ])
            )]
        );
    }

    #[test]
    fn a_border_rtt_record_decodes_to_counts_microseconds_and_the_max() {
        let text = line(5_000, 12, &[19, 1, 11, 3, 5, 4, 0xd0, 15, 0xe8, 7]);
        assert_eq!(
            decode(&text).unwrap(),
            vec![at(
                5_000,
                12,
                Record::BorderRtt(vec![BorderRttRow { switch: 11, port: 3, sent: 5, replied: 4, sum_us: 2_000, max_us: 1_000 }])
            )]
        );
    }

    #[test]
    fn a_format_5_log_has_no_memory_reading_and_no_med() {
        let text = [
            line(0, 11, &[0, 5, 0xed, 0xc9, 0xa5, 5, 0xe8, 7, 8, 8, 8, 8]),
            line(0, 11, &[12, 1, 102, 2, 70]),
            line(0, 11, &[14, 1, 0, 0, 12, 3, 5, 1, 99]),
        ]
        .concat();
        assert_eq!(
            decode(&text).unwrap()[1..],
            [
                at(
                    0,
                    11,
                    Record::SelfCheck { counters_seen: true, first_trace_ms: 102, rejected_replies: 2, inject_refusals: 70, memory_pages: None }
                ),
                at(0, 11, Record::RoutesOffered(vec![OfferedRoute { addr: 0, len: 0, switch: 12, port: 3, rel: 5, med: None, as_path: vec![99] }])),
            ]
        );
    }

    #[test]
    fn offered_routes_and_ports_records_decode_with_their_switches() {
        let text = [
            line(0, 11, &[14, 2, 0xc0, 0x20, 24, 11, 3, 2, 4, 2, 99, 100, 0, 0, 12, 3, 5, 0, 1, 99]),
            line(0, 11, &[15, 0xd4, 97, 1, 11, 3, 99, 5]),
        ]
        .concat();
        let routes = vec![
            OfferedRoute { addr: 0x1040, len: 24, switch: 11, port: 3, rel: 2, med: Some(4), as_path: vec![99, 100] },
            OfferedRoute { addr: 0, len: 0, switch: 12, port: 3, rel: 5, med: Some(0), as_path: vec![99] },
        ];
        assert_eq!(
            decode(&text).unwrap(),
            vec![
                at(0, 11, Record::RoutesOffered(routes)),
                at(0, 11, Record::Ports {
                    queue_bytes: 12_500,
                    borders: vec![OfferedBorder { switch: 11, port: 3, peer_as: 99, rel: 5 }]
                }),
            ]
        );
    }

    #[test]
    fn every_website_escape_is_undone_to_the_byte_it_stands_for() {
        let text = [
            b"1 11 \\x01\\x0d\\x01\\x00\n".to_vec(),
            b"2 11 \\x01\\n\\x01\\x00\n".to_vec(),
            b"3 11 \\x01\\t\\x01\\x00\n".to_vec(),
            b"4 11 \\x01\\r\\x01\\x00\n".to_vec(),
            b"5 11 \\x01\\x2a\\x01\\x00\n".to_vec(),
            b"6 11 \\x01*\\x01\\x00\n".to_vec(),
        ]
        .concat();
        let ports: Vec<_> = decode(&text)
            .unwrap()
            .into_iter()
            .map(|e| match e.record {
                Record::Link { port, .. } => port,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(ports, vec![13, 10, 9, 13, 42, 42]);
    }

    #[test]
    fn a_format_4_log_keeps_every_backslash_as_a_data_byte() {
        // Port 92 is the varint [0x5c, 1]; format 4 writes it as is.
        let text = [
            line(0, 11, &[0, 4, 0x6d, 0x53, 0x56, 0x2a, 0x68, 15, 8, 8, 8, 8]),
            line(1, 11, &[1, 0x5c, 1, 1, 0]),
            line(2, 11, &[1, 0x5c, 0x5c, 1, 1, 0]),
        ]
        .concat();
        let entries = decode(&text).unwrap();
        assert_eq!(entries[1], at(1, 11, link(92, true, Cause::Hello, 0)));
        assert_eq!(entries[2], at(2, 11, link(5916, true, Cause::Hello, 0)));
    }

    #[test]
    fn a_format_5_log_reads_seven_bit_varints_including_bytes_the_website_writes_as_hex() {
        // Port 200 is the varint [0xc8, 1]; the website stores 0xc8 as `\xc8`.
        let text = [
            line(0, 11, &[0, 5, 0xed, 0xc9, 0xa5, 5, 0xe8, 7, 8, 16, 2, 1]),
            line(1, 11, &[1, 0xc8, 1, 1, 0]),
        ]
        .concat();
        let entries = decode(&text).unwrap();
        assert_eq!(entries[0], at(0, 11, Record::Header { version: 5, build: 11_101_421, window_ms: 1000, every: [8, 16, 2, 1] }));
        assert_eq!(entries[1], at(1, 11, link(200, true, Cause::Hello, 0)));
    }

    #[test]
    fn a_format_4_log_still_reads_six_bit_varints() {
        let text = [
            line(0, 11, &[0, 4, 0x6d, 0x53, 0x56, 0x2a, 0x68, 15, 8, 8, 8, 8]),
            line(1, 11, &[1, 0x64, 1, 1, 0]),
        ]
        .concat();
        assert_eq!(decode(&text).unwrap()[1], at(1, 11, link(100, true, Cause::Hello, 0)));
    }

    #[test]
    fn a_format_3_log_still_decodes_with_its_doubled_backslashes_undone() {
        let text = [
            line(0, 11, &[0, 3, 0x6d, 0x53, 0x56, 0x2a, 0x68, 15, 8, 8, 8, 8]),
            line(1, 11, &[1, 0x5c, 0x5c, 1, 1, 0]),
        ]
        .concat();
        assert_eq!(decode(&text).unwrap()[1], at(1, 11, link(92, true, Cause::Hello, 0)));
    }

    #[test]
    fn an_unknown_escape_is_an_error_naming_its_offset() {
        let err = decode(b"5 11 \\q\\x01\\x00\n").unwrap_err();
        assert!(err.contains("offset 5") && err.contains(r"\q"), "{err}");
    }

    #[test]
    fn a_bad_hex_digit_is_an_error_naming_the_offset_of_the_escape() {
        for bad in [&b"5 11 \\x0g\n"[..], b"5 11 \\xA0\n", b"5 11 \\x\n", b"5 11 \\x4\n"] {
            let err = decode(bad).unwrap_err();
            assert!(err.contains("offset 5") && err.contains("hex"), "{bad:?}: {err}");
        }
    }

    #[test]
    fn a_lone_backslash_before_the_end_of_the_line_is_an_error_naming_its_offset() {
        let err = decode(b"5 11 \\x01\\\n").unwrap_err();
        assert!(err.contains("offset 9") && err.contains("backslash"), "{err}");
    }

    #[test]
    fn a_text_cut_inside_an_escape_is_reported_as_a_cut_line() {
        assert_eq!(decode(b"5 11 \\x01\\x4").unwrap(), vec![at(5, 11, Record::Cut { bytes: 12 })]);
    }

    #[test]
    fn the_end_marker_is_an_entry_with_the_number_of_dropped_writes() {
        let text = [line(1, 11, &[2, 1]), b"log full: 7 later writes dropped\n".to_vec()].concat();
        assert_eq!(
            decode(&text).unwrap(),
            vec![at(1, 11, Record::Border { known: true }), at(1, 0, Record::LogFull { dropped: 7 })]
        );
    }

    #[test]
    fn a_log_cut_by_the_cap_decodes_up_to_its_marker() {
        let mut website = website_log::Website::new(8);
        for t in 0..5 {
            website.write(t, 11, &[1, 3, 6, 14]);
        }
        let entries = decode(&website.finish()).unwrap();
        assert_eq!(entries.len(), 3, "{entries:?}");
        assert_eq!(entries.last().unwrap().record, Record::LogFull { dropped: 3 });
    }

    #[test]
    fn a_diary_version_two_log_is_refused_as_ambiguous_on_backslashes() {
        let err = decode(&line(1, 11, &[0, 2, 0])).unwrap_err();
        assert!(err.contains("version 2") && err.contains("backslash"), "{err}");
    }

    #[test]
    fn a_byte_the_website_replaced_is_an_error_naming_its_offset() {
        let text = [b"5 11 \x01".to_vec(), vec![0xef, 0xbf, 0xbd], b"\x01\x00\n".to_vec()].concat();
        let err = decode(&text).unwrap_err();
        assert!(err.contains("offset 6") && err.contains("0xef"), "{err}");
    }

    #[test]
    fn unknown_kinds_causes_counters_protocols_versions_and_prefixes_are_errors() {
        for bad in [
            line(1, 11, &[9]),
            line(1, 11, &[1, 3, 8, 0]),
            line(1, 11, &[3, 1, 6, 1]),
            line(1, 11, &[6, 1, 4, 1]),
            line(1, 11, &[4, 4]),
            line(1, 11, &[0, 1, 0]),
            b"log full: x later writes dropped\n".to_vec(),
            b"x 11 \x02\x00\n".to_vec(),
            line(1, 11, &[5, 0x7f, 0x7f, 0x7f, 1]),
        ] {
            assert!(decode(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_escape_probe_reports_whether_every_seven_bit_byte_survived() {
        let probe = [vec![8], (0..=0xff).collect()].concat();
        let intact = [line(0, 14, &probe), line(0, 14, &[2, 1])].concat();
        let entries = decode(&intact).unwrap();
        let Record::EscapeProbe { rendered } = &entries[0].record else { panic!("{entries:?}") };
        assert!(probe_intact(rendered));
        assert_eq!(entries[1].record, Record::Border { known: true }, "the next line still decodes");
        let text = line(0, 14, &probe);
        let tab_at = text.windows(2).position(|w| w == b"\\t").unwrap();
        let spaced = [&text[..tab_at], b" ", &text[tab_at + 2..]].concat();
        let Record::EscapeProbe { rendered } = &decode(&spaced).unwrap()[0].record else { panic!() };
        assert!(!probe_intact(rendered), "a tab rendered as a space is a change");
    }

    fn stored_probe(replace: impl Fn(u8) -> Option<Vec<u8>>, bytes: std::ops::RangeInclusive<u8>) -> Vec<u8> {
        bytes.flat_map(|b| replace(b).unwrap_or_else(|| crate::website_log::escape_byte(b))).collect()
    }

    #[test]
    fn the_probe_report_lists_the_bytes_the_website_changed() {
        assert!(probe_intact(&stored_probe(|_| None, 0..=0xff)));
        let replaced = stored_probe(|b| (b >= 0x80).then(|| vec![0xef, 0xbf, 0xbd]), 0..=0xff);
        let report = probe_report(&replaced);
        assert_eq!(report.changes.len(), 128);
        assert_eq!(report.changes[0], (0x80, Some(vec![0xef, 0xbf, 0xbd])));
        assert_eq!(report.extra, 0);
        let spaced = stored_probe(|b| (b == 9).then(|| b" ".to_vec()), 0..=0xff);
        assert_eq!(probe_report(&spaced).changes, vec![(9, Some(b" ".to_vec()))]);
    }

    #[test]
    fn a_probe_that_stops_at_0x7f_reports_the_upper_half_as_missing() {
        let legacy = probe_report(&stored_probe(|_| None, 0..=0x7f));
        assert_eq!(legacy.changes.len(), 128);
        assert!(legacy.changes.iter().all(|(b, found)| *b >= 0x80 && found.is_none()));
    }

    #[test]
    fn fills_give_their_sequence_and_a_cut_final_line_is_reported() {
        let fill = |seq: u32| {
            let mut b = vec![11];
            b.extend(seq.to_string().bytes());
            b.resize(64, b'.');
            b
        };
        let mut text = [line(0, 14, &fill(0)), line(0, 14, &fill(1)), line(0, 14, &fill(2))].concat();
        text.truncate(text.len() - 30);
        assert_eq!(
            decode(&text).unwrap(),
            vec![
                at(0, 14, Record::Fill { seq: 0 }),
                at(0, 14, Record::Fill { seq: 1 }),
                at(0, 14, Record::Cut { bytes: line(0, 14, &fill(2)).len() - 30 }),
            ]
        );
    }
}
