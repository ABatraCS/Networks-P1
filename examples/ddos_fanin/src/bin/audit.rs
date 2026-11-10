//! Independent per-second ledger of UDP leaving S7's host ports, rebuilt
//! from full simulator events and compared with the decoded team log.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use ddos_fanin::{Bucket, Second, decode};
use std::collections::BTreeMap;

const S7: u32 = 7;
const HOST_PORTS: u16 = 100;
const SECOND_NS: u64 = 1_000_000_000;

fn main() {
    let path = std::env::args().nth(1).expect("audit TRACE.simlog");
    let frames = decode_all(&std::fs::read(&path).expect("read trace")).expect("decode trace");
    // Same snapshot offset the S2 audit measured: control pipe latency plus
    // a 72-byte message at the pipe's bandwidth.
    let delay = frames
        .iter()
        .find_map(|f| match &f.event {
            LogEvent::SwitchAdded { id: S7, config, .. } => Some(
                config.config_pipe_latency_ns
                    + std::time::Duration::from_secs_f64(72.0 * 8.0 / config.config_pipe_bandwidth_bps as f64).as_nanos() as u64,
            ),
            _ => None,
        })
        .expect("S7 configuration");
    // Packet id -> (bin, src, dst) of its latest UDP ingress at S7.
    let mut arrivals = BTreeMap::<u64, (u64, u32, u32)>::new();
    // (bin, dst, src) -> packets that S7 sent (or tried to send) out a host port.
    let mut cells = BTreeMap::<(u64, u32, u32), u32>::new();
    let mut log = Vec::new();
    let mut count = |id: u64, arrivals: &BTreeMap<u64, (u64, u32, u32)>| {
        if let Some(&(bin, src, dst)) = arrivals.get(&id) {
            *cells.entry((bin, dst, src)).or_default() += 1;
        }
    };
    for f in &frames {
        match &f.event {
            LogEvent::PacketIngress { switch: S7, packet: p, .. } if p.ip_proto == 17 => {
                arrivals.insert(p.id, (f.at_ns.saturating_sub(delay) / SECOND_NS, p.ip_src, p.ip_dst));
            }
            LogEvent::PacketEgress { switch: S7, port, packet_id, .. } if *port >= HOST_PORTS => count(*packet_id, &arrivals),
            LogEvent::DroppedAtPort { switch: S7, port, packet_id } if *port >= HOST_PORTS => count(*packet_id, &arrivals),
            LogEvent::TeamLogWritten { switch: S7, bytes } => {
                assert!(f.at_ns >= delay && (f.at_ns - delay) % SECOND_NS == 0, "snapshot boundary drift at {}", f.at_ns);
                let label = u16::from_le_bytes([bytes[1], bytes[2]]) as u64;
                assert_eq!(label + 1, (f.at_ns - delay) / SECOND_NS, "second label");
                log.extend(bytes);
            }
            LogEvent::TeamLogRefused { switch: S7, .. } => panic!("refused log write"),
            _ => {}
        }
    }
    let actual = decode(&log);
    let last = *actual.keys().next_back().expect("at least one logged second");
    assert_eq!(actual.len() as u64, last as u64 + 1, "a second is missing from the log");
    let mut expected: BTreeMap<u16, Second> = (0..=last).map(|s| (s, Second::new())).collect();
    let mut packets = 0u64;
    for (&(bin, dst, src), &n) in cells.iter().filter(|((bin, ..), _)| *bin <= last as u64) {
        packets += n as u64;
        // Spelled out independently of the logger's chunked sums.
        let cell = expected.get_mut(&(bin as u16)).unwrap().entry((dst % 16) as u8).or_insert(Bucket::default());
        cell.packets += n;
        cell.sources |= 1 << (src % 16);
    }
    assert_eq!(actual, expected, "every second's buckets, packets and source slots");
    let busiest = expected
        .iter()
        .flat_map(|(s, b)| b.iter().map(move |(k, v)| (v.packets, *s, *k, v.sources.count_ones())))
        .max()
        .unwrap_or_default();
    println!(
        "PASS: {} seconds, {} bucket-seconds, {packets} UDP packets, {} log bytes; busiest {} pkt in second {} bucket {} from {} slots; detect={}",
        expected.len(),
        expected.values().map(|s| s.len()).sum::<usize>(),
        log.len(),
        busiest.0,
        busiest.1,
        busiest.2,
        busiest.3,
        ddos_fanin::detect(&log)
    );
}
