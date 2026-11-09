//! Independent raw-ingress bounds audit. Millisecond timestamps introduce <=1ms uncertainty.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use steam_headroom::{analyze, profiles};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let frames = decode_all(&std::fs::read(&args[1]).unwrap()).unwrap();
    let log = std::fs::read(&args[2]).unwrap();
    let ps = profiles(&log).expect("valid profiles");
    assert!(!ps.is_empty(), "audit needs emitted profiles");
    assert!(
        !frames
            .iter()
            .any(|f| matches!(f.event, LogEvent::TeamLogRefused { .. })),
        "refused writes"
    );
    let mut checks = 0;
    for p in ps {
        for r in p.rows {
            let lo = r[0] as u64 * 1_000_000;
            let hi = lo + 1_000_000;
            let mut lower = [0u64; 3];
            let mut upper = [0u64; 3];
            for f in &frames {
                if f.at_ns >= hi {
                    break;
                }
                if let LogEvent::PacketIngress {
                    switch,
                    port,
                    packet: q,
                } = &f.event
                {
                    if *switch != p.side as u32 || q.ip_proto == 94 || q.kind == 5 {
                        continue;
                    }
                    let selected = q.kind == 0
                        && q.ip_proto == 6
                        && q.ip_src == p.src
                        && q.ip_dst == p.dst
                        && *port == if p.side == 7 { p.host } else { p.link };
                    for (j, yes) in [selected, *port == p.host, *port == p.link]
                        .into_iter()
                        .enumerate()
                    {
                        if yes {
                            upper[j] += q.size_bytes;
                            if f.at_ns < lo {
                                lower[j] += q.size_bytes;
                            }
                        }
                    }
                }
            }
            for (j, column) in [1, 2, 4].into_iter().enumerate() {
                assert!(
                    (lower[j]..=upper[j]).contains(&(r[column] as u64)),
                    "S{} port{} time{} column{} logged{} raw[{},{}]",
                    p.side,
                    p.host,
                    r[0],
                    column,
                    r[column],
                    lower[j],
                    upper[j]
                );
                checks += 1;
            }
        }
    }
    println!(
        "PASS: {checks} cumulative source/host/link ingress counters within raw trace timestamp bounds."
    );
    for e in analyze(&log).unwrap() {
        println!("{e:?}");
    }
}
