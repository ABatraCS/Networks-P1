//! Independent packet-trace audit, never linked into either claim WASM.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use netflix_side::Row;
use std::collections::BTreeMap;
fn main() {
    let path = std::env::args().nth(1).expect("audit TRACE.simlog");
    let frames = decode_all(&std::fs::read(path).unwrap()).unwrap();
    let mut pending = BTreeMap::<u8, [u64; 6]>::new();
    let mut owner = BTreeMap::<u32, u8>::new();
    let mut dest = BTreeMap::<u8, u32>::new();
    let mut largest = BTreeMap::<u8, u64>::new();
    let mut records = 0;
    let mut packets = 0;
    let mut writes = 0;
    for f in frames {
        match f.event {
            LogEvent::PacketIngress {
                switch: 3,
                port,
                packet: p,
            } => {
                if p.kind == 0 && (100..132).contains(&port) {
                    let port = (port - 100) as u8;
                    owner.insert(p.ip_src, port);
                    if p.ip_proto == 6 {
                        let n = pending.entry(port).or_default();
                        packets += 1;
                        let max = largest.entry(port).or_default();
                        if p.size_bytes >= *max {
                            *max = p.size_bytes;
                            n[0] += 1;
                            n[5] += p.size_bytes;
                            dest.insert(port, p.ip_dst);
                        } else {
                            n[1] += 1;
                            n[4] += p.size_bytes;
                            if dest.get(&port) != Some(&p.ip_dst) {
                                n[3] += 1;
                            }
                        }
                    }
                } else if p.kind == 4 {
                    if let Some(&port) = owner.get(&p.ip_dst) {
                        pending.entry(port).or_default()[2] += 1;
                        packets += 1;
                    }
                }
            }
            LogEvent::TeamLogWritten { switch: 3, bytes } => {
                writes += 1;
                let rows = Row::decode(&bytes).expect("valid complete claim records");
                assert!(!rows.iter().any(|r| r.port == 255), "invalid capture");
                for r in rows {
                    if r.port < 32 {
                        let expected = pending.remove(&r.port).unwrap_or_default();
                        assert_eq!(
                            r.n.map(u64::from),
                            expected,
                            "trace vs counters: second {} port {} at {} ns",
                            r.sec,
                            r.port,
                            f.at_ns
                        );
                        records += 1;
                    }
                }
                assert!(
                    pending.values().all(|n| *n == [0; 6]),
                    "unlogged packet counts"
                );
            }
            LogEvent::TeamLogRefused { switch: 3, .. } => panic!("refused log write"),
            _ => {}
        }
    }
    assert_eq!(writes, 39, "full capture");
    println!(
        "PASS trace audit: {records} port-seconds match all six counters exactly; {writes} writes; {packets} matching trace packets observed (tail after final snapshot excluded from comparison)"
    );
}
