//! Independent ledger of TCP data packets and bytes in from S3's host
//! ports, per source and 100 ms bin, rebuilt from full simulator events and
//! compared with every logged profile and its totals; every source whose
//! true bins pass the rule, and every source in its /24, must be logged
//! unless its table bucket overflowed.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use netflix_burst::anchor::{Totals, same_slash_24};
use netflix_burst::record::{PROFILE, RECORD_LEN, decode};
use netflix_burst::rule::{MIN_BURSTS, longest_chain, matches};
use netflix_burst::{BINS, TICK_NS, UNKNOWN, detect};
use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

const LOGGER: u32 = 3;
const HOST_PORTS: u16 = 100;
const DATA: u8 = 0;
const TCP: u8 = 6;
/// The table's shape (`program.rs`): sources share bucket `(ip + 1) % 64`, 5 at most.
const BUCKETS: u64 = 64;
const WAYS: usize = 5;

fn main() {
    let path = std::env::args().nth(1).expect("usage: audit <simlog>");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let frames = decode_all(&bytes).unwrap_or_else(|e| panic!("decode {path}: {e:?}"));
    // ScheduleTimer crosses the config pipe (64 B header + 8 B payload), so snapshots trail the tick by this.
    let delay = frames
        .iter()
        .find_map(|f| match &f.event {
            LogEvent::SwitchAdded { id: LOGGER, config, .. } => Some(
                config.config_pipe_latency_ns
                    + std::time::Duration::from_secs_f64(72.0 * 8.0 / config.config_pipe_bandwidth_bps as f64).as_nanos()
                        as u64,
            ),
            _ => None,
        })
        .expect("S3 config in trace");
    let mut ledger = BTreeMap::<u32, [u32; BINS]>::new();
    let mut ledger_totals = BTreeMap::<u32, Totals>::new();
    let mut log = Vec::new();
    for f in &frames {
        match &f.event {
            LogEvent::PacketIngress { switch: LOGGER, port, packet: p }
                if *port >= HOST_PORTS && p.kind == DATA && p.ip_proto == TCP =>
            {
                let bin = (f.at_ns.saturating_sub(delay) / TICK_NS) as usize;
                if bin < BINS {
                    ledger.entry(p.ip_src).or_insert([0; BINS])[bin] += 1;
                    let totals = ledger_totals.entry(p.ip_src).or_default();
                    totals.packets += 1;
                    totals.bytes += p.size_bytes;
                }
            }
            LogEvent::TeamLogWritten { switch: LOGGER, bytes } => {
                let window = 39_000_000_000 + delay..40_000_000_000;
                assert!(window.contains(&f.at_ns), "write at {} ns is outside {window:?}", f.at_ns);
                assert_eq!((f.at_ns - delay) % TICK_NS, 0, "write off a callback boundary");
                log.extend_from_slice(bytes);
            }
            LogEvent::TeamLogRefused { switch: LOGGER, .. } => panic!("the server refused a log write"),
            _ => {}
        }
    }
    assert_eq!(log.len() % RECORD_LEN, 0, "log is not whole records");
    let mut logged = BTreeSet::new();
    let mut compared = 0;
    for record in log.chunks_exact(RECORD_LEN) {
        let (kind, ip, totals, counts) = decode(record).expect("record decodes");
        assert_eq!(kind, PROFILE, "the switch logged the invalid marker");
        let true_totals = ledger_totals.get(&ip).copied().unwrap_or_default();
        assert_eq!(totals, true_totals, "{} totals", Ipv4Addr::from(ip));
        let truth = ledger.get(&ip).copied().unwrap_or([0; BINS]);
        for (bin, (&got, &want)) in counts.iter().zip(&truth).enumerate() {
            if got != UNKNOWN {
                assert_eq!(got, want, "{} bin {bin}", Ipv4Addr::from(ip));
                compared += 1;
            }
        }
        logged.insert(ip);
    }
    let per_bucket = ledger.keys().fold(BTreeMap::<u64, usize>::new(), |mut buckets, &ip| {
        *buckets.entry((ip as u64 + 1) % BUCKETS).or_default() += 1;
        buckets
    });
    let counted_alone = |ip: u32| per_bucket[&((ip as u64 + 1) % BUCKETS)] <= WAYS;
    let bursters: Vec<u32> =
        ledger.iter().filter(|&(&ip, counts)| matches(counts) && counted_alone(ip)).map(|(&ip, _)| ip).collect();
    let missed: Vec<Ipv4Addr> = ledger
        .keys()
        .copied()
        .filter(|&ip| counted_alone(ip) && bursters.iter().any(|&burster| same_slash_24(ip, burster)))
        .filter(|ip| !logged.contains(ip))
        .map(Ipv4Addr::from)
        .collect();
    assert!(missed.is_empty(), "bursters or their /24 neighbours that were not logged: {missed:?}");
    let total: u64 = ledger.values().flatten().map(|&n| n as u64).sum();
    let chains: Vec<String> =
        ledger.iter().map(|(&ip, counts)| format!("{}={}", Ipv4Addr::from(ip), longest_chain(counts))).collect();
    // Mean TCP data packet size per logged source, which the anchor reads (750 B needed).
    let means: Vec<String> = logged
        .iter()
        .map(|ip| {
            let totals = ledger_totals.get(ip).copied().unwrap_or_default();
            format!("{}={}x{}B", Ipv4Addr::from(*ip), totals.packets, totals.bytes.checked_div(totals.packets).unwrap_or(0))
        })
        .collect();
    println!(
        "PASS: {compared} logged bins and their totals match the ledger; {} of {} sources logged ({total} packets); \
         detect = {}; logged: {}; longest chains ({MIN_BURSTS} needed): {}",
        logged.len(),
        ledger.len(),
        detect(&log),
        means.join(" "),
        chains.join(" ")
    );
}
