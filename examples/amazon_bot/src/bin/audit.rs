//! Native-only comparison of captured profiles with full simulator packet events.
use amazon_bot::{Profile, RECORD_LEN, SECONDS};
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use std::collections::BTreeMap;
fn main() {
    let path = std::env::args().nth(1).expect("audit TRACE.simlog");
    let frames = decode_all(&std::fs::read(path).unwrap()).unwrap();
    let delay = frames
        .iter()
        .find_map(|f| match &f.event {
            LogEvent::SwitchAdded { id: 7, config, .. } => Some(
                config.config_pipe_latency_ns
                    + std::time::Duration::from_secs_f64(
                        72.0 * 8.0 / config.config_pipe_bandwidth_bps as f64,
                    )
                    .as_nanos() as u64,
            ),
            _ => None,
        })
        .expect("S7 configuration");
    let mut expected = BTreeMap::<u8, Profile>::new();
    let mut actual = BTreeMap::new();
    for frame in frames {
        match frame.event {
            LogEvent::PacketIngress {
                switch: 7,
                port,
                packet: p,
            } if (100..132).contains(&port) && p.kind == 0 && p.ip_proto == 6 => {
                let bin = frame.at_ns.saturating_sub(delay) / 1_000_000_000;
                if bin >= SECONDS as u64 {
                    continue;
                }
                let port = (port - 100) as u8;
                let e = expected.entry(port).or_insert(Profile {
                    port,
                    ip: p.ip_src,
                    multi: 0,
                    mixed_network: 0,
                    bytes: 0,
                    counts: [0; SECONDS],
                });
                e.multi |= u32::from(e.ip != p.ip_src);
                e.mixed_network |= u32::from(e.ip & 0xffff_ff00 != p.ip_src & 0xffff_ff00);
                e.bytes += p.size_bytes;
                e.counts[bin as usize] += 1;
            }
            LogEvent::TeamLogWritten { switch: 7, bytes } => {
                assert_eq!(
                    frame.at_ns,
                    39_000_000_000 + delay,
                    "unexpected final snapshot time"
                );
                assert_eq!(bytes.len() % RECORD_LEN, 0);
                for b in bytes.chunks_exact(RECORD_LEN) {
                    let p = Profile::decode(b).expect("valid capture");
                    assert!(actual.insert(p.port, p).is_none());
                }
            }
            LogEvent::TeamLogRefused { switch: 7, .. } => panic!("refused log write"),
            _ => {}
        }
    }
    assert_eq!(
        actual, expected,
        "source identity, counts, bytes, and multi-source flags must match the independent packet ledger"
    );
    println!(
        "PASS: {} ports, {} port-seconds, {} TCP packets match raw trace",
        actual.len(),
        actual.len() * SECONDS,
        actual
            .values()
            .map(|p| p.counts.iter().map(|&n| n as u64).sum::<u64>())
            .sum::<u64>()
    );
}
