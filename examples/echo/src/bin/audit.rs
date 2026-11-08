//! Independent ledger of runs of repeated (seq, size) data packets in from
//! every host port, split by any ack heading out that port, rebuilt from
//! full simulator events and compared with every row of the decoded team
//! log.
use competitive_net_sim::sim_log::{LogEvent, NodeRefW, writer::decode_all};
use echo::{decode, detect, encode, record::PORTS};
use std::collections::BTreeMap;

const LOGGER: u32 = 3;
const HOST_PORTS: u16 = 100;
const DECISECOND_NS: u64 = 100_000_000;
/// A planted packet's id carries this bit; the harness hands the program
/// `seq = id & (2^40 - 1)` for it (`src/sim.rs`, `harness_ingress`).
const PLANT_BIT: u64 = 1 << 61;
const PLANT_SEQ_MASK: u64 = (1 << 40) - 1;
const ACK: u8 = 4;

/// One port's open run `(seq, size, length)`, whether an ack went out the
/// port since its last data packet, and every closed run so far as
/// `(close time, cumulative odd)`.
#[derive(Default)]
struct Port {
    open: Option<(u64, u64, u64)>,
    acked: bool,
    closes: Vec<(u64, u32)>,
}

impl Port {
    fn data(&mut self, at_ns: u64, seq: u64, size: u64) {
        let acked = std::mem::take(&mut self.acked);
        match self.open {
            Some((s, z, n)) if s == seq && z == size && !acked => self.open = Some((s, z, n + 1)),
            previous => {
                if let Some((.., n)) = previous {
                    let odd = self.closes.last().map_or(0, |c| c.1) + (n % 2) as u32;
                    self.closes.push((at_ns, odd));
                }
                self.open = Some((seq, size, 1));
            }
        }
    }

    /// Whether the totals were (`runs`, `odd`) at some instant in
    /// [`from`, `to`]; inclusive, as an ingress and the snapshot may share a
    /// nanosecond in either order.
    fn reads(&self, from: u64, to: u64, runs: u32, odd: u32) -> bool {
        let k = runs as usize;
        let reached = k == 0 || self.closes.get(k - 1).is_some_and(|c| c.0 <= to && c.1 == odd);
        let not_passed = self.closes.get(k).is_none_or(|c| c.0 >= from);
        reached && not_passed && (k > 0 || odd == 0)
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("audit TRACE.simlog");
    let frames = decode_all(&std::fs::read(&path).expect("read trace")).expect("decode trace");
    let mut ports = BTreeMap::<(u32, u16), Port>::new();
    // An ack the harness routes to a local app leaves by that app's host port.
    let mut app_ip = BTreeMap::<u32, u32>::new();
    let mut host_port = BTreeMap::<u32, (u32, u16)>::new();
    let mut log = Vec::new();
    // S3's own reports: at_ds -> the write's instant, which is the snapshot's.
    let mut own = BTreeMap::<u16, u64>::new();
    for f in &frames {
        match &f.event {
            LogEvent::AppAdded { id, ip, .. } => {
                app_ip.insert(*id, *ip);
            }
            LogEvent::LinkAdded { a, a_port, b, b_port, .. } => match (a, b) {
                (NodeRefW::App(app), NodeRefW::Switch(s)) | (NodeRefW::Switch(s), NodeRefW::App(app)) => {
                    let port = if matches!(a, NodeRefW::Switch(_)) { *a_port } else { *b_port };
                    let ip = *app_ip.get(app).unwrap_or_else(|| panic!("link to app {app} before it was added"));
                    host_port.insert(ip, (*s, port));
                }
                _ => {}
            },
            LogEvent::PacketIngress { switch, packet: p, .. } if p.kind == ACK && p.ip_ttl > 0 => {
                if let Some(&(s, port)) = host_port.get(&p.ip_dst)
                    && s == *switch
                    && (HOST_PORTS..HOST_PORTS + PORTS as u16).contains(&port)
                {
                    ports.entry((s, port)).or_default().acked = true;
                }
            }
            LogEvent::PacketIngress { switch, port, packet: p }
                if (HOST_PORTS..HOST_PORTS + PORTS as u16).contains(port) && p.kind == 0 && p.ip_ttl > 0 =>
            {
                let seq = if p.id & PLANT_BIT != 0 { p.id & PLANT_SEQ_MASK } else { p.seq.unwrap_or(0) };
                if seq != 0 {
                    ports.entry((*switch, *port)).or_default().data(f.at_ns, seq, p.size_bytes);
                }
            }
            LogEvent::TeamLogWritten { switch: LOGGER, bytes } => {
                if bytes.get(1) == Some(&(LOGGER as u8)) {
                    let at_ds = u16::from_le_bytes([bytes[2], bytes[3]]);
                    assert_eq!(at_ds as u64, f.at_ns / DECISECOND_NS, "own report time at {}", f.at_ns);
                    own.insert(at_ds, f.at_ns);
                }
                log.extend(bytes);
            }
            LogEvent::TeamLogWritten { switch, .. } => panic!("log write from S{switch}"),
            LogEvent::TeamLogRefused { switch, len, why } => panic!("S{switch} refused {len} B log write ({why})"),
            _ => {}
        }
    }
    let reports = decode(&log);
    assert_eq!(reports.iter().map(|r| encode(r).len()).sum::<usize>(), log.len(), "log has bytes past its last record");
    let mut per_switch = BTreeMap::<u8, usize>::new();
    for r in &reports {
        let switch = r.switch as u32;
        let (from, to) = match (switch, own.get(&r.at_ds)) {
            (LOGGER, Some(&t)) => (t, t),
            _ => (r.at_ds as u64 * DECISECOND_NS, (r.at_ds as u64 + 1) * DECISECOND_NS),
        };
        for row in &r.ports {
            let ledger = ports.get(&(switch, HOST_PORTS + row.port as u16));
            assert!(
                ledger.is_some_and(|p| p.reads(from, to, row.runs, row.odd)),
                "S{switch} port {} at {} ds logged ({}, {}); ledger closes {:?}",
                HOST_PORTS + row.port as u16,
                r.at_ds,
                row.runs,
                row.odd,
                ledger.map(|p| p.closes.iter().filter(|c| c.0 + 10 * DECISECOND_NS >= from).take(5).collect::<Vec<_>>())
            );
        }
        // Every port that had closed a run before the snapshot is in the report.
        for (&(_, port), p) in ports.range((switch, 0)..=(switch, u16::MAX)) {
            if p.closes.first().is_some_and(|c| c.0 < from) {
                assert!(
                    r.ports.iter().any(|row| HOST_PORTS + row.port as u16 == port),
                    "S{switch} report at {} ds is missing port {port}",
                    r.at_ds
                );
            }
        }
        *per_switch.entry(r.switch).or_default() += 1;
    }
    let (busiest, most) = ports.iter().max_by_key(|(_, p)| p.closes.len()).map(|(k, p)| (*k, p.closes.len())).unwrap_or_default();
    println!(
        "PASS: {} reports ({} from S{LOGGER} itself), {} rows, {} log bytes; reports per switch {per_switch:?}; \
         busiest S{} port {} with {most} closed runs; detect={}",
        reports.len(),
        own.len(),
        reports.iter().map(|r| r.ports.len()).sum::<usize>(),
        log.len(),
        busiest.0,
        busiest.1,
        detect(&log)
    );
}
