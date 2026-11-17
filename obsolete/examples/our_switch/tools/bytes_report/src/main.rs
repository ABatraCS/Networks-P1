//! Reads our switch's per-customer byte reports out of a simulator event log.
//!
//! Every 300 ms each switch floods one header-only packet per customer under
//! protocol 91: `ip_src` is the customer's /24 prefix with the origin
//! switch id in the low byte, `ip_dst` is the running byte total. The log
//! omits payloads but keeps headers, so the totals can be read back from the
//! `PacketIngress` frames.
//!
//! ```text
//! bytes_report <log.simlog> [--series | --drops]
//! ```
//!
//! With `--drops`, prints every packet a switch dropped instead: time, the
//! switch, the /24 of the packet's source, and the reason. These come from
//! the log's own `PacketDropped` frames, not from our reports, so they are
//! exact and per switch. The source is looked up from the packet's ingress
//! frame at that switch.
//!
//! By default, prints one row per (origin switch, prefix): the final total and
//! when that total was first seen (`since_ms`; an unchanged total is never
//! re-flooded, so a customer that stops sending keeps its old time). With
//! `--series`, prints every distinct total with
//! the time it was first seen, in time order, for plotting.
//!
//! Caveats:
//! - A report is logged only when it enters a *neighbour's* ingress port. A
//!   switch with no live neighbours sends nothing anyone logs, so it never
//!   appears.
//! - Totals are per switch. A customer whose bytes cross two switches is
//!   counted by each, and appears under each origin.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use competitive_net_sim::sim_log::writer::for_each_frame;
use competitive_net_sim::sim_log::{LogEvent, LogFrame, NodeRefW};

/// The protocol number our switch sends byte reports under.
const PROTO_BYTES: u8 = 91;

/// One report: origin switch, customer prefix, total bytes.
type Key = (u32, u32);

fn dotted(addr: u32) -> String {
    let [a, b, c, d] = addr.to_be_bytes();
    format!("{a}.{b}.{c}.{d}")
}

fn ms(ns: u64) -> f64 {
    ns as f64 / 1e6
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let series = args.iter().any(|a| a == "--series");
    let drops = args.iter().any(|a| a == "--drops");
    let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let flags = series as usize + drops as usize;
    let ([path], true) = (paths.as_slice(), args.len() == paths.len() + flags && flags <= 1) else {
        eprintln!("usage: bytes_report <log.simlog> [--series | --drops]");
        return ExitCode::from(2);
    };
    if drops {
        return print_drops(Path::new(path));
    }

    // Per (origin, prefix): the largest total, and when it was first seen.
    let mut latest: BTreeMap<Key, (u32, u64)> = BTreeMap::new();
    // Every distinct (origin, prefix, total), with when it was first seen.
    let mut seen: BTreeMap<(u32, u32, u32), u64> = BTreeMap::new();

    let read = for_each_frame(Path::new(path), |frame: LogFrame| {
        let LogEvent::PacketIngress { packet, .. } = frame.event else { return };
        if packet.ip_proto != PROTO_BYTES {
            return;
        }
        let (origin, prefix, total) = (packet.ip_src & 0xff, packet.ip_src & !0xff, packet.ip_dst);
        let at = frame.at_ns;
        let first = seen.entry((origin, prefix, total)).or_insert(at);
        *first = (*first).min(at);
        let first = *first;
        let e = latest.entry((origin, prefix)).or_insert((total, first));
        if total > e.0 || (total == e.0 && first < e.1) {
            *e = (total, first);
        }
    });
    if let Err(e) = read {
        eprintln!("bytes_report: reading {path}: {e:?}");
        return ExitCode::FAILURE;
    }

    if latest.is_empty() {
        eprintln!("bytes_report: no byte reports (protocol {PROTO_BYTES}) in {path}");
        return ExitCode::FAILURE;
    }

    // Written through one buffered handle so a closed pipe (`| head`) ends
    // the program quietly instead of panicking in `println!`.
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let written = if series {
        let mut rows: Vec<_> = seen.into_iter().collect();
        rows.sort_by_key(|&((origin, prefix, total), at)| (at, origin, prefix, total));
        writeln!(out, "{:>10}  {:>6}  {:<18}  {:>14}", "time_ms", "origin", "prefix", "total_bytes").and_then(|()| {
            rows.into_iter().try_for_each(|((origin, prefix, total), at)| {
                writeln!(out, "{:>10.1}  {origin:>6}  {:<18}  {total:>14}", ms(at), format!("{}/24", dotted(prefix)))
            })
        })
    } else {
        writeln!(out, "{:>6}  {:<18}  {:>14}  {:>10}", "origin", "prefix", "total_bytes", "since_ms").and_then(|()| {
            latest.into_iter().try_for_each(|((origin, prefix), (total, at))| {
                writeln!(out, "{origin:>6}  {:<18}  {total:>14}  {:>10.1}", format!("{}/24", dotted(prefix)), ms(at))
            })
        })
    };
    match written.and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bytes_report: writing output: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Every drop at a switch: `time_ms switch prefix reason`, in time order.
fn print_drops(path: &Path) -> ExitCode {
    // packet id -> source address, from the packet's latest ingress frame.
    // Ids are unique per packet, so one map serves every switch.
    let mut src_of: BTreeMap<u64, u32> = BTreeMap::new();
    let mut rows: Vec<(u64, u32, u32, String)> = Vec::new();
    let read = for_each_frame(path, |frame: LogFrame| match frame.event {
        LogEvent::PacketIngress { packet, .. } => {
            src_of.insert(packet.id, packet.ip_src);
        }
        LogEvent::PacketDropped { at: NodeRefW::Switch(switch), reason, packet_id } => {
            let prefix = src_of.get(&packet_id).copied().unwrap_or(0) & !0xff;
            rows.push((frame.at_ns, switch, prefix, format!("{reason:?}")));
        }
        _ => {}
    });
    if let Err(e) = read {
        eprintln!("bytes_report: reading {}: {e:?}", path.display());
        return ExitCode::FAILURE;
    }
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let written = writeln!(out, "{:>10}  {:>6}  {:<18}  {}", "time_ms", "switch", "prefix", "reason").and_then(|()| {
        rows.iter().try_for_each(|(at, switch, prefix, reason)| {
            writeln!(out, "{:>10.1}  {switch:>6}  {:<18}  {reason}", ms(*at), format!("{}/24", dotted(*prefix)))
        })
    });
    match written.and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bytes_report: writing output: {e}");
            ExitCode::FAILURE
        }
    }
}
