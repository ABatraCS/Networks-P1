//! Print an `our_logger` team log as tables.
//!
//! ```sh
//! cargo run --release --bin print -- run.team [--names customers.txt] [--detail]
//! ```
//!
//! `--names` takes any file whose lines hold an address range and a name:
//! the server's `customers.txt`, or on the practice network the customer
//! lines of `simlog_dump run.simlog`. Every range the log lists must be
//! named there; the tool says so loudly when one is not. `--detail` adds
//! every port's p1/p50/p99 and keepalive count for every window.

use our_logger::{CLASSES, CLASS_ACK, CLASS_NAMES, CLASS_NEW, Cell, PortLatency, Record, UNNUMBERED_BIT};
use std::collections::{BTreeMap, BTreeSet};

fn ip(a: u32) -> String {
    let b = a.to_be_bytes();
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

fn parse_cidr(s: &str) -> Option<(u32, u8)> {
    let (addr, len) = s.split_once('/')?;
    let o: Vec<u8> = addr.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    if o.len() != 4 {
        return None;
    }
    Some((u32::from_be_bytes([o[0], o[1], o[2], o[3]]), len.parse().ok()?))
}

/// range -> name, from every line that holds a range. The name is the rest
/// of the line after it ("is Spotify (app 100)" -> "Spotify"), or what
/// comes before it if nothing follows.
fn read_names(text: &str) -> BTreeMap<(u32, u8), String> {
    let mut names = BTreeMap::new();
    for line in text.lines() {
        let toks: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).collect();
        let Some(i) = toks.iter().position(|t| parse_cidr(t).is_some()) else { continue };
        let mut after: Vec<&str> = toks[i + 1..].to_vec();
        if after.first() == Some(&"is") {
            after.remove(0);
        }
        if let Some(j) = after.iter().position(|t| t.starts_with("(app")) {
            after.truncate(j);
        }
        let before: Vec<&str> =
            toks[..i].iter().copied().filter(|t| t.parse::<u64>().is_err() && !matches!(*t, "ns" | "customer")).collect();
        let name = if after.is_empty() { before.join(" ") } else { after.join(" ") };
        names.insert(parse_cidr(toks[i]).unwrap(), name);
    }
    names
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut log_path = None;
    let mut names_path = None;
    let mut detail = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--names" => names_path = it.next().cloned(),
            "--detail" => detail = true,
            _ => log_path = Some(a.clone()),
        }
    }
    let Some(log_path) = log_path else {
        eprintln!("usage: print <run.team> [--names customers.txt] [--detail]");
        std::process::exit(2);
    };
    let log = std::fs::read(&log_path).unwrap_or_else(|e| panic!("{log_path}: {e}"));
    let names = names_path.map(|p| read_names(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"))));
    let records = Record::decode(&log);
    let used: usize = records.iter().map(|r| r.encode().len()).sum();

    // ---- customers ----
    let customers: Vec<(u32, u8)> = records
        .iter()
        .find_map(|r| if let Record::Customers(c) = r { Some(c.clone()) } else { None })
        .unwrap_or_default();
    let label = |cust: u8| -> String {
        if cust == 0 {
            return "unknown".into();
        }
        match customers.get(cust as usize - 1) {
            Some(range) => names.as_ref().and_then(|n| n.get(range)).cloned().unwrap_or_else(|| format!("c{cust}")),
            None => format!("c{cust}?"),
        }
    };
    println!("== customers ({}) ==", customers.len());
    if customers.is_empty() {
        println!("!! the log has no CUSTOMERS record: traffic cannot be tied to ranges");
    } else if !matches!(records.first(), Some(Record::Customers(_))) {
        println!("!! CUSTOMERS is not the first record: something was written before it");
    }
    for (k, (addr, len)) in customers.iter().enumerate() {
        println!("  c{:<3} {:>18}  {}", k + 1, format!("{}/{}", ip(*addr), len), label(k as u8 + 1));
    }
    if let Some(n) = &names {
        let missing: Vec<_> = customers.iter().filter(|r| !n.contains_key(r)).collect();
        if missing.is_empty() {
            println!("  every logged range is named ({} names read)", n.len());
        } else {
            println!("!! {} logged range(s) have no name: {:?}", missing.len(), missing.iter().map(|(a, l)| format!("{}/{l}", ip(*a))).collect::<Vec<_>>());
        }
    }

    // ---- traffic ----
    // (sec, cust) -> data bytes, and (data pkts, ack pkts); cust -> class
    // -> (pkts, bytes); cust -> switches its data enters at, and its acks.
    let mut per_sec: BTreeMap<(u16, u8), u64> = BTreeMap::new();
    let mut pkts_sec: BTreeMap<(u16, u8), (u64, u64)> = BTreeMap::new();
    let mut per_class: BTreeMap<u8, [(u64, u64); CLASSES as usize]> = BTreeMap::new();
    let mut sends_at: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
    let mut acked_at: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
    // (sec, cust) -> (pkts, bytes) with no sequence number.
    let mut unnumbered: BTreeMap<(u16, u8), (u64, u64)> = BTreeMap::new();
    // (sec, cust) -> new connections.
    let mut new_conn: BTreeMap<(u16, u8), u64> = BTreeMap::new();
    for r in &records {
        if let Record::Traffic { switch, sec, cells } = r {
            for &Cell { cust, class, pkts, bytes } in cells {
                if class == CLASS_NEW {
                    *new_conn.entry((*sec, cust)).or_default() += pkts as u64;
                    continue;
                }
                if class & UNNUMBERED_BIT != 0 {
                    let u = unnumbered.entry((*sec, cust)).or_default();
                    u.0 += pkts as u64;
                    u.1 += bytes as u64;
                }
                let class = class & !UNNUMBERED_BIT;
                let p = pkts_sec.entry((*sec, cust)).or_default();
                if class == CLASS_ACK {
                    p.1 += pkts as u64;
                    acked_at.entry(cust).or_default().insert(*switch);
                } else {
                    p.0 += pkts as u64;
                    *per_sec.entry((*sec, cust)).or_default() += bytes as u64;
                    sends_at.entry(cust).or_default().insert(*switch);
                }
                let c = &mut per_class.entry(cust).or_default()[(class as usize).min(CLASSES as usize - 1)];
                c.0 += pkts as u64;
                c.1 += bytes as u64;
            }
        }
    }
    let custs: Vec<u8> = per_class.keys().copied().collect();
    let secs: BTreeSet<u16> = per_sec.keys().map(|(s, _)| *s).collect();
    println!("\n== data entering the network, kbit/s (acks left out) ==");
    print!("{:>5}", "sec");
    for c in &custs {
        print!(" {:>10.10}", label(*c));
    }
    println!();
    for s in &secs {
        print!("{s:>5}");
        for c in &custs {
            match per_sec.get(&(*s, *c)) {
                Some(b) => print!(" {:>10}", b * 8 / 1000),
                None => print!(" {:>10}", "."),
            }
        }
        println!();
    }
    println!("\n== packets per second: sent / acks back ==");
    print!("{:>5}", "sec");
    for c in &custs {
        print!(" {:>13.13}", label(*c));
    }
    println!();
    for s in &secs {
        print!("{s:>5}");
        for c in &custs {
            match pkts_sec.get(&(*s, *c)) {
                Some((d, 0)) => print!(" {:>13}", format!("{d} / -")),
                Some((d, a)) => print!(" {:>13}", format!("{d} / {a}")),
                None => print!(" {:>13}", "."),
            }
        }
        println!();
    }
    println!("\n== packets with no sequence number, per second: pkts (B/pkt) ==");
    println!("   customers number every packet from 0, so a flow's first packet shows here too");
    let useconds: BTreeSet<u16> = unnumbered.keys().map(|(s, _)| *s).collect();
    let ucusts: BTreeSet<u8> = unnumbered.keys().map(|(_, c)| *c).collect();
    print!("{:>5}", "sec");
    for c in &ucusts {
        print!(" {:>13.13}", label(*c));
    }
    println!();
    for s in &useconds {
        print!("{s:>5}");
        for c in &ucusts {
            match unnumbered.get(&(*s, *c)) {
                Some((p, b)) => print!(" {:>13}", format!("{p} ({})", b / p.max(&1))),
                None => print!(" {:>13}", "."),
            }
        }
        println!();
    }
    println!("\n== new connections (first packet of a source -> destination pair), per second ==");
    let nseconds: BTreeSet<u16> = new_conn.keys().map(|(s, _)| *s).collect();
    let ncusts: BTreeSet<u8> = new_conn.keys().map(|(_, c)| *c).collect();
    print!("{:>5}", "sec");
    for c in &ncusts {
        print!(" {:>10.10}", label(*c));
    }
    println!();
    for s in &nseconds {
        print!("{s:>5}");
        for c in &ncusts {
            match new_conn.get(&(*s, *c)) {
                Some(n) => print!(" {:>10}", n),
                None => print!(" {:>10}", "."),
            }
        }
        println!();
    }
    let at = |m: &BTreeMap<u8, BTreeSet<u8>>, c: &u8| -> String {
        m.get(c).map_or("-".into(), |s| s.iter().map(|s| format!("S{s}")).collect::<Vec<_>>().join(","))
    };
    println!("\n== per customer: where it sends from, where its acks come back, and by class ==");
    for c in &custs {
        print!("  {:<22} sends at {:<8} acked at {:<8}", label(*c), at(&sends_at, c), at(&acked_at, c));
        for (k, (p, b)) in per_class[c].iter().enumerate() {
            if *p > 0 {
                print!("  {}: {} pkts, {} KB, {} B/pkt", CLASS_NAMES[k], p, b / 1000, b / p);
            }
        }
        println!();
    }

    // ---- latency ----
    // (measuring switch, neighbour) -> every window's row, in time order.
    let mut lat: BTreeMap<(u8, u8), Vec<(u16, PortLatency)>> = BTreeMap::new();
    for r in &records {
        if let Record::Latency { switch, end_s, ports } = r {
            for p in ports {
                lat.entry((*switch, p.neighbour)).or_default().push((*end_s, *p));
            }
        }
    }
    let ms = |us: u32| format!("{:.2}", us as f64 / 1000.0);
    let switches: BTreeSet<u8> = lat.keys().flat_map(|(a, b)| [*a, *b]).collect();
    println!("\n== worst p99 keepalive delay over the run, ms ==");
    println!("   row: the switch that measured; column: the neighbour that sent. * = silent for a window or more");
    print!("{:>6}", "");
    for c in &switches {
        print!(" {:>8}", format!("from S{c}"));
    }
    println!();
    for r in &switches {
        print!("{:>6}", format!("S{r}"));
        for c in &switches {
            match lat.get(&(*r, *c)) {
                Some(rows) => {
                    let worst = rows.iter().filter(|(_, p)| p.count > 0).map(|(_, p)| p.p99).max();
                    let silent = if rows.iter().any(|(_, p)| p.count == 0) { "*" } else { "" };
                    print!(" {:>8}", format!("{}{silent}", worst.map_or("-".into(), ms)));
                }
                None => print!(" {:>8}", "."),
            }
        }
        println!();
    }
    println!("\n== p99 keepalive delay per window, ms (S3>S4: sent by S3, measured at S4; -- = none heard) ==");
    print!("{:>5}", "end_s");
    for (r, c) in lat.keys() {
        print!(" {:>7}", format!("S{c}>S{r}"));
    }
    println!();
    let ends: BTreeSet<u16> = lat.values().flatten().map(|(e, _)| *e).collect();
    for e in &ends {
        print!("{e:>5}");
        for rows in lat.values() {
            match rows.iter().find(|(end, _)| end == e) {
                Some((_, p)) if p.count > 0 => print!(" {:>7}", ms(p.p99)),
                Some(_) => print!(" {:>7}", "--"),
                None => print!(" {:>7}", "."),
            }
        }
        println!();
    }
    if detail {
        println!("\n== keepalive one-way delay, every port and window, us ==");
        println!("  {:<12} {:>5} {:>5} {:>7} {:>7} {:>7}", "link", "end_s", "n", "p1", "p50", "p99");
        for ((s, _), rows) in &lat {
            for (end, p) in rows {
                println!("  S{:<2} p{:<2} <-S{:<2} {:>5} {:>5} {:>7} {:>7} {:>7}", s, p.port, p.neighbour, end, p.count, p.p1, p.p50, p.p99);
            }
        }
    }

    // ---- new pairs, by source host ----
    // Whose range an address is in: a named range (receivers too), else a
    // logged customer range, else its /24.
    let owner = |a: u32| -> String {
        let inside = |(p, l): &(u32, u8)| *l == 0 || (a ^ p) >> (32 - (*l as u32).min(32)) == 0;
        if let Some((_, n)) = names.as_ref().and_then(|n| n.iter().find(|(r, _)| inside(r))) {
            return n.clone();
        }
        if let Some(k) = customers.iter().position(inside) {
            return label(k as u8 + 1);
        }
        format!("{}/24", ip(a & 0xFFFF_FF00))
    };
    let mut by_src: BTreeMap<u32, Vec<(u16, u32, u8)>> = BTreeMap::new();
    for r in &records {
        if let Record::Pairs { switch, sec, pairs } = r {
            for (src, dst) in pairs {
                by_src.entry(*src).or_default().push((*sec, *dst, *switch));
            }
        }
    }
    println!("\n== new connections by source host (from punts; the counts above are exact, these can miss some) ==");
    println!("  {:<16} {:<20} {:>4} {:>6} {:>9} {:>5}  {}", "source", "owner", "at", "dests", "max in 5s", "secs", "destinations");
    let mut srcs: Vec<_> = by_src.into_iter().collect();
    srcs.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for (src, v) in srcs {
        let dests: BTreeSet<u32> = v.iter().map(|(_, d, _)| *d).collect();
        let mut to: BTreeMap<String, usize> = BTreeMap::new();
        for d in &dests {
            *to.entry(owner(*d)).or_default() += 1;
        }
        let max5 = v.iter().map(|(s, _, _)| v.iter().filter(|(t, _, _)| *t >= *s && *t < *s + 5).count()).max().unwrap_or(0);
        let (first, last) = (v.iter().map(|x| x.0).min().unwrap(), v.iter().map(|x| x.0).max().unwrap());
        let switches: BTreeSet<u8> = v.iter().map(|x| x.2).collect();
        let to: Vec<String> = to.into_iter().map(|(o, n)| format!("{n} in {o}")).collect();
        println!(
            "  {:<16} {:<20.20} {:>4} {:>6} {:>9} {:>5}  {}",
            ip(src),
            owner(src),
            switches.iter().map(|s| format!("S{s}")).collect::<Vec<_>>().join(","),
            dests.len(),
            max5,
            format!("{first}-{last}"),
            to.join(", ")
        );
    }

    // ---- capacity ----
    // (switch, port) -> the neighbour LATENCY saw on it.
    let mut faces: BTreeMap<(u8, u16), u8> = BTreeMap::new();
    for r in &records {
        if let Record::Latency { switch, ports, .. } = r {
            for p in ports {
                faces.insert((*switch, p.port), p.neighbour);
            }
        }
    }
    let toward = |switch: u8, port: u16| -> String {
        match faces.get(&(switch, port)) {
            Some(n) => format!("S{n}"),
            None if port >= 100 => "host".into(),
            None => "?".into(),
        }
    };
    println!("\n== link capacity, Mbit/s (as the host told each switch at start) ==");
    let mut any_capacity = false;
    for r in &records {
        if let Record::Capacity { switch, ports } = r {
            any_capacity = true;
            let row: Vec<String> = ports.iter().map(|(port, kbps)| format!("p{port}->{} {}", toward(*switch, *port), *kbps as f64 / 1_000.0)).collect();
            println!("  S{:<2} {}", switch, row.join(", "));
        }
    }
    if !any_capacity {
        println!("!! the log has no CAPACITY record: the host gave no capacities, or the reports were lost");
    }

    // ---- link load ----
    let mut load: BTreeMap<(u8, u16), Vec<u32>> = BTreeMap::new();
    let mut capacity: BTreeMap<(u8, u16), u32> = BTreeMap::new();
    for r in &records {
        match r {
            Record::Links { switch, ports, .. } => ports.iter().for_each(|(port, bytes)| load.entry((*switch, *port)).or_default().push(*bytes)),
            Record::Capacity { switch, ports } => capacity.extend(ports.iter().map(|(port, kbps)| ((*switch, *port), *kbps))),
            _ => {}
        }
    }
    let mbps = |bytes: f64| bytes * 8.0 / 1e6;
    println!("\n== bytes in per switch port, Mbit/s over the seconds logged (reports left out) ==");
    if load.is_empty() {
        println!("!! the log has no LINKS record");
    }
    for ((switch, port), secs) in &load {
        let peak = *secs.iter().max().unwrap_or(&0);
        let mean = secs.iter().map(|&b| b as f64).sum::<f64>() / secs.len() as f64;
        let share = match capacity.get(&(*switch, *port)) {
            Some(&kbps) if kbps > 0 => format!("  peak {:.0}% of {} Mbit/s", mbps(peak as f64) * 1e5 / kbps as f64, kbps as f64 / 1_000.0),
            _ => String::new(),
        };
        let low = mbps(*secs.iter().min().unwrap_or(&0) as f64);
        println!(
            "  S{switch:<2} p{port}<-{:<4} {:>2} s  mean {:>6.2}  min {low:>6.2}  peak {:>6.2}{share}",
            toward(*switch, *port),
            secs.len(),
            mbps(mean),
            mbps(peak as f64)
        );
    }

    // ---- drops ----
    // (switch, port) -> (customer, report, seconds with drops, worst (customer, sec)).
    let mut refused: BTreeMap<(u8, u16), (u64, u64, usize, (u32, u16))> = BTreeMap::new();
    for r in &records {
        if let Record::Drops { switch, sec, ports } = r {
            for d in ports {
                let e = refused.entry((*switch, d.port)).or_default();
                e.0 += d.customer as u64;
                e.1 += d.report as u64;
                e.2 += 1;
                e.3 = e.3.max((d.customer, *sec));
            }
        }
    }
    println!("\n== packets refused at egress, summed over the run ==");
    if refused.is_empty() {
        println!("  none logged");
    }
    for ((switch, port), (customer, report, secs, (worst, at))) in &refused {
        let worst = if *worst > 0 { format!(" (worst {worst} at {at} s)") } else { String::new() };
        println!("  S{switch:<2} p{port}->{:<4} {secs:>2} s  customer {customer:>7}{worst}  report {report}", toward(*switch, *port));
    }

    // ---- lost reports ----
    let mut reported: BTreeMap<u8, BTreeSet<u16>> = BTreeMap::new();
    for r in &records {
        if let Record::Traffic { switch, sec, .. } = r {
            reported.entry(*switch).or_default().insert(*sec);
        }
    }
    let every: BTreeSet<u16> = reported.values().flatten().copied().collect();
    println!("\n== seconds whose TRAFFIC never reached the log: a lost report, not a quiet second ==");
    if let (Some(&first), Some(&last)) = (every.first(), every.last()) {
        let gaps: Vec<(u8, Vec<u16>)> = reported
            .iter()
            .map(|(switch, got)| (*switch, (first..=last).filter(|s| !got.contains(s)).collect::<Vec<u16>>()))
            .filter(|(_, missing)| !missing.is_empty())
            .collect();
        if gaps.is_empty() {
            println!("  none: every switch's every second from {first} to {last} arrived");
        }
        for (switch, missing) in gaps {
            let list: Vec<String> = missing.iter().map(u16::to_string).collect();
            println!("  S{switch:<2} {:>2} of {}: {}", missing.len(), last - first + 1, list.join(" "));
        }
    }

    // ---- links ----
    println!("\n== link silence ==");
    for r in &records {
        if let Record::Link { silent, switch, neighbour, port, at_ms } = r {
            println!("  {:>8} ms  S{switch} port {port} (toward S{neighbour})  {}", at_ms, if *silent { "SILENT" } else { "heard again" });
        }
    }

    // ---- footer ----
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for r in &records {
        *kinds.entry(match r {
            Record::Link { .. } => "link",
            Record::Customers(_) => "customers",
            Record::Traffic { .. } => "traffic",
            Record::Latency { .. } => "latency",
            Record::Pairs { .. } => "pairs",
            Record::Capacity { .. } => "capacity",
            Record::Drops { .. } => "drops",
            Record::Links { .. } => "links",
        })
        .or_default() += 1;
    }
    println!("\n== log: {} bytes, {} decoded, {} records {:?} ==", log.len(), used, records.len(), kinds);
    if used != log.len() {
        println!("!! {} trailing bytes did not decode", log.len() - used);
    }
}
