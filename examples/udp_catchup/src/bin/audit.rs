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
            LogEvent::SwitchAdded { id: 2, config, .. } => Some(
                config.config_pipe_latency_ns
                    + std::time::Duration::from_secs_f64(
                        72.0 * 8.0 / config.config_pipe_bandwidth_bps as f64,
                    )
                    .as_nanos() as u64,
            ),
            _ => None,
        })
        .expect("S2 config in trace");
    let mut history = BTreeMap::<u32, [u32; 39]>::new();
    let mut profiles = Vec::new();
    let mut seen = 0;
    for f in frames {
        match f.event {
            LogEvent::PacketIngress {
                switch: 2,
                port,
                packet: p,
            } if port >= 100 && p.kind == 0 && p.ip_proto == 17 => {
                let bin = f.at_ns.saturating_sub(delay) / 1_000_000_000;
                if bin < 39 {
                    *history
                        .entry(p.ip_src)
                        .or_insert([0; 39])
                        .get_mut(bin as usize)
                        .unwrap() += 1;
                    seen += 1;
                }
            }
            LogEvent::TeamLogWritten { switch: 2, bytes } => {
                assert_eq!(
                    f.at_ns,
                    39_000_000_000 + delay,
                    "unexpected callback boundary"
                );
                assert_eq!(bytes.len() % 164, 0);
                for b in bytes.chunks_exact(164) {
                    assert_eq!(&b[..4], &[0xc5, 2, 1, 39]);
                    let ip = u32::from_le_bytes(b[4..8].try_into().unwrap());
                    let n: Vec<_> = b[8..]
                        .chunks_exact(4)
                        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                        .collect();
                    profiles.push((ip, n));
                }
            }
            LogEvent::TeamLogRefused { switch: 2, .. } => panic!("refused write"),
            _ => {}
        }
    }
    let mut compared = 0;
    for (ip, n) in profiles {
        let actual = history.get(&ip).copied().unwrap_or([0; 39]);
        for (s, v) in n.into_iter().enumerate() {
            if v != u32::MAX {
                assert_eq!(
                    v,
                    actual[s],
                    "IP {} second {s}",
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
    println!(
        "PASS: {compared} emitted source-seconds match raw ingress; {seen} packets across {} UDP sources. Empty negative logs have no profile equality check.",
        history.len()
    );
}
