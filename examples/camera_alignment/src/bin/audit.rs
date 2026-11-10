//! Raw packet audit independent of TinyVM counters and the classifier.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use std::collections::HashSet;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let frames = decode_all(&std::fs::read(&args[1]).unwrap()).unwrap();
    let c = camera_alignment::parse(&std::fs::read(&args[2]).unwrap()).unwrap();
    assert!(!c.sources.is_empty());
    let mut selected = HashSet::new();
    for f in &frames {
        match &f.event {
            LogEvent::TeamLogRefused { .. } => panic!("refused log write"),
            LogEvent::PacketEgress {
                switch: 6,
                port,
                packet_id,
                ..
            }
            | LogEvent::DroppedAtPort {
                switch: 6,
                port,
                packet_id,
            } if *port == c.port => {
                selected.insert(*packet_id);
            }
            _ => {}
        }
    }
    let mut checks = 0;
    let mut exact = 0;
    for s in &c.sources {
        let packets: Vec<_> = frames
            .iter()
            .filter_map(|f| match &f.event {
                LogEvent::PacketIngress {
                    switch: 6,
                    port,
                    packet,
                } if *port == s.host
                    && packet.ip_src == s.ip
                    && packet.kind == 0
                    && packet.size_bytes > 0
                    && selected.contains(&packet.id) =>
                {
                    Some((f.at_ns, packet.size_bytes))
                }
                _ => None,
            })
            .collect();
        assert!(!packets.is_empty());
        for i in 0..camera_alignment::BINS {
            if s.bytes[i] == camera_alignment::UNKNOWN {
                continue;
            }
            let a = c.times_us[i] as u64 * 1000;
            let b = c.times_us[i + 1] as u64 * 1000;
            // Counters run just after ingress; actual timer time is stored to 1 us.
            let lower: u64 = packets
                .iter()
                .filter(|(t, _)| *t >= a + 1000 && *t < b - 100_000)
                .map(|(_, n)| n)
                .sum();
            let upper: u64 = packets
                .iter()
                .filter(|(t, _)| *t >= a - 100_000 && *t < b + 1000)
                .map(|(_, n)| n)
                .sum();
            assert!(
                (lower..=upper).contains(&(s.bytes[i] as u64)),
                "host{} bin{} logged{} raw[{},{}]",
                s.host,
                i,
                s.bytes[i],
                lower,
                upper
            );
            exact += usize::from(lower == upper);
            checks += 1;
        }
    }
    println!(
        "PASS: {checks} source byte bins within raw ingress/event-order bounds (100 us); {exact} exact bins; no refused log writes."
    );
    for e in camera_alignment::analyze(&c) {
        println!("{e:?}");
    }
}
