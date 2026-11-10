//! Decodes our switches' diary (examples/a4_switch/src/diary.rs) from the
//! log download. Records are self-delimiting, so one interleaved file or
//! one file per switch both decode.
pub const VERSION: u8 = 1;
const PREFIX: usize = 9;

#[derive(Debug, Clone, PartialEq)]
pub enum Record {
    Header { version: u8, build: u32 },
    Link { port: u16, up: bool, cause: Cause, origin: u32 },
    Border { known: bool },
    Counts(Vec<(Counter, u16)>),
    Full,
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

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}

/// Body length for a record whose body starts at `body`, if known.
fn body_len(kind: u8, body: &[u8]) -> Option<usize> {
    match kind {
        0 => Some(5),
        1 => Some(8),
        2 => Some(1),
        // A missing count byte still reads as a truncated record.
        3 => Some(1 + 3 * body.first().copied().unwrap_or(0) as usize),
        4 => Some(0),
        _ => None,
    }
}

fn record(kind: u8, b: &[u8]) -> Result<Record, String> {
    Ok(match kind {
        0 if b[0] != VERSION => return Err(format!("diary version {} (decoder knows {VERSION})", b[0])),
        0 => Record::Header {
            version: b[0],
            build: u32_at(b, 1),
        },
        1 => Record::Link {
            port: u16_at(b, 0),
            up: b[2] != 0,
            cause: Cause::from_id(b[3]).ok_or(format!("unknown cause {}", b[3]))?,
            origin: u32_at(b, 4),
        },
        2 => Record::Border { known: b[0] != 0 },
        3 => Record::Counts(
            b[1..]
                .chunks_exact(3)
                .map(|c| {
                    Counter::from_id(c[0])
                        .map(|counter| (counter, u16_at(c, 1)))
                        .ok_or(format!("unknown counter {}", c[0]))
                })
                .collect::<Result<_, _>>()?,
        ),
        _ => Record::Full,
    })
}

pub fn decode(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let fail = |why: String| format!("offset {at}: {why}");
        let kind = bytes[at];
        let rest = &bytes[at..];
        let len = body_len(kind, rest.get(PREFIX..).unwrap_or_default())
            .ok_or_else(|| fail(format!("unknown record kind {kind}")))?;
        if rest.len() < PREFIX + len {
            return Err(fail(format!("kind {kind} needs {} bytes, {} left", PREFIX + len, rest.len())));
        }
        entries.push(Entry {
            switch: u32_at(rest, 1),
            t_ms: u32_at(rest, 5),
            record: record(kind, &rest[PREFIX..PREFIX + len]).map_err(fail)?,
        });
        at += PREFIX + len;
    }
    Ok(entries)
}

/// One CSV row per record, by time then switch.
pub fn to_csv(entries: &[Entry]) -> String {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by_key(|e| (e.t_ms, e.switch));
    let header = "t_ms,switch,record,port,state,cause,origin,detail\n".to_string();
    sorted.iter().fold(header, |mut csv, e| {
        let (name, port, state, cause, origin, detail) = match &e.record {
            Record::Header { version, build } => {
                ("header", String::new(), "", "", String::new(), format!("version={version} build={build}"))
            }
            Record::Link { port, up, cause, origin } => (
                "link",
                port.to_string(),
                if *up { "up" } else { "down" },
                cause.label(),
                if *origin == 0 { String::new() } else { origin.to_string() },
                String::new(),
            ),
            Record::Border { known } => (
                "border",
                String::new(),
                if *known { "known" } else { "unknown" },
                "",
                String::new(),
                String::new(),
            ),
            Record::Counts(counts) => (
                "counts",
                String::new(),
                "",
                "",
                String::new(),
                counts
                    .iter()
                    .map(|(c, n)| format!("{}={n}", c.label()))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            Record::Full => ("full", String::new(), "", "", String::new(), String::new()),
        };
        csv.push_str(&format!("{},{},{name},{port},{state},{cause},{origin},{detail}\n", e.t_ms, e.switch));
        csv
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// kind, switch 11, t = 2,500 ms: the encoder tests' prefix.
    fn prefix(kind: u8) -> Vec<u8> {
        let mut b = vec![kind, 11, 0, 0, 0];
        b.extend(2_500u32.to_le_bytes());
        b
    }

    fn record(kind: u8, body: &[u8]) -> Vec<u8> {
        let mut b = prefix(kind);
        b.extend(body);
        b
    }

    fn at(record: Record) -> Entry {
        Entry {
            switch: 11,
            t_ms: 2_500,
            record,
        }
    }

    #[test]
    fn every_record_kind_decodes_from_the_encoders_bytes() {
        let log: Vec<u8> = [
            record(0, &[VERSION, 0xef, 0xbe, 0xad, 0xde]),
            record(1, &[3, 0, 0, 3, 14, 0, 0, 0]),
            record(2, &[0]),
            record(3, &[2, 0, 3, 0, 5, 0xff, 0xff]),
            record(4, &[]),
        ]
        .concat();
        assert_eq!(
            decode(&log).unwrap(),
            vec![
                at(Record::Header {
                    version: VERSION,
                    build: 0xdead_beef
                }),
                at(Record::Link {
                    port: 3,
                    up: false,
                    cause: Cause::Status,
                    origin: 14
                }),
                at(Record::Border { known: false }),
                at(Record::Counts(vec![
                    (Counter::HelloRefused, 3),
                    (Counter::StatusRejected, 0xffff)
                ])),
                at(Record::Full),
            ]
        );
    }

    #[test]
    fn a_truncated_record_is_an_error_naming_its_offset() {
        let mut log = record(2, &[1]);
        log.extend(&record(1, &[3, 0, 0])[..]);
        let err = decode(&log).unwrap_err();
        assert!(err.contains("offset 10"), "{err}");
    }

    #[test]
    fn unknown_kinds_causes_counters_and_versions_are_errors() {
        for bad in [
            record(9, &[]),
            record(1, &[3, 0, 0, 7, 0, 0, 0, 0]),
            record(3, &[1, 9, 1, 0]),
            record(0, &[VERSION + 1, 0, 0, 0, 0]),
        ] {
            assert!(decode(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_csv_sorts_by_time_and_names_states_causes_and_counters() {
        let entries = vec![
            Entry {
                switch: 12,
                t_ms: 900,
                record: Record::Counts(vec![(Counter::StatusRejected, 2), (Counter::HelloRefused, 1)]),
            },
            Entry {
                switch: 11,
                t_ms: 100,
                record: Record::Link {
                    port: 4,
                    up: false,
                    cause: Cause::ProbeSilence,
                    origin: 0,
                },
            },
            Entry {
                switch: 13,
                t_ms: 500,
                record: Record::Link {
                    port: 4,
                    up: true,
                    cause: Cause::Status,
                    origin: 11,
                },
            },
            Entry {
                switch: 11,
                t_ms: 0,
                record: Record::Header { version: 1, build: 7 },
            },
            Entry {
                switch: 14,
                t_ms: 950,
                record: Record::Border { known: false },
            },
            Entry {
                switch: 14,
                t_ms: 990,
                record: Record::Full,
            },
        ];
        assert_eq!(
            to_csv(&entries),
            "t_ms,switch,record,port,state,cause,origin,detail\n\
             0,11,header,,,,,version=1 build=7\n\
             100,11,link,4,down,probe_silence,,\n\
             500,13,link,4,up,status,11,\n\
             900,12,counts,,,,,status_rejected=2 hello_refused=1\n\
             950,14,border,,unknown,,,\n\
             990,14,full,,,,,\n"
        );
    }
}
