//! Independent exact source/destination ledger from full simulator ingress events.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use ddos::{Snapshot, Stats, decode};
use std::collections::BTreeMap;

fn main() {
    let path = std::env::args().nth(1).expect("audit TRACE.simlog");
    let frames = decode_all(&std::fs::read(path).unwrap()).unwrap();
    let delay = frames
        .iter()
        .find_map(|f| match &f.event {
            LogEvent::SwitchAdded { id: 2, config, .. } => Some(
                config.config_pipe_latency_ns
                    + std::time::Duration::from_secs_f64(
                        72.0 * 8.0 / config.config_pipe_bandwidth_bps as f64,
                    )
                    .as_nanos() as u64,
            ),
            _ => None,
        })
        .expect("S2 configuration");
    let mut pairs = BTreeMap::<(u8, u32, u32), (u32, u32)>::new();
    let mut first = BTreeMap::<u32, u8>::new();
    let mut bytes = Vec::new();
    for f in frames {
        match f.event {
            LogEvent::PacketIngress {
                switch: 2,
                port,
                packet: p,
            } if port >= 100 && p.kind == 0 && p.ip_proto == 17 && p.size_bytes > 0 => {
                let bin = f.at_ns.saturating_sub(delay) / 1_000_000_000;
                if bin < 39 {
                    let x = pairs.entry((bin as u8, p.ip_dst, p.ip_src)).or_default();
                    x.0 += 1;
                    x.1 += u32::try_from(p.size_bytes).unwrap();
                    first.entry(p.ip_dst).or_insert(bin as u8);
                }
            }
            LogEvent::TeamLogWritten {
                switch: 2,
                bytes: b,
            } => {
                assert!(f.at_ns >= delay);
                assert_eq!(
                    (f.at_ns - delay) % 1_000_000_000,
                    0,
                    "snapshot boundary drift"
                );
                assert_eq!(u64::from(b[3]) + 1, (f.at_ns - delay) / 1_000_000_000);
                bytes.extend(b);
            }
            LogEvent::TeamLogRefused { switch: 2, .. } => panic!("refused log write"),
            _ => {}
        }
    }
    let actual = decode(&bytes).expect("valid capture");
    let mut expected = BTreeMap::<u8, Snapshot>::new();
    for sec in 0..39 {
        expected.insert(
            sec,
            first
                .iter()
                .filter(|(_, start)| **start <= sec)
                .map(|(&dst, _)| (dst, Stats::default()))
                .collect(),
        );
    }
    let mut packets = 0u64;
    for ((sec, dst, _), (n, b)) in pairs {
        packets += n as u64;
        let s = expected.get_mut(&sec).unwrap().get_mut(&dst).unwrap();
        s.packets += n;
        s.bytes += b;
        // Deliberately spelled out independently from the logger's aggregation.
        if n >= 5 {
            s.active_sources += 1;
        }
        s.largest_source = std::cmp::max(s.largest_source, n);
    }
    assert_eq!(
        actual, expected,
        "all destination bins and source-distribution statistics"
    );
    println!(
        "PASS: 39 snapshots, {} destination-bins, {packets} raw UDP packets",
        expected.values().map(|s| s.len()).sum::<usize>()
    );
}
