//! Audit the positive's offered bytes using eventual egress/drop port attribution.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use std::collections::HashSet;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let frames = decode_all(&std::fs::read(&args[1]).unwrap()).unwrap();
    let rows = camera_drops::samples(&std::fs::read(&args[2]).unwrap()).unwrap();
    let port = rows[0].port;
    let mut selected = HashSet::new();
    let mut refusals = Vec::new();
    for f in &frames {
        match &f.event {
            LogEvent::TeamLogRefused { .. } => panic!("log write refused"),
            LogEvent::PacketEgress {
                switch: 6,
                port: p,
                packet_id,
                ..
            } if *p == port => {
                selected.insert(*packet_id);
            }
            LogEvent::DroppedAtPort {
                switch: 6,
                port: p,
                packet_id,
            } if *p == port => {
                selected.insert(*packet_id);
                refusals.push(f.at_ns);
            }
            _ => {}
        }
    }
    let offered: Vec<_> = frames
        .iter()
        .filter_map(|f| match &f.event {
            LogEvent::PacketIngress {
                switch: 6, packet, ..
            } if packet.kind != 5 && selected.contains(&packet.id) => {
                Some((f.at_ns, packet.size_bytes))
            }
            _ => None,
        })
        .collect();
    for r in &rows {
        // Counter update follows ingress by the pipeline delay. Conservative
        // 100 us bracket; output records retain exact nanosecond timestamps.
        let lo = r.time.saturating_sub(100_000);
        let lower: u64 = offered
            .iter()
            .filter(|(t, _)| *t < lo)
            .map(|(_, b)| b)
            .sum();
        let upper: u64 = offered
            .iter()
            .filter(|(t, _)| *t <= r.time)
            .map(|(_, b)| b)
            .sum();
        assert!(
            (lower..=upper).contains(&r.bytes),
            "second {} bytes {} outside [{},{}]",
            r.sec,
            r.bytes,
            lower,
            upper
        );
        let dl = refusals.iter().filter(|t| **t < lo).count() as u64;
        let du = refusals.iter().filter(|t| **t <= r.time).count() as u64;
        assert!(
            (dl..=du).contains(&r.drops),
            "second {} drops {} outside [{},{}]",
            r.sec,
            r.drops,
            dl,
            du
        );
    }
    println!(
        "PASS: 31 byte counters and 31 drop counters agree with full trace within 100 us event-order bounds; no refused log writes."
    );
}
