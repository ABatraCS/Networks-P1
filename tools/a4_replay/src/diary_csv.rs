//! The decoded diary as one CSV table, by time then switch; drops get one
//! row per port.
use crate::diary::{Entry, Record, WASM_PAGE_BYTES, kind_label, probe_intact};

/// record, port, state, cause, origin, detail
type Row = (&'static str, String, &'static str, &'static str, String, String);

fn row(record: &'static str, state: &'static str, detail: String) -> Row {
    (record, String::new(), state, "", String::new(), detail)
}

fn pairs<T>(items: &[(T, u64)], label: impl Fn(&T) -> &'static str) -> String {
    items.iter().map(|(k, n)| format!("{}={n}", label(k))).collect::<Vec<_>>().join(" ")
}

fn rows(record: &Record) -> Vec<Row> {
    match record {
        Record::Header { version, build, window_ms, every } => {
            let every: Vec<String> = every.iter().map(u64::to_string).collect();
            vec![row("header", "", format!("version={version} build={build} window_ms={window_ms} every={}", every.join("/")))]
        }
        Record::Link { port, up, cause, origin } => vec![(
            "link",
            port.to_string(),
            if *up { "up" } else { "down" },
            cause.label(),
            if *origin == 0 { String::new() } else { origin.to_string() },
            String::new(),
        )],
        Record::Border { known } => vec![row("border", if *known { "known" } else { "unknown" }, String::new())],
        Record::Counts(counts) => vec![row("counts", "", pairs(counts, |c| c.label()))],
        Record::OrdinaryFull => vec![row("full", "ordinary", String::new())],
        Record::AuditFull => vec![row("full", "evidence", String::new())],
        Record::Full { everything } => vec![row("full", if *everything { "all" } else { "periodic" }, String::new())],
        Record::Drops(ports) => ports
            .iter()
            .map(|d| {
                let queues: Vec<String> = d.queues.iter().map(u32::to_string).collect();
                let detail = format!("dropped={} policy={} queues={}", d.dropped, d.policy, queues.join("/"));
                ("drops", d.port.to_string(), "", "", String::new(), detail)
            })
            .collect(),
        Record::Inject { refused } => vec![row("inject", "", format!("refused {}", pairs(refused, |p| p.label())))],
        Record::Routes { added, removed, default } => {
            let default = default.map_or("none".to_string(), |p| p.to_string());
            vec![row("routes", "", format!("added={added} removed={removed} default={default}"))]
        }
        Record::EscapeProbe { rendered } if probe_intact(rendered) => vec![row("escape_probe", "intact", String::new())],
        Record::EscapeProbe { rendered } => {
            let hex: String = rendered.iter().map(|b| format!("{b:02x}")).collect();
            vec![row("escape_probe", "changed", format!("rendered={hex}"))]
        }
        Record::SelfCheck { counters_seen, first_trace_ms, rejected_replies, inject_refusals, memory_pages } => vec![row(
            "selfcheck",
            "",
            format!(
                "counters_seen={} first_trace_ms={first_trace_ms} rejected_replies={rejected_replies} inject_refusals={inject_refusals}{}",
                *counters_seen as u8,
                memory_pages.map(|pages| format!(" memory_bytes={}", pages * WASM_PAGE_BYTES)).unwrap_or_default()
            ),
        )],
        Record::Coverage(omitted) => {
            let detail = omitted.iter().map(|(k, n)| format!("{}={n}", kind_label(*k))).collect::<Vec<_>>().join(" ");
            vec![row("coverage", "", detail)]
        }
        Record::Tier1Drop { dscp_mask } => {
            let names = ["", "web", "video", "calls", "trading"];
            let classes: Vec<String> = (0..64)
                .filter(|d| dscp_mask & (1u64 << d) != 0)
                .map(|d| names.get(d).filter(|n| !n.is_empty()).map_or(format!("dscp{d}"), |n| n.to_string()))
                .collect();
            let detail = if *dscp_mask == u64::MAX { "all".to_string() } else { classes.join("/") };
            vec![row("tier1_drop", "", format!("classes={detail}"))]
        }
        Record::Delivery(rows) => vec![row("delivery", "", format!("count={}", rows.len()))],
        Record::DropCauses(causes) => vec![row("drop_causes", "", format!("count={}", causes.len()))],
        Record::LinkDelay(ports) => vec![row("link_delay", "", format!("count={}", ports.len()))],
        Record::PeerHeartbeats(ports) => vec![row("peer_heartbeats", "", format!("count={}", ports.len()))],
        Record::PeerEvidence(ports) => vec![row("peer_evidence", "", format!("count={}", ports.len()))],
        Record::BorderRtt(ports) => vec![row("border_rtt", "", format!("count={}", ports.len()))],
        Record::RoutesOffered(routes) => vec![row("routes_offered", "", format!("count={}", routes.len()))],
        Record::Ports { queue_bytes, borders } => {
            vec![row("ports", "", format!("queue_bytes={queue_bytes} count={}", borders.len()))]
        }
        Record::Fill { seq } => vec![row("fill", "", format!("seq={seq}"))],
        Record::LogFull { dropped } => vec![row("log_full", "", format!("dropped={dropped}"))],
        Record::Cut { bytes } => vec![row("cut", "", format!("bytes={bytes}"))],
    }
}

pub fn to_csv(entries: &[Entry]) -> String {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by_key(|e| (e.t_ms, e.switch));
    let header = "t_ms,switch,record,port,state,cause,origin,detail\n".to_string();
    sorted.iter().flat_map(|e| rows(&e.record).into_iter().map(move |r| (e, r))).fold(
        header,
        |mut csv, (e, (name, port, state, cause, origin, detail))| {
            csv.push_str(&format!("{},{},{name},{port},{state},{cause},{origin},{detail}\n", e.t_ms, e.switch));
            csv
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diary::{Cause, Counter, PortDrop, Proto};
    use crate::website_model as website_log;

    fn at(t_ms: u32, switch: u32, record: Record) -> Entry {
        Entry { switch, t_ms, record }
    }

    #[test]
    fn offered_routes_and_ports_are_summarised_in_the_main_csv() {
        let entries = vec![
            at(0, 11, Record::RoutesOffered(vec![])),
            at(0, 11, Record::Ports { queue_bytes: 12_500, borders: vec![] }),
        ];
        assert_eq!(
            to_csv(&entries),
            "t_ms,switch,record,port,state,cause,origin,detail\n\
             0,11,routes_offered,,,,,count=0\n\
             0,11,ports,,,,,queue_bytes=12500 count=0\n"
        );
    }

    #[test]
    fn delivery_drop_causes_and_link_delay_are_summarised_in_the_main_csv() {
        let entries = vec![
            at(0, 11, Record::Delivery(vec![])),
            at(0, 11, Record::DropCauses(vec![])),
            at(0, 11, Record::LinkDelay(vec![])),
            at(0, 11, Record::BorderRtt(vec![])),
        ];
        assert_eq!(
            to_csv(&entries),
            "t_ms,switch,record,port,state,cause,origin,detail\n\
             0,11,delivery,,,,,count=0\n\
             0,11,drop_causes,,,,,count=0\n\
             0,11,link_delay,,,,,count=0\n\
             0,11,border_rtt,,,,,count=0\n"
        );
    }

    #[test]
    fn the_csv_sorts_by_time_and_names_every_record() {
        let probe = website_log::escape(&(0..=0xff).collect::<Vec<u8>>());
        let entries = vec![
            at(900, 12, Record::Counts(vec![(Counter::StatusRejected, 2), (Counter::HelloRefused, 1)])),
            at(100, 11, Record::Link { port: 4, up: false, cause: Cause::ProbeSilence, origin: 0 }),
            at(500, 13, Record::Link { port: 4, up: true, cause: Cause::Status, origin: 11 }),
            at(0, 11, Record::Header { version: 3, build: 7, window_ms: 1000, every: [8, 8, 4, 2] }),
            at(0, 14, Record::EscapeProbe { rendered: probe }),
            at(0, 14, Record::EscapeProbe { rendered: b"\x00\\t".to_vec() }),
            at(0, 14, Record::Fill { seq: 3 }),
            at(0, 14, Record::Cut { bytes: 40 }),
            at(
                901,
                12,
                Record::SelfCheck { counters_seen: false, first_trace_ms: 102, rejected_replies: 2, inject_refusals: 0, memory_pages: Some(17) },
            ),
            at(902, 12, Record::Coverage(vec![(5, 3), (14, 1)])),
            at(990, 0, Record::LogFull { dropped: 7 }),
            at(950, 14, Record::Border { known: false }),
            at(960, 11, Record::Routes { added: 2, removed: 1, default: Some(3) }),
            at(961, 12, Record::Routes { added: 0, removed: 4, default: None }),
            at(
                900,
                12,
                Record::Drops(vec![
                    PortDrop { port: 2, dropped: 5, policy: 1, queues: vec![0, 4, 1] },
                    PortDrop { port: 3, dropped: 1, policy: 0, queues: vec![1] },
                ]),
            ),
            at(900, 12, Record::Inject { refused: vec![(Proto::Hello, 900), (Proto::Lsa, 40)] }),
            at(990, 14, Record::Full { everything: false }),
            at(991, 14, Record::Full { everything: true }),
        ];
        assert_eq!(
            to_csv(&entries),
            "t_ms,switch,record,port,state,cause,origin,detail\n\
             0,11,header,,,,,version=3 build=7 window_ms=1000 every=8/8/4/2\n\
             0,14,escape_probe,,intact,,,\n\
             0,14,escape_probe,,changed,,,rendered=005c74\n\
             0,14,fill,,,,,seq=3\n\
             0,14,cut,,,,,bytes=40\n\
             100,11,link,4,down,probe_silence,,\n\
             500,13,link,4,up,status,11,\n\
             900,12,counts,,,,,status_rejected=2 hello_refused=1\n\
             900,12,drops,2,,,,dropped=5 policy=1 queues=0/4/1\n\
             900,12,drops,3,,,,dropped=1 policy=0 queues=1\n\
             900,12,inject,,,,,refused hello=900 lsa=40\n\
             901,12,selfcheck,,,,,counters_seen=0 first_trace_ms=102 rejected_replies=2 inject_refusals=0 memory_bytes=1114112\n\
             902,12,coverage,,,,,drops=3 routes_offered=1\n\
             950,14,border,,unknown,,,\n\
             960,11,routes,,,,,added=2 removed=1 default=3\n\
             961,12,routes,,,,,added=0 removed=4 default=none\n\
             990,0,log_full,,,,,dropped=7\n\
             990,14,full,,periodic,,,\n\
             991,14,full,,all,,,\n"
        );
    }
}
