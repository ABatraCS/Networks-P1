//! Independent ingress ledger for absolute timers in controls with fixed controller delay.
use competitive_net_sim::sim_log::{LogEvent, writer::decode_all};
use std::collections::BTreeMap;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let frames = decode_all(&std::fs::read(&args[1]).unwrap()).unwrap();
    let target = args
        .get(2)
        .map(|ip| ip.parse::<std::net::Ipv4Addr>().unwrap())
        .map(u32::from);
    // ScheduleTimer travels through the config pipe: default 64-byte header + 8-byte payload.
    // The logger emits no other config actions, so no competing config messages delay timers.
    let delay = frames
        .iter()
        .find_map(|f| match &f.event {
            LogEvent::SwitchAdded { id: 1, config, .. } => Some(
                config.config_pipe_latency_ns
                    + std::time::Duration::from_secs_f64(
                        72.0 * 8.0 / config.config_pipe_bandwidth_bps as f64,
                    )
                    .as_nanos() as u64,
            ),
            _ => None,
        })
        .expect("S1 config in trace");
    let mut history = BTreeMap::<u32, [u32; 390]>::new();
    let mut profiles = Vec::new();
    let mut seen = 0;
    let mut packet_sources = BTreeMap::new();
    let mut drops = BTreeMap::<(u32, String), u64>::new();
    for f in frames {
        match f.event {
            LogEvent::PacketIngress {
                switch: 1,
                port,
                packet: p,
            } if port >= 100 && p.kind == 0 && p.ip_proto == 6 && p.size_bytes > 0 => {
                packet_sources.insert(p.id, p.ip_src);
                let bin = f.at_ns.saturating_sub(delay) / 100_000_000;
                if bin < 390 {
                    *history
                        .entry(p.ip_src)
                        .or_insert([0; 390])
                        .get_mut(bin as usize)
                        .unwrap() += 1;
                    seen += 1;
                }
            }
            LogEvent::TeamLogWritten { switch: 1, bytes } => {
                assert!(
                    (39_000_000_000 + delay..40_000_000_000).contains(&f.at_ns),
                    "late/early profile write"
                );
                assert_eq!(
                    (f.at_ns - delay) % 100_000_000,
                    0,
                    "unexpected callback boundary"
                );
                assert_eq!(bytes.len() % 789, 0);
                for b in bytes.chunks_exact(789) {
                    assert_eq!(&b[..3], &[0x53, 4, 1]);
                    assert_eq!(u16::from_le_bytes([b[3], b[4]]), 390);
                    let ip = u32::from_le_bytes(b[5..9].try_into().unwrap());
                    let n: Vec<_> = b[9..]
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes(c.try_into().unwrap()) as u32)
                        .collect();
                    profiles.push((ip, n));
                }
            }
            LogEvent::TeamLogRefused { switch: 1, .. } => panic!("refused write"),
            LogEvent::PacketDropped {
                packet_id, reason, ..
            } => {
                if let Some(&ip) = packet_sources.get(&packet_id) {
                    *drops.entry((ip, format!("{reason:?}"))).or_default() += 1;
                }
            }
            _ => {}
        }
    }
    let mut compared = 0;
    let profile_ips: std::collections::BTreeSet<_> = profiles.iter().map(|p| p.0).collect();
    for (ip, n) in profiles {
        let actual = history.get(&ip).copied().unwrap_or([0; 390]);
        for (s, v) in n.into_iter().enumerate() {
            if v != u16::MAX as u32 {
                assert_eq!(
                    v,
                    actual[s],
                    "IP {} 100ms bin {s}",
                    std::net::Ipv4Addr::from(ip)
                );
                compared += 1;
            }
        }
    }
    if let Some(ip) = target {
        println!(
            "Target {}: {:?}",
            std::net::Ipv4Addr::from(ip),
            history.get(&ip)
        );
    }
    assert!(compared > 0, "audit requires emitted positive profiles");
    for ((ip, reason), count) in drops {
        if profile_ips.contains(&ip) {
            println!(
                "drop source={} reason={reason} count={count}",
                std::net::Ipv4Addr::from(ip)
            );
        }
    }
    println!(
        "PASS: {compared} emitted source 100ms bins match raw ingress; {seen} packets across {} TCP sources. Empty negative logs have no profile equality check.",
        history.len()
    );
}
