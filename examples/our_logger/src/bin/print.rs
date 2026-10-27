//! Print an `our_logger` team log as tables.
//!
//! ```sh
//! cargo run --release --bin print -- run.team [--names customers.txt]
//! ```
//!
//! `--names` takes any file whose lines hold an address range and a name:
//! the server's `customers.txt`, or on the practice network the customer
//! lines of `simlog_dump run.simlog`. Every range the log lists must be
//! named there; the tool says so loudly when one is not.

use our_logger::{CLASSES, CLASS_NAMES, Cell, PortLatency, Record};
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
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--names" => names_path = it.next().cloned(),
            _ => log_path = Some(a.clone()),
        }
    }
    let Some(log_path) = log_path else {
        eprintln!("usage: print <run.team> [--names customers.txt]");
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
    // (sec, cust) -> bytes; cust -> class -> (pkts, bytes); cust -> switches.
    let mut per_sec: BTreeMap<(u16, u8), u64> = BTreeMap::new();
    let mut per_class: BTreeMap<u8, [(u64, u64); CLASSES as usize]> = BTreeMap::new();
    let mut seen_at: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
    for r in &records {
        if let Record::Traffic { switch, sec, cells } = r {
            for &Cell { cust, class, pkts, bytes } in cells {
                *per_sec.entry((*sec, cust)).or_default() += bytes as u64;
                let c = &mut per_class.entry(cust).or_default()[(class as usize).min(CLASSES as usize - 1)];
                c.0 += pkts as u64;
                c.1 += bytes as u64;
                seen_at.entry(cust).or_default().insert(*switch);
            }
        }
    }
    let custs: Vec<u8> = per_class.keys().copied().collect();
    let secs: BTreeSet<u16> = per_sec.keys().map(|(s, _)| *s).collect();
    println!("\n== traffic entering the network, kbit/s ==");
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
    println!("\n== per customer: where it enters, and by class ==");
    for c in &custs {
        let at: Vec<String> = seen_at[c].iter().map(|s| format!("S{s}")).collect();
        print!("  {:<22} at {:<10}", label(*c), at.join(","));
        for (k, (p, b)) in per_class[c].iter().enumerate() {
            if *p > 0 {
                print!("  {}: {} pkts, {} KB, {} B/pkt", CLASS_NAMES[k], p, b / 1000, b / p);
            }
        }
        println!();
    }

    // ---- latency ----
    println!("\n== keepalive one-way delay, us (n: keepalives heard in the window) ==");
    println!("  {:<12} {:>5} {:>5} {:>7} {:>7} {:>7}", "link", "end_s", "n", "p1", "p50", "p99");
    let mut lat: Vec<(u8, u16, u16, PortLatency)> = Vec::new();
    for r in &records {
        if let Record::Latency { switch, end_s, ports } = r {
            lat.extend(ports.iter().map(|p| (*switch, p.port, *end_s, *p)));
        }
    }
    lat.sort_by_key(|(s, port, end, _)| (*s, *port, *end));
    for (s, _, end, p) in lat {
        println!("  S{:<2} p{:<2} <-S{:<2} {:>5} {:>5} {:>7} {:>7} {:>7}", s, p.port, p.neighbour, end, p.count, p.p1, p.p50, p.p99);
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
        })
        .or_default() += 1;
    }
    println!("\n== log: {} bytes, {} decoded, {} records {:?} ==", log.len(), used, records.len(), kinds);
    if used != log.len() {
        println!("!! {} trailing bytes did not decode", log.len() - used);
    }
}
