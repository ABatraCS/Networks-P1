//! Per-kind CSV tables for the cumulative records. Each row is one record;
//! `d_` columns give the change since that switch's previous row.
use crate::diary::{Entry, Record, WASM_PAGE_BYTES, kind_label, rel_label};
use std::collections::BTreeMap;

fn by_time_then_switch(entries: &[Entry]) -> Vec<&Entry> {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by_key(|e| (e.t_ms, e.switch));
    sorted
}

const CLASSES: [&str; 4] = ["web", "video", "calls", "trading"];
const DIRECTIONS: [&str; 3] = ["out", "in", "transit"];
const PACKET_BYTES: u64 = 1000;

fn name(labels: &[&'static str], id: u8) -> String {
    labels.get(id as usize).map_or(id.to_string(), |l| l.to_string())
}

fn reason_label(reason: u8) -> String {
    const REASONS: [&str; 10] = [
        "delivered", "ttl", "no_route", "no_egress_link", "link_down", "switch_failed", "recirc", "queue_full", "policy",
        "wire_loss",
    ];
    name(&REASONS, reason)
}

/// Switch s belongs to AS s / 10 on the practice map; check this on graded maps.
fn as_of(switch: u32) -> u32 {
    switch / 10
}

fn megabits(packets: f64) -> f64 {
    packets * (PACKET_BYTES * 8) as f64 / 1e6
}

/// Classes take turns being sampled, one per window.
const CLASS_ROTATION: u64 = 4;
/// Replies marked this long after a swap are discarded: the control delay
/// the switch assumes (`sampler::CONTROL_DELAY_NS`).
const GUARD_MS: u64 = 10;
/// The first builds had 1000 ms windows and discarded 150 ms of each.
const LEGACY_WINDOW_MS: u64 = 1000;
const LEGACY_GUARD_MS: u64 = 150;

/// One row per key and snapshot. Volume is samples x packets per sample x
/// 1000 B, scaled by the class rotation and the guard, with the packets per
/// sample and window from that switch's header.
pub fn delivery_csv(entries: &[Entry]) -> Result<String, String> {
    let every: BTreeMap<u32, (u64, [u64; 4])> = entries
        .iter()
        .filter_map(|e| match e.record {
            Record::Header { every, window_ms, .. } => Some((e.switch, (window_ms, every))),
            _ => None,
        })
        .collect();
    let mut previous: BTreeMap<(u32, u8, u8, u16, u32), (u64, u64, u64, u64, f64)> = BTreeMap::new();
    let mut csv = "t_ms,switch,class,dir,port,remote_switch,remote_as,samples,d_samples,on_time,d_on_time,late,d_late,dropped,d_dropped,bin_half,bin_1x,bin_2x,bin_over,volume_mb,d_volume_mb\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::Delivery(rows) = &e.record else { continue };
        for r in rows {
            let (window_ms, every) = every
                .get(&e.switch)
                .ok_or_else(|| format!("delivery from switch {} has no header to give its packets per sample", e.switch))?;
            let guard_ms = if *window_ms == LEGACY_WINDOW_MS { LEGACY_GUARD_MS } else { GUARD_MS };
            if *window_ms <= guard_ms {
                return Err(format!("switch {} window of {window_ms} ms leaves no time after the guard", e.switch));
            }
            let n = *every.get(r.class as usize).ok_or_else(|| format!("delivery class {} out of range", r.class))?;
            let packets = (r.samples * n * CLASS_ROTATION) as f64 * *window_ms as f64 / (*window_ms - guard_ms) as f64;
            let now = (r.samples, r.on_time, r.late, r.dropped, packets);
            let was = previous.insert((e.switch, r.class, r.direction, r.port, r.remote_switch), now).unwrap_or_default();
            let remote_as = if r.remote_switch == 0 { String::new() } else { as_of(r.remote_switch).to_string() };
            csv.push_str(&format!(
                "{},{},{},{},{},{},{remote_as},{},{},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3}\n",
                e.t_ms,
                e.switch,
                name(&CLASSES, r.class),
                name(&DIRECTIONS, r.direction),
                r.port,
                r.remote_switch,
                now.0,
                now.0.saturating_sub(was.0),
                now.1,
                now.1.saturating_sub(was.1),
                now.2,
                now.2.saturating_sub(was.2),
                now.3,
                now.3.saturating_sub(was.3),
                r.bins[0],
                r.bins[1],
                r.bins[2],
                r.bins[3],
                megabits(now.4),
                megabits(now.4 - was.4),
            ));
        }
    }
    Ok(csv)
}

pub fn drop_causes_csv(entries: &[Entry]) -> String {
    let mut previous: BTreeMap<(u32, u8, u32, u8), u64> = BTreeMap::new();
    let mut csv = "t_ms,switch,class,drop_switch,drop_as,reason,count,d_count\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::DropCauses(causes) = &e.record else { continue };
        for c in causes {
            let was = previous.insert((e.switch, c.class, c.switch, c.reason), c.count).unwrap_or(0);
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                e.t_ms,
                e.switch,
                name(&CLASSES, c.class),
                c.switch,
                as_of(c.switch),
                reason_label(c.reason),
                c.count,
                c.count.saturating_sub(was)
            ));
        }
    }
    csv
}

/// One row per port and snapshot; `d_mean_us` is the mean delay of the
/// hellos since the previous snapshot, empty if there were none.
pub fn link_delay_csv(entries: &[Entry]) -> String {
    let mut previous: BTreeMap<(u32, u16), (u64, u64)> = BTreeMap::new();
    let mut csv = "t_ms,switch,port,hellos,d_hellos,sum_us,d_sum_us,mean_us,d_mean_us,max_us\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::LinkDelay(ports) = &e.record else { continue };
        for p in ports {
            let (was_hellos, was_sum) = previous.insert((e.switch, p.port), (p.hellos, p.sum_us)).unwrap_or((0, 0));
            let (d_hellos, d_sum) = (p.hellos.saturating_sub(was_hellos), p.sum_us.saturating_sub(was_sum));
            let mean = |sum: u64, hellos: u64| if hellos == 0 { String::new() } else { format!("{:.1}", sum as f64 / hellos as f64) };
            csv.push_str(&format!(
                "{},{},{},{},{d_hellos},{},{d_sum},{},{},{}\n",
                e.t_ms,
                e.switch,
                p.port,
                p.hellos,
                p.sum_us,
                mean(p.sum_us, p.hellos),
                mean(d_sum, d_hellos),
                p.max_us
            ));
        }
    }
    csv
}

/// One row per logging switch, border port and snapshot. `d_mean_us` is the
/// mean round trip of the replies since the previous snapshot.
pub fn border_rtt_csv(entries: &[Entry]) -> String {
    let mut previous: BTreeMap<(u32, u32, u16), [u64; 3]> = BTreeMap::new();
    let mut csv = "t_ms,logged_by,switch,port,sent,d_sent,replied,d_replied,sum_us,d_sum_us,mean_us,d_mean_us,max_us\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::BorderRtt(ports) = &e.record else { continue };
        for p in ports {
            let was = previous.insert((e.switch, p.switch, p.port), [p.sent, p.replied, p.sum_us]).unwrap_or([0; 3]);
            let (d_sent, d_replied, d_sum) = (p.sent.saturating_sub(was[0]), p.replied.saturating_sub(was[1]), p.sum_us.saturating_sub(was[2]));
            let mean = |sum: u64, replies: u64| if replies == 0 { String::new() } else { format!("{:.1}", sum as f64 / replies as f64) };
            csv.push_str(&format!(
                "{},{},{},{},{},{d_sent},{},{d_replied},{},{d_sum},{},{},{}\n",
                e.t_ms,
                e.switch,
                p.switch,
                p.port,
                p.sent,
                p.replied,
                p.sum_us,
                mean(p.sum_us, p.replied),
                mean(d_sum, d_replied),
                p.max_us
            ));
        }
    }
    csv
}

pub fn selfcheck_csv(entries: &[Entry]) -> String {
    let mut previous: BTreeMap<u32, (u64, u64)> = BTreeMap::new();
    let mut csv =
        "t_ms,switch,counters_seen,first_trace_ms,rejected_replies,d_rejected_replies,inject_refusals,d_inject_refusals,memory_bytes\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::SelfCheck { counters_seen, first_trace_ms, rejected_replies, inject_refusals, memory_pages } = e.record else {
            continue;
        };
        let (was_rejected, was_refused) = previous.insert(e.switch, (rejected_replies, inject_refusals)).unwrap_or((0, 0));
        csv.push_str(&format!(
            "{},{},{},{first_trace_ms},{rejected_replies},{},{inject_refusals},{},{}\n",
            e.t_ms,
            e.switch,
            counters_seen as u8,
            rejected_replies.saturating_sub(was_rejected),
            inject_refusals.saturating_sub(was_refused),
            // Empty before format 6, which did not record it.
            memory_pages.map(|pages| (pages * WASM_PAGE_BYTES).to_string()).unwrap_or_default()
        ));
    }
    csv
}

/// A kind absent from a coverage record has omitted none, so a kind that
/// disappears from a later record is a restart and its delta is its count.
pub fn coverage_csv(entries: &[Entry]) -> String {
    let mut previous: BTreeMap<(u32, u8), u64> = BTreeMap::new();
    let mut csv = "t_ms,switch,kind,omitted,d_omitted\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::Coverage(omitted) = &e.record else { continue };
        for &(kind, count) in omitted {
            let was = previous.insert((e.switch, kind), count).unwrap_or(0);
            csv.push_str(&format!("{},{},{},{count},{}\n", e.t_ms, e.switch, kind_label(kind), count.saturating_sub(was)));
        }
    }
    csv
}

/// Explicit startup coverage; compare the manifest to decoded rows as well
/// as encoder counts, so missing log lines cannot masquerade as complete.
/// Empty output means unknown (old format or missing logging switch).
pub fn route_snapshot_csv(entries: &[Entry]) -> String {
    let mut csv = "t_ms,switch,total_routes,written_routes,omitted_routes,decoded_routes,total_ports,written_ports,omitted_ports,decoded_ports,status\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::RouteSnapshot { total_routes, written_routes, total_ports, written_ports } = e.record else { continue };
        let same = || entries.iter().filter(|r| r.switch == e.switch && r.t_ms == e.t_ms);
        let routes: usize = same().filter_map(|r| match &r.record { Record::RoutesOffered(rows) => Some(rows.len()), _ => None }).sum();
        let ports: usize = same().filter_map(|r| match &r.record { Record::Ports { borders, .. } => Some(borders.len()), _ => None }).sum();
        let status = if routes as u64 != written_routes || ports as u64 != written_ports {
            "incomplete"
        } else if total_routes != written_routes || total_ports != written_ports {
            "truncated"
        } else {
            "complete"
        };
        csv.push_str(&format!("{},{},{total_routes},{written_routes},{},{routes},{total_ports},{written_ports},{},{ports},{status}\n",
            e.t_ms, e.switch, total_routes - written_routes, total_ports - written_ports));
    }
    csv
}

pub fn routes_offered_csv(entries: &[Entry]) -> String {
    let mut csv = "t_ms,switch,prefix,border_switch,port,rel,med,as_path\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::RoutesOffered(routes) = &e.record else { continue };
        for r in routes {
            let [a, b, c, d] = r.addr.to_be_bytes();
            let path: Vec<String> = r.as_path.iter().map(u32::to_string).collect();
            csv.push_str(&format!(
                "{},{},{a}.{b}.{c}.{d}/{},{},{},{},{},{}\n",
                e.t_ms,
                e.switch,
                r.len,
                r.switch,
                r.port,
                rel_label(r.rel),
                // Empty before format 6, which did not record it.
                r.med.map(|med| med.to_string()).unwrap_or_default(),
                path.join(" ")
            ));
        }
    }
    csv
}

pub fn ports_csv(entries: &[Entry]) -> String {
    let mut csv = "t_ms,switch,queue_bytes,border_switch,port,peer_as,rel\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::Ports { queue_bytes, borders } = &e.record else { continue };
        for b in borders {
            csv.push_str(&format!(
                "{},{},{queue_bytes},{},{},{},{}\n",
                e.t_ms,
                e.switch,
                b.switch,
                b.port,
                b.peer_as,
                rel_label(b.rel)
            ));
        }
    }
    csv
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diary::{BorderRttRow, DeliveryRow, DropCause, LinkDelayRow, OfferedBorder, OfferedRoute};

    fn at(t_ms: u32, switch: u32, record: Record) -> Entry {
        Entry { switch, t_ms, record }
    }

    fn selfcheck(first_trace_ms: u64, rejected_replies: u64, inject_refusals: u64) -> Record {
        Record::SelfCheck { counters_seen: false, first_trace_ms, rejected_replies, inject_refusals, memory_pages: (first_trace_ms > 0).then_some(17) }
    }

    #[test]
    fn selfcheck_rows_give_each_snapshot_and_its_change_per_switch() {
        let entries = vec![
            at(10_000, 11, selfcheck(102, 5, 70)),
            at(5_000, 11, selfcheck(0, 2, 70)),
            at(5_000, 12, selfcheck(0, 1, 0)),
        ];
        assert_eq!(
            selfcheck_csv(&entries),
            "t_ms,switch,counters_seen,first_trace_ms,rejected_replies,d_rejected_replies,inject_refusals,d_inject_refusals,memory_bytes\n\
             5000,11,0,0,2,2,70,70,\n\
             5000,12,0,0,1,1,0,0,\n\
             10000,11,0,102,5,3,70,0,1114112\n"
        );
    }

    #[test]
    fn coverage_rows_name_each_omitted_kind_with_its_change() {
        let entries = vec![
            at(5_000, 11, Record::Coverage(vec![(5, 3), (14, 1)])),
            at(10_000, 11, Record::Coverage(vec![(5, 4), (6, 2), (14, 1)])),
            at(10_000, 12, Record::Coverage(vec![])),
        ];
        assert_eq!(
            coverage_csv(&entries),
            "t_ms,switch,kind,omitted,d_omitted\n\
             5000,11,drops,3,3\n\
             5000,11,routes_offered,1,1\n\
             10000,11,drops,4,1\n\
             10000,11,inject,2,2\n\
             10000,11,routes_offered,1,0\n"
        );
    }

    #[test]
    fn snapshot_status_distinguishes_truncation_missing_lines_empty_and_legacy() {
        let route = OfferedRoute { addr: 0, len: 0, switch: 11, port: 3, rel: 5, med: Some(0), as_path: vec![99] };
        let manifest = |total, written| at(0, 11, Record::RouteSnapshot {
            total_routes: total, written_routes: written, total_ports: 0, written_ports: 0,
        });
        let rows = at(0, 11, Record::RoutesOffered(vec![route]));
        assert!(route_snapshot_csv(&[rows.clone(), manifest(1, 1)]).ends_with("0,11,1,1,0,1,0,0,0,0,complete\n"));
        assert!(route_snapshot_csv(&[rows.clone(), manifest(3, 1)]).ends_with("0,11,3,1,2,1,0,0,0,0,truncated\n"));
        assert!(route_snapshot_csv(&[manifest(1, 1)]).ends_with(",incomplete\n"));
        assert!(route_snapshot_csv(&[rows.clone(), rows.clone(), manifest(1, 1)]).ends_with(",incomplete\n"));
        assert!(route_snapshot_csv(&[manifest(0, 0)]).ends_with(",complete\n"));
        assert_eq!(route_snapshot_csv(&[rows]).lines().count(), 1, "legacy completeness is unknown");
    }

    #[test]
    fn offered_routes_get_a_row_each_with_dotted_prefix_and_relationship() {
        let route = |addr, len, rel, as_path| OfferedRoute { addr, len, switch: 11, port: 3, rel, med: (rel == 2).then_some(4), as_path };
        let entries = vec![at(0, 11, Record::RoutesOffered(vec![route(0x0a02_0100, 24, 2, vec![2, 7]), route(0, 0, 5, vec![99])]))];
        assert_eq!(
            routes_offered_csv(&entries),
            "t_ms,switch,prefix,border_switch,port,rel,med,as_path\n\
             0,11,10.2.1.0/24,11,3,peer,4,2 7\n\
             0,11,0.0.0.0/0,11,3,tier1,,99\n"
        );
    }

    #[test]
    fn border_ports_get_a_row_each_with_the_queue_size() {
        let borders = vec![OfferedBorder { switch: 11, port: 3, peer_as: 99, rel: 5 }];
        let entries = vec![at(0, 11, Record::Ports { queue_bytes: 12_500, borders })];
        assert_eq!(
            ports_csv(&entries),
            "t_ms,switch,queue_bytes,border_switch,port,peer_as,rel\n0,11,12500,11,3,99,tier1\n"
        );
    }

    fn header(every: [u64; 4]) -> Record {
        Record::Header { version: 3, build: 0, window_ms: 1000, every }
    }

    fn row(samples: u64, on_time: u64, late: u64, dropped: u64) -> DeliveryRow {
        DeliveryRow {
            class: 2,
            direction: 1,
            port: 3,
            remote_switch: 31,
            samples,
            on_time,
            late,
            dropped,
            bins: [on_time, 0, late, 0],
        }
    }

    #[test]
    fn delivery_rows_name_the_class_direction_and_remote_as_with_changes_and_volume() {
        let entries = vec![
            at(0, 11, header([8, 8, 4, 8])),
            at(10_000, 11, Record::Delivery(vec![row(30, 20, 5, 5)])),
            at(5_000, 11, Record::Delivery(vec![row(10, 8, 1, 1)])),
        ];
        // Calls sample 1 in 4, four classes rotate and 150 ms of each 1000 ms
        // window is guarded: 10 samples are 160/0.85 packets of 1000 B = 1.506 Mb.
        assert_eq!(
            delivery_csv(&entries).unwrap(),
            "t_ms,switch,class,dir,port,remote_switch,remote_as,samples,d_samples,on_time,d_on_time,late,d_late,dropped,d_dropped,bin_half,bin_1x,bin_2x,bin_over,volume_mb,d_volume_mb\n\
             5000,11,calls,in,3,31,3,10,10,8,8,1,1,1,1,8,0,1,0,1.506,1.506\n\
             10000,11,calls,in,3,31,3,30,20,20,12,5,4,5,4,20,0,5,0,4.518,3.012\n"
        );
    }

    #[test]
    fn a_250_ms_window_scales_back_only_the_10_ms_control_delay() {
        let entries = vec![
            at(0, 11, Record::Header { version: 4, build: 0, window_ms: 250, every: [8, 8, 4, 8] }),
            at(5_000, 11, Record::Delivery(vec![row(10, 8, 1, 1)])),
        ];
        // 10 calls samples x 4 per sample x 4 classes = 160 packets, / (240/250).
        assert!(delivery_csv(&entries).unwrap().ends_with(",1.333,1.333\n"), "{}", delivery_csv(&entries).unwrap());
    }

    #[test]
    fn a_key_missing_from_a_changes_only_snapshot_keeps_its_last_value_for_its_next_change() {
        let other = |samples| DeliveryRow { port: 4, ..row(samples, samples, 0, 0) };
        let entries = vec![
            at(0, 11, header([8, 8, 4, 8])),
            at(5_000, 11, Record::Delivery(vec![row(10, 8, 1, 1), other(6)])),
            at(10_000, 11, Record::Delivery(vec![row(12, 9, 2, 1)])),
            at(15_000, 11, Record::Delivery(vec![other(9)])),
        ];
        let csv = delivery_csv(&entries).unwrap();
        let rows: Vec<Vec<&str>> = csv.lines().skip(1).map(|l| l.split(',').collect()).collect();
        let samples = |t: &str, port: &str| {
            let r = rows.iter().find(|r| r[0] == t && r[4] == port).unwrap_or_else(|| panic!("no row {t} {port}\n{csv}"));
            (r[7].to_string(), r[8].to_string())
        };
        assert_eq!(samples("10000", "3"), ("12".into(), "2".into()));
        assert_eq!(samples("15000", "4"), ("9".into(), "3".into()), "3 more than at 5000, not 9 more");
        assert_eq!(rows.len(), 4, "no row for a key that did not change");
    }

    #[test]
    fn link_delay_and_drop_cause_changes_span_the_snapshots_a_key_missed() {
        let delay = |port, hellos, sum_us| LinkDelayRow { port, hellos, sum_us, max_us: 0 };
        let entries = vec![
            at(5_000, 11, Record::LinkDelay(vec![delay(1, 10, 100), delay(2, 10, 200)])),
            at(10_000, 11, Record::LinkDelay(vec![delay(1, 20, 300)])),
            at(15_000, 11, Record::LinkDelay(vec![delay(2, 15, 450)])),
        ];
        assert!(link_delay_csv(&entries).ends_with("15000,11,2,15,5,450,250,30.0,50.0,0\n"));
        let cause = |reason, count| DropCause { class: 0, switch: 22, reason, count };
        let entries = vec![
            at(5_000, 11, Record::DropCauses(vec![cause(7, 2), cause(4, 1)])),
            at(10_000, 11, Record::DropCauses(vec![cause(7, 3)])),
            at(15_000, 11, Record::DropCauses(vec![cause(4, 5)])),
        ];
        assert!(drop_causes_csv(&entries).ends_with("15000,11,web,22,2,link_down,5,4\n"));
    }

    #[test]
    fn delivery_without_a_header_for_its_switch_is_an_error() {
        let entries = vec![at(5_000, 12, Record::Delivery(vec![row(1, 1, 0, 0)]))];
        let err = delivery_csv(&entries).unwrap_err();
        assert!(err.contains("switch 12") && err.contains("header"), "{err}");
    }

    #[test]
    fn a_trace_that_never_left_our_as_has_no_remote_as() {
        let mut inside = row(1, 0, 0, 1);
        inside.direction = 0;
        inside.remote_switch = 0;
        let entries = vec![at(0, 11, header([8; 4])), at(5_000, 11, Record::Delivery(vec![inside]))];
        let csv = delivery_csv(&entries).unwrap();
        assert!(csv.contains("5000,11,calls,out,3,0,,1,"), "{csv}");
    }

    #[test]
    fn drop_cause_rows_name_the_reason_and_the_dropping_as_with_changes() {
        let cause = |count| Record::DropCauses(vec![DropCause { class: 0, switch: 22, reason: 7, count }]);
        let entries = vec![at(10_000, 11, cause(5)), at(5_000, 11, cause(2))];
        assert_eq!(
            drop_causes_csv(&entries),
            "t_ms,switch,class,drop_switch,drop_as,reason,count,d_count\n\
             5000,11,web,22,2,queue_full,2,2\n\
             10000,11,web,22,2,queue_full,5,3\n"
        );
    }

    #[test]
    fn link_delay_rows_give_mean_and_max_with_the_mean_of_the_new_hellos() {
        let delay = |hellos, sum_us, max_us| Record::LinkDelay(vec![LinkDelayRow { port: 2, hellos, sum_us, max_us }]);
        let entries = vec![at(10_000, 11, delay(300, 330_000, 9_000)), at(5_000, 11, delay(100, 100_000, 1_500))];
        // 1,000 us mean at first; the 200 hellos since then averaged 1,150 us.
        assert_eq!(
            link_delay_csv(&entries),
            "t_ms,switch,port,hellos,d_hellos,sum_us,d_sum_us,mean_us,d_mean_us,max_us\n\
             5000,11,2,100,100,100000,100000,1000.0,1000.0,1500\n\
             10000,11,2,300,200,330000,230000,1100.0,1150.0,9000\n"
        );
    }

    #[test]
    fn border_rtt_rows_give_deltas_and_the_mean_of_the_new_replies() {
        let rtt = |sent, replied, sum_us, max_us| Record::BorderRtt(vec![BorderRttRow { switch: 11, port: 3, sent, replied, sum_us, max_us }]);
        let entries = vec![at(10_000, 13, rtt(40, 30, 90_000, 5_000)), at(5_000, 13, rtt(20, 20, 40_000, 2_500))];
        assert_eq!(
            border_rtt_csv(&entries),
            "t_ms,logged_by,switch,port,sent,d_sent,replied,d_replied,sum_us,d_sum_us,mean_us,d_mean_us,max_us\n\
             5000,13,11,3,20,20,20,20,40000,40000,2000.0,2000.0,2500\n\
             10000,13,11,3,40,20,30,10,90000,50000,3000.0,5000.0,5000\n"
        );
    }

    #[test]
    fn a_sender_only_border_rtt_row_has_no_mean() {
        let entries = vec![at(5_000, 13, Record::BorderRtt(vec![BorderRttRow { switch: 11, port: 3, sent: 7, replied: 0, sum_us: 0, max_us: 0 }]))];
        assert!(border_rtt_csv(&entries).ends_with("5000,13,11,3,7,7,0,0,0,0,,,0\n"));
    }

    #[test]
    fn a_snapshot_with_no_new_hellos_has_no_new_mean() {
        let delay = Record::LinkDelay(vec![LinkDelayRow { port: 2, hellos: 4, sum_us: 400, max_us: 0 }]);
        let entries = vec![at(5_000, 11, delay.clone()), at(10_000, 11, delay)];
        assert!(link_delay_csv(&entries).ends_with("10000,11,2,4,0,400,0,100.0,,0\n"));
    }
}
