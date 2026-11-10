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
//! every port's p1/p50/p99 and keepalive count for every window, every
//! ROUTES entry, and the rebuilt link load and delivery for every second.
//!
//! The last sections rebuild each link's load from what entered the
//! network (TRAFFIC), where it went (ROUTES) and what was refused on the
//! way (DROPS), and check it against what each switch measured coming in
//! (LINKS) and going out to hosts (TRAFFIC's egress cells). If they agree,
//! the per-customer tables above can be trusted to say which customer
//! loaded which link. Port-based logs instead report local-host sent/received
//! counters: their peer identity is unavailable, so sender-based ACK paths
//! and flow reconstruction are not derived from them.

use our_logger::{CLASSES, CLASS_ACK, CLASS_NAMES, CLASS_NEW, Cell, EGRESS_BIT, PortLatency, Record, UNNUMBERED_BIT, resolve};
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

// ---- rebuilding link load ----
// Pure functions over the decoded log, so the tests below can feed them
// hand-made records.

/// Hosts attach at port 100 and up; switch-to-switch ports are below.
const HOST_PORT: u16 = 100;
/// A cell's class, without the unnumbered and egress bits.
const CLASS_MASK: u8 = 0x3f;
/// A walk that has not reached a host after this many switches is a loop.
const MAX_HOPS: usize = 32;
/// Bytes of one harness keepalive. LINKS counts them; TRAFFIC does not.
const KEEPALIVE_B: f64 = 64.0;

/// (switch, port) -> the neighbour LATENCY saw on it: the topology.
type Faces = BTreeMap<(u8, u16), u8>;
/// (switch, cust, dir) -> every ROUTES entry for it, oldest first: (sec, ports).
type Routes = BTreeMap<(u8, u8, u8), Vec<(u16, Vec<u16>)>>;
/// (switch, port, sec) -> a value for that port in that second.
type PortSec<T> = BTreeMap<(u8, u16, u16), T>;

fn neighbours(records: &[Record]) -> Faces {
    let mut faces = BTreeMap::new();
    for r in records {
        if let Record::Latency { switch, ports, .. } = r {
            for p in ports {
                faces.insert((*switch, p.port), p.neighbour);
            }
        }
    }
    faces
}

/// The other end of the link on port `p` of `s`: the neighbour, and its
/// port that faces `s`. Rebuilt load leaves by (s, p); LINKS measures it
/// coming in at the far end.
fn far_end(faces: &Faces, s: u8, p: u16) -> Option<(u8, u16)> {
    let n = *faces.get(&(s, p))?;
    faces.iter().find(|((sw, _), nb)| *sw == n && **nb == s).map(|((_, q), _)| (n, *q))
}

fn route_history(records: &[Record]) -> Routes {
    let mut h: Routes = BTreeMap::new();
    for r in records {
        if let Record::Routes { switch, sec, routes } = r {
            for rt in routes {
                h.entry((*switch, rt.cust, rt.dir)).or_default().push((*sec, rt.port_list()));
            }
        }
    }
    // Reports can reach the log out of order. The sort is stable, so of
    // two entries for one second the later written wins.
    for v in h.values_mut() {
        v.sort_by_key(|(sec, _)| *sec);
    }
    h
}

/// The ports `cust`'s packets in direction `dir` leave `switch` by in
/// second `sec`: the newest entry labelled `sec` or earlier. None before
/// the first entry, or if it lists no port.
fn route_at(h: &Routes, switch: u8, cust: u8, dir: u8, sec: u16) -> Option<&[u16]> {
    let v = h.get(&(switch, cust, dir))?;
    v.iter().rev().find(|(s, _)| *s <= sec).map(|(_, p)| p.as_slice()).filter(|p| !p.is_empty())
}

/// 1 for acks (routed toward the customer they are credited to), else 0.
fn dir_of(class: u8) -> u8 {
    u8::from(class & CLASS_MASK == CLASS_ACK)
}

/// (sec, switch, cust, dir) -> (pkts, bytes) entering the network there:
/// ingress cells, numbered and not, new-connection counts left out.
fn ingress(records: &[Record]) -> BTreeMap<(u16, u8, u8, u8), (f64, f64)> {
    let mut m: BTreeMap<_, (f64, f64)> = BTreeMap::new();
    for r in records {
        if let Record::Traffic { switch, sec, cells } = r {
            for c in cells.iter().filter(|c| c.class & EGRESS_BIT == 0 && c.class & CLASS_MASK != CLASS_NEW) {
                let e = m.entry((*sec, *switch, c.cust, dir_of(c.class))).or_default();
                e.0 += c.pkts as f64;
                e.1 += c.bytes as f64;
            }
        }
    }
    m
}

/// (cust, dir, sec) -> bytes leaving the network to hosts: egress cells.
fn egress(records: &[Record]) -> BTreeMap<(u8, u8, u16), f64> {
    let mut m = BTreeMap::new();
    for r in records {
        if let Record::Traffic { sec, cells, .. } = r {
            for c in cells.iter().filter(|c| c.class & EGRESS_BIT != 0 && c.class & CLASS_MASK != CLASS_NEW) {
                *m.entry((c.cust, dir_of(c.class), *sec)).or_default() += c.bytes as f64;
            }
        }
    }
    m
}

/// Local-host bytes: data sent, data received, ACKs sent, ACKs received.
/// No peer association is inferred, including when a host serves many senders.
fn host_totals(records: &[Record]) -> BTreeMap<u8, [u64; 4]> {
    let mut totals = BTreeMap::<u8, [u64; 4]>::new();
    for r in records {
        if let Record::Traffic { cells, .. } = r {
            for c in cells {
                let class = c.class & CLASS_MASK;
                if class >= CLASSES as u8 { continue; }
                let column = 2 * usize::from(class == CLASS_ACK) + usize::from(c.class & EGRESS_BIT != 0);
                totals.entry(c.cust).or_default()[column] += c.bytes as u64;
            }
        }
    }
    totals
}

/// (second, range, protocol) -> sent packets/bytes, received packets/bytes.
fn endpoint_traffic(records: &[Record]) -> BTreeMap<(u16,u8,u8),[u64;4]> {
    let mut rows=BTreeMap::<(u16,u8,u8),[u64;4]>::new();
    for r in records {
        if let Record::Traffic{sec,cells,..}=r {
            for c in cells {
                let class=c.class&CLASS_MASK;
                if class>=CLASSES as u8 {continue;}
                let offset=if c.class&EGRESS_BIT!=0 {2} else {0};
                let row=rows.entry((*sec,c.cust,class)).or_default();
                row[offset]+=c.pkts as u64;row[offset+1]+=c.bytes as u64;
            }
        }
    }
    rows
}

/// What the walk along the routes found.
#[derive(Debug, Default)]
struct Rebuilt {
    /// (pkts, bytes) offered to each port, before its drops; host ports too.
    offered: PortSec<(f64, f64)>,
    /// Bytes leaving by each switch port, after its drops: what the far
    /// end should count coming in.
    link: PortSec<f64>,
    /// (cust, dir, sec) -> bytes leaving to hosts, after drops there.
    delivered: BTreeMap<(u8, u8, u16), f64>,
    /// Bytes the drops took off.
    dropped: f64,
    /// Bytes that met a switch with no route for them, or a port with no
    /// known neighbour: the walk lost them.
    unrouted: f64,
    /// Bytes still going after MAX_HOPS switches.
    looped: f64,
    /// (switch, port) -> customer packets refused in seconds the walk sent
    /// nothing through it: drops of traffic the routes do not explain.
    blind: BTreeMap<(u8, u16), u64>,
}

/// Walk one ingress cell from `start` along the routes of second `sec`,
/// halving at each split and keeping (1 - frac) at each port it leaves by.
/// Branches that meet again at a switch are merged, so a split never
/// doubles the work.
#[allow(clippy::too_many_arguments)]
fn walk(faces: &Faces, routes: &Routes, frac: &PortSec<f64>, out: &mut Rebuilt, start: u8, cust: u8, dir: u8, sec: u16, pkts: f64, bytes: f64) {
    let mut here: BTreeMap<u8, (f64, f64)> = BTreeMap::from([(start, (pkts, bytes))]);
    for _ in 0..MAX_HOPS {
        let mut next: BTreeMap<u8, (f64, f64)> = BTreeMap::new();
        for (s, (pk, b)) in here {
            let Some(ports) = route_at(routes, s, cust, dir, sec) else {
                out.unrouted += b;
                continue;
            };
            let share = ports.len() as f64;
            for &port in ports {
                let (pk, b) = (pk / share, b / share);
                let o = out.offered.entry((s, port, sec)).or_default();
                o.0 += pk;
                o.1 += b;
                let keep = 1.0 - frac.get(&(s, port, sec)).copied().unwrap_or(0.0);
                out.dropped += b * (1.0 - keep);
                let (pk, b) = (pk * keep, b * keep);
                if port >= HOST_PORT {
                    *out.delivered.entry((cust, dir, sec)).or_default() += b;
                    continue;
                }
                *out.link.entry((s, port, sec)).or_default() += b;
                match faces.get(&(s, port)) {
                    Some(n) => {
                        let e = next.entry(*n).or_default();
                        e.0 += pk;
                        e.1 += b;
                    }
                    None => out.unrouted += b,
                }
            }
        }
        if next.is_empty() {
            return;
        }
        here = next;
    }
    out.looped += here.values().map(|(_, b)| b).sum::<f64>();
}

/// Every ingress cell walked along its second's routes, twice. Pass 1,
/// with no drops, gives what each port was offered. A port's refused
/// packets, at the mean size offered there, over the bytes offered, is
/// the share it dropped (at most all of it). Pass 2 walks again keeping
/// the rest at every port. Pass 1 does not take upstream drops off, so
/// where two congested ports are in series the second one's share comes
/// out a little low.
fn rebuild(records: &[Record]) -> Rebuilt {
    let faces = neighbours(records);
    let routes = route_history(records);
    let flows = ingress(records);
    let mut refused: PortSec<u64> = BTreeMap::new();
    for r in records {
        if let Record::Drops { switch, sec, ports } = r {
            for d in ports.iter().filter(|d| d.customer > 0) {
                *refused.entry((*switch, d.port, *sec)).or_default() += d.customer as u64;
            }
        }
    }
    let run = |frac: &PortSec<f64>| {
        let mut out = Rebuilt::default();
        for (&(sec, s, cust, dir), &(pk, b)) in &flows {
            walk(&faces, &routes, frac, &mut out, s, cust, dir, sec, pk, b);
        }
        out
    };
    let first = run(&BTreeMap::new());
    let mut frac = BTreeMap::new();
    let mut blind: BTreeMap<(u8, u16), u64> = BTreeMap::new();
    for (&(s, port, sec), &n) in &refused {
        match first.offered.get(&(s, port, sec)) {
            Some(&(pk, b)) if pk > 0.0 && b > 0.0 => {
                let lost = n as f64 * (b / pk);
                frac.insert((s, port, sec), (lost / b).min(1.0));
            }
            _ => *blind.entry((s, port)).or_default() += n,
        }
    }
    let mut out = run(&frac);
    out.blind = blind;
    out
}

/// One link in one second: rebuilt bytes leaving `from`, against LINKS
/// bytes in at `to`, and the keepalives LINKS also counted there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LinkSec {
    from: (u8, u16),
    to: (u8, u16),
    sec: u16,
    measured: f64,
    rebuilt: f64,
    keepalive: f64,
}

impl LinkSec {
    /// Rebuilt, keepalives added, less measured.
    fn error(&self) -> f64 {
        self.rebuilt + self.keepalive - self.measured
    }
}

/// Every LINKS value whose port has a known far end, paired with the
/// rebuilt load toward it. A second with no LINKS from the measuring
/// switch is a lost report and is left out, not counted as zero. The
/// keepalives are 64 B times the LATENCY count of the window ending at
/// `sec + 1`, the one that covers `sec`.
fn check_links(records: &[Record], rebuilt: &Rebuilt) -> Vec<LinkSec> {
    let faces = neighbours(records);
    let mut heard: PortSec<u16> = BTreeMap::new();
    for r in records {
        if let Record::Latency { switch, end_s, ports } = r {
            for p in ports {
                heard.insert((*switch, p.port, *end_s), p.count);
            }
        }
    }
    let mut out = Vec::new();
    for r in records {
        if let Record::Links { switch, sec, ports } = r {
            for &(q, bytes) in ports.iter().filter(|(q, _)| *q < HOST_PORT) {
                let Some(from) = far_end(&faces, *switch, q) else { continue };
                out.push(LinkSec {
                    from,
                    to: (*switch, q),
                    sec: *sec,
                    measured: bytes as f64,
                    rebuilt: rebuilt.link.get(&(from.0, from.1, *sec)).copied().unwrap_or(0.0),
                    keepalive: KEEPALIVE_B * heard.get(&(*switch, q, sec + 1)).copied().unwrap_or(0) as f64,
                });
            }
        }
    }
    out
}

/// The path(s) `cust`'s packets in `dir` take from `start` in second `sec`,
/// as switch lists: "S1 S2 S3 host". A split gives one path per branch.
/// "?" ends a path at a switch with no route yet, or a port with no known
/// neighbour; "loop" one that comes back to a switch it passed.
fn paths(faces: &Faces, routes: &Routes, start: u8, cust: u8, dir: u8, sec: u16) -> Vec<String> {
    fn go(faces: &Faces, routes: &Routes, at: u8, key: (u8, u8, u16), seen: &mut Vec<u8>, out: &mut Vec<String>) {
        let line = |seen: &[u8], end: &str| seen.iter().map(|s| format!("S{s}")).chain([end.to_string()]).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        if seen.contains(&at) || seen.len() >= MAX_HOPS {
            out.push(line(seen, &format!("S{at} loop")));
            return;
        }
        seen.push(at);
        match route_at(routes, at, key.0, key.1, key.2) {
            None => out.push(line(seen, "?")),
            Some(ports) => {
                for &p in ports {
                    if p >= HOST_PORT {
                        out.push(line(seen, "host"));
                    } else if let Some(n) = faces.get(&(at, p)) {
                        go(faces, routes, *n, key, seen, out);
                    } else {
                        out.push(line(seen, &format!("p{p}?")));
                    }
                }
            }
        }
        seen.pop();
    }
    let mut out = Vec::new();
    go(faces, routes, start, (cust, dir, sec), &mut Vec::new(), &mut out);
    out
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
    let (decoded, used) = Record::decode_with_bytes_read(&log);
    let by_host = decoded.iter().any(|r| matches!(r, Record::PortTraffic { .. } | Record::AddressTraffic { .. } | Record::LocalTraffic { .. }));
    let kinds = record_kinds(&decoded);
    let records = resolve::by_customer(decoded).unwrap_or_else(|e| panic!("{log_path}: {e}"));

    print_bursts(&records);
    print_fine_series(&records, detail);
    print_run3(&records);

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
                // Packets leaving to a host were counted once already, where
                // they entered; the tables here show what enters.
                if class & EGRESS_BIT != 0 {
                    continue;
                }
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
    let secs: BTreeSet<u16> = pkts_sec.keys().map(|(s, _)| *s).collect();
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
    println!("\n== packets per second: {} ==", if by_host { "data sent / ACKs sent by local host" } else { "sent / acks back" });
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
    println!("\n== per customer: {} ==", if by_host { "where the local host sends data and ACKs, and by class" } else { "where it sends from, where its acks come back, and by class" });
    for c in &custs {
        print!("  {:<22} sends at {:<8} {} {:<8}", label(*c), at(&sends_at, c), if by_host { "ACKs sent at" } else { "acked at" }, at(&acked_at, c));
        for (k, (p, b)) in per_class[c].iter().enumerate() {
            if *p > 0 {
                print!("  {}: {} pkts, {} KB, {} B/pkt", CLASS_NAMES[k], p, b / 1000, b / p);
            }
        }
        println!();
    }
    if detail {
        // (cust, sec, egress, class) -> (pkts, bytes); seq-0 packets are
        // folded back into their class, new connections left out.
        let mut by_class: BTreeMap<(u8, u16, bool, u8), (u64, u64)> = BTreeMap::new();
        for r in &records {
            if let Record::Traffic { sec, cells, .. } = r {
                for &Cell { cust, class, pkts, bytes } in cells {
                    if class == CLASS_NEW {
                        continue;
                    }
                    let base = class & !(UNNUMBERED_BIT | EGRESS_BIT);
                    let e = by_class.entry((cust, *sec, class & EGRESS_BIT != 0, base.min(CLASSES as u8 - 1))).or_default();
                    e.0 += pkts as u64;
                    e.1 += bytes as u64;
                }
            }
        }
        println!("\n== per customer, class and second: pkts / kbit/s / B per pkt ==");
        println!("   {}", if by_host {
            "in = sent by this local host, out = received by it; ACKs follow the same local-host identity"
        } else {
            "in = entering at the switch it was sent from, out = leaving to a host (egress); acks are credited to the customer they ack"
        });
        let bc_custs: BTreeSet<u8> = by_class.keys().map(|k| k.0).collect();
        for c in bc_custs {
            let cols: BTreeSet<(bool, u8)> = by_class.keys().filter(|k| k.0 == c).map(|k| (k.2, k.3)).collect();
            let rows: BTreeSet<u16> = by_class.keys().filter(|k| k.0 == c).map(|k| k.1).collect();
            println!("  {}", label(c));
            print!("  {:>5}", "sec");
            for (out, class) in &cols {
                print!(" {:>20}", format!("{} {}", CLASS_NAMES[*class as usize], if *out { "out" } else { "in" }));
            }
            println!();
            for s in rows {
                print!("  {s:>5}");
                for (out, class) in &cols {
                    match by_class.get(&(c, s, *out, *class)) {
                        Some((p, b)) => print!(" {:>20}", format!("{p} / {} / {}", b * 8 / 1000, b / p.max(&1))),
                        None => print!(" {:>20}", "."),
                    }
                }
                println!();
            }
        }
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
    let faces = neighbours(&records);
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
    if detail {
        println!("\n== packets refused at egress, every port and second: customer / report ==");
        for r in &records {
            if let Record::Drops { switch, sec, ports } = r {
                for d in ports {
                    println!("  {sec:>3} s  S{switch:<2} p{}->{:<4} {:>6} / {}", d.port, toward(*switch, d.port), d.customer, d.report);
                }
            }
        }
    }

    if by_host {
        println!("\n== local-host traffic, KB over the run ==");
        println!("   Each range identifies a local endpoint. Receive counts are offered to the host egress queue, before drops.");
        println!("  {:<22} {:>12} {:>12} {:>12} {:>12}", "customer", "data sent", "data received", "ACKs sent", "ACKs received");
        for (cust, totals) in host_totals(&records) {
            println!("  {:<22.22} {:>12.1} {:>12.1} {:>12.1} {:>12.1}", label(cust),
                totals[0] as f64 / 1000.0, totals[1] as f64 / 1000.0,
                totals[2] as f64 / 1000.0, totals[3] as f64 / 1000.0);
        }
        if host_totals(&records).get(&0).is_some_and(|totals| totals.iter().any(|n| *n > 0)) {
            println!("!! Unknown totals include exact-key table collisions: their addresses could not be retained; no subnet is inferred.");
        }
        let rows=endpoint_traffic(&records);
        let mut totals=BTreeMap::<(u8,u8),[u64;4]>::new();
        for ((_,cust,class),row) in &rows {
            for (dst,value) in totals.entry((*cust,*class)).or_default().iter_mut().zip(row) {*dst+=value;}
        }
        println!("\n== endpoint traffic by protocol, full-run totals ==");
        println!("  {:<22} {:<5} {:>12} {:>12} {:>12} {:>12}","range","proto","send pkts","send bytes","recv pkts","recv bytes");
        for ((cust,class),r) in totals {
            println!("  {:<22} {:<5} {:>12} {:>12} {:>12} {:>12}",label(cust),["other","TCP","UDP","ACK"][class as usize],r[0],r[1],r[2],r[3]);
        }
        if detail {
            println!("\n== endpoint traffic by second and protocol (held estimates) ==");
            println!("  sec range proto send_pkts send_bytes recv_pkts recv_bytes");
            for ((sec,cust,class),r) in rows {
                println!("  {sec:>3} {} {} {} {} {} {}",label(cust),["other","TCP","UDP","ACK"][class as usize],r[0],r[1],r[2],r[3]);
            }
        }
        println!("   These are endpoint totals, not source-destination pairs; correlating them does not prove a flow. Measured LINKS remain available.");
    }

    // ---- routes ----
    let routes = route_history(&records);
    let dir_name = |dir: u8| if dir == 0 { "data" } else { "acks" };
    println!("\n== routes: each customer's path from where it enters, and the second it changed ==");
    println!("   {}", if by_host { "data paths only, from the sending host; raw ROUTES entries remain sender-keyed" }
        else { "data: its packets, from the switch they enter at; acks: the acks credited to it, from its receiver's switch" });
    println!("   a path holds from the second shown; '|' = a split, '?' = no route there (yet)");
    if routes.is_empty() {
        println!("!! the log has no ROUTES record: no paths, and the link load below cannot be rebuilt");
    } else {
        // Every second anything was reported in, so a change shows at the
        // second it took effect.
        let route_secs: BTreeSet<u16> = records
            .iter()
            .filter_map(|r| match r {
                Record::Traffic { sec, .. } | Record::Routes { sec, .. } => Some(*sec),
                _ => None,
            })
            .collect();
        let rcusts: BTreeSet<u8> = routes.keys().map(|(_, c, _)| *c).chain(sends_at.keys().copied()).chain(acked_at.keys().copied()).collect();
        for c in &rcusts {
            for dir in 0..(if by_host { 1 } else { 2 }) {
                let starts = if dir == 0 { sends_at.get(c) } else { acked_at.get(c) };
                for start in starts.into_iter().flatten() {
                    let mut last: Option<String> = None;
                    for s in &route_secs {
                        let now = paths(&faces, &routes, *start, *c, dir, *s).join(" | ");
                        if last.as_ref() != Some(&now) {
                            let who = if last.is_none() { format!("{} {} from S{start}", label(*c), dir_name(dir)) } else { String::new() };
                            println!("  {who:<34.34} {s:>3} s  {now}");
                            last = Some(now);
                        }
                    }
                }
            }
        }
        if detail {
            println!("\n== every ROUTES entry: switch, customer, ports left by (p100+ = a host) ==");
            for r in &records {
                if let Record::Routes { switch, sec, routes } = r {
                    for rt in routes {
                        let ports: Vec<String> = rt.port_list().iter().map(|p| format!("p{p}->{}", toward(*switch, *p))).collect();
                        println!("  {sec:>3} s  S{switch:<2} {:<22.22} {}  {}", label(rt.cust), dir_name(rt.dir), ports.join(" "));
                    }
                }
            }
        }
    }

    // ---- link load, rebuilt and checked ----
    if !routes.is_empty() && !by_host {
        let rebuilt = rebuild(&records);
        let checks = check_links(&records, &rebuilt);
        println!("\n== link load rebuilt from TRAFFIC, ROUTES and DROPS, against LINKS, Mbit/s ==");
        println!("   rebuilt: each second's ingress walked along that second's routes, halved at a split, less each port's drops");
        println!("   S1 p0->S2 p3: rebuilt leaving S1 by p0, measured coming in at S2 p3");
        println!("   keepalives (64 B x LATENCY count) are ADDED to rebuilt; error = rebuilt + keepalives - measured");
        if checks.is_empty() {
            println!("!! the log has no LINKS record (or LATENCY gives no topology): nothing to check against");
        } else {
            let mut by_link: BTreeMap<((u8, u16), (u8, u16)), Vec<LinkSec>> = BTreeMap::new();
            for c in &checks {
                by_link.entry((c.from, c.to)).or_default().push(*c);
            }
            let name = |c: &LinkSec| format!("S{} p{}->S{} p{}", c.from.0, c.from.1, c.to.0, c.to.1);
            println!("  {:<16} {:>3}  {:>8} {:>8} {:>8} {:>8} {:>7}", "link", "s", "measured", "rebuilt", "keepalv", "error", "");
            for secs in by_link.values() {
                let n = secs.len() as f64;
                let mean = |f: fn(&LinkSec) -> f64| secs.iter().map(f).sum::<f64>() / n;
                let (m, e) = (mean(|c| c.measured), mean(LinkSec::error));
                let pct = if m > 0.0 { format!("{:+.1}%", 100.0 * e / m) } else { String::new() };
                println!(
                    "  {:<16} {:>3}  {:>8.2} {:>8.2} {:>8.2} {:>+8.2} {pct:>7}",
                    name(&secs[0]),
                    secs.len(),
                    mbps(m),
                    mbps(mean(|c| c.rebuilt)),
                    mbps(mean(|c| c.keepalive)),
                    mbps(e)
                );
            }
            let mut worst: Vec<&LinkSec> = checks.iter().collect();
            worst.sort_by(|a, b| b.error().abs().total_cmp(&a.error().abs()));
            println!("  worst seconds:");
            for c in worst.iter().take(5) {
                println!(
                    "    {:<16} {:>3} s  measured {:>7.2}  rebuilt {:>7.2}  keepalv {:>5.2}  error {:>+7.2}",
                    name(c),
                    c.sec,
                    mbps(c.measured),
                    mbps(c.rebuilt),
                    mbps(c.keepalive),
                    mbps(c.error())
                );
            }
            if detail {
                println!("\n== rebuilt against LINKS, every link and second, Mbit/s ==");
                for c in &checks {
                    println!(
                        "  {:<16} {:>3} s  measured {:>7.2}  rebuilt {:>7.2}  keepalv {:>5.2}  error {:>+7.2}",
                        name(c),
                        c.sec,
                        mbps(c.measured),
                        mbps(c.rebuilt),
                        mbps(c.keepalive),
                        mbps(c.error())
                    );
                }
            }
            let measured: f64 = checks.iter().map(|c| c.measured).sum();
            let off: f64 = checks.iter().map(|c| c.error().abs()).sum();
            println!(
                "  summary: sum |rebuilt + keepalives - measured| / sum measured = {:.1}% over {} link-seconds on {} links",
                100.0 * off / measured.max(1.0),
                checks.len(),
                by_link.len()
            );
            let compared: BTreeSet<(u8, u16, u16)> = checks.iter().map(|c| (c.from.0, c.from.1, c.sec)).collect();
            let unchecked: f64 = rebuilt.link.iter().filter(|(k, _)| !compared.contains(k)).map(|(_, b)| b).sum();
            if unchecked > 0.0 {
                println!("  {:.0} KB rebuilt on link-seconds with no LINKS to check against (a lost report, or no far end known)", unchecked / 1000.0);
            }
        }
        let ingressed: f64 = ingress(&records).values().map(|(_, b)| b).sum();
        println!(
            "  of {:.0} KB entering: {:.0} KB dropped by the drop shares, {:.0} KB met no route, {:.0} KB looped",
            ingressed / 1000.0,
            rebuilt.dropped / 1000.0,
            rebuilt.unrouted / 1000.0,
            rebuilt.looped / 1000.0
        );
        for ((s, p), n) in &rebuilt.blind {
            println!("!! S{s} p{p}->{} refused {n} customer packets in seconds no rebuilt flow left by it", toward(*s, *p));
        }

        // ---- delivery ----
        let out = egress(&records);
        println!("\n== delivery to hosts, KB over the run: rebuilt against TRAFFIC's egress cells ==");
        if out.is_empty() {
            println!("!! the log has no egress cells: nothing to check delivery against");
        } else {
            let mut sums: BTreeMap<(u8, u8), [f64; 3]> = BTreeMap::new();
            for (&(_, _, cust, dir), &(_, b)) in &ingress(&records) {
                sums.entry((cust, dir)).or_default()[0] += b;
            }
            for (&(cust, dir, _), &b) in &out {
                sums.entry((cust, dir)).or_default()[1] += b;
            }
            for (&(cust, dir, _), &b) in &rebuilt.delivered {
                sums.entry((cust, dir)).or_default()[2] += b;
            }
            println!("  {:<22} {:<4} {:>9} {:>9} {:>9} {:>9} {:>7}", "customer", "", "ingress", "egress", "rebuilt", "error", "");
            for ((cust, dir), [i, e, d]) in &sums {
                let pct = if *e > 0.0 { format!("{:+.1}%", 100.0 * (d - e) / e) } else { String::new() };
                println!(
                    "  {:<22.22} {:<4} {:>9.0} {:>9.0} {:>9.0} {:>+9.0} {pct:>7}",
                    label(*cust),
                    dir_name(*dir),
                    i / 1000.0,
                    e / 1000.0,
                    d / 1000.0,
                    (d - e) / 1000.0
                );
            }
            let measured: f64 = out.values().sum();
            let keys: BTreeSet<(u8, u8, u16)> = out.keys().chain(rebuilt.delivered.keys()).copied().collect();
            let off: f64 = keys.iter().map(|k| (rebuilt.delivered.get(k).unwrap_or(&0.0) - out.get(k).unwrap_or(&0.0)).abs()).sum();
            println!("  summary: sum |rebuilt - egress| / sum egress = {:.1}% over {} customer-seconds", 100.0 * off / measured.max(1.0), keys.len());
            if detail {
                println!("\n== delivery per customer and second, KB: egress / rebuilt ==");
                for k @ (cust, dir, sec) in &keys {
                    println!(
                        "  {sec:>3} s  {:<22.22} {}  {:>8.1} {:>8.1}",
                        label(*cust),
                        dir_name(*dir),
                        out.get(k).unwrap_or(&0.0) / 1000.0,
                        rebuilt.delivered.get(k).unwrap_or(&0.0) / 1000.0
                    );
                }
            }
        }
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

    // ---- min TTL ----
    // (switch, port) -> window end -> lowest TTL in.
    let mut min_ttl: BTreeMap<(u8, u16), BTreeMap<u16, u8>> = BTreeMap::new();
    for r in &records {
        if let Record::MinTtl { switch, end_s, ports } = r {
            for (port, ttl) in ports {
                min_ttl.entry((*switch, *port)).or_default().insert(*end_s, *ttl);
            }
        }
    }
    if !min_ttl.is_empty() {
        let faces = neighbours(&records);
        let ends: BTreeSet<u16> = min_ttl.values().flat_map(|w| w.keys().copied()).collect();
        println!("\n== lowest TTL in on each port, per window (customers start at 64; each switch takes 1) ==");
        println!("   row: the switch it came in at and the port, 'host' = from a host; column: the window's end, s; . = nothing came in");
        print!("{:<16}", "  in at");
        for e in &ends {
            print!("{e:>5}");
        }
        println!();
        for ((switch, port), windows) in &min_ttl {
            let from = if *port >= our_logger::APP_PORT {
                "host".to_string()
            } else {
                faces.get(&(*switch, *port)).map_or(format!("p{port}"), |n| format!("from S{n}"))
            };
            print!("  S{switch:<3} {from:<9}");
            for e in &ends {
                match windows.get(e) {
                    Some(t) => print!("{t:>5}"),
                    None => print!("{:>5}", "."),
                }
            }
            println!();
        }
    }

    if records.iter().any(|r| matches!(r, Record::HostTtls { .. })) {
        println!("\n== host-port UDP packets in at each low TTL, per second (HOST_TTLS) ==");
        println!("  switch  end s  count at TTL 0, 1, 2 ...  total  rungs lit  steps");
        for r in &records {
            if let Record::HostTtls { switch, end_s, steps, counts } = r {
                let total: u32 = counts.iter().map(|&c| u32::from(c)).sum();
                let lit = counts.iter().filter(|&&c| c > 0).count();
                let cells: String = counts.iter().map(|c| format!("{c:>4}")).collect();
                println!("  S{switch:<5} {end_s:>5}  {cells}  {total:>5}  {lit:>9}  {steps:>5}");
            }
        }
    }

    if records.iter().any(|r| matches!(r, Record::LowTtl { .. } | Record::LowTtlHosts { .. })) {
        println!("\n== low-TTL packet observations (arrival ms) ==");
        for r in &records {
            if let Record::LowTtlHosts { at_ms, switch, port, ttl, src, dst } = r {
                let endpoint = |ep: &our_logger::CustomerHost| ep.ip(&customers)
                    .map(|ip| format!("{} (c{})", std::net::Ipv4Addr::from(ip), ep.customer))
                    .unwrap_or_else(|| format!("c{} (IP unavailable)", ep.customer));
                println!("  {at_ms:5} ms  S{switch} p{port}  TTL {ttl}  {} -> {}", endpoint(src), endpoint(dst));
            }
            if let Record::LowTtl { at_ms, switch, port, ttl, src_customer, dst_customer } = r {
                println!("  {at_ms:5} ms  S{switch} p{port}  TTL {ttl}  c{src_customer} -> c{dst_customer}");
            }
        }
    }
    if records.iter().any(|r| matches!(r, Record::SizeQuintiles { .. })) {
        println!("\n== sampled ingress data packet sizes (bytes; estimated quintiles) ==");
        println!("  switch  window [s)  customer  samples   p20   p40   p60   p80  sample max");
        for record in &records {
            if let Record::SizeQuintiles { switch, start_s, end_s, rows } = record {
                for row in rows {
                    println!("  S{switch:<5} {start_s:>2}..{end_s:<2}       c{:<3}      {:>2}    {:>5} {:>5} {:>5} {:>5} {:>5}",
                        row.customer, row.samples, row.bytes[0], row.bytes[1], row.bytes[2], row.bytes[3], row.bytes[4]);
                }
            }
        }
    }
    if records.iter().any(|r| matches!(r, Record::SizeQuartiles { .. })) {
        println!("\n== sampled ingress packet sizes (approximate bytes; logarithmic quartiles) ==");
        println!("  switch  window [s)  customer  samples      p25      p50      p75");
        let size = |code| our_logger::decode_log_size(code).map(|n| format!("~{n:.1}"))
            .unwrap_or_else(|| format!(">={}", our_logger::LOG_SIZE_OVERFLOW_BYTES));
        for record in &records {
            if let Record::SizeQuartiles { switch, window, rows } = record {
                let start = *window as u16 * 5;
                let end = if *window == 7 { 39 } else { start + 5 };
                for row in rows {
                    println!("  S{switch:<5} {start:>2}..{end:<2}       c{:<3}      {:>2}    {:>8} {:>8} {:>8}",
                        row.customer, row.samples, size(row.codes[0]), size(row.codes[1]), size(row.codes[2]));
                }
            }
        }
    }
    // ---- footer ----
    println!("\n== log: {} bytes, {} decoded, {} records {:?} ==", log.len(), used, kinds.values().sum::<usize>(), kinds);
    if used != log.len() {
        println!("!! {} trailing bytes did not decode", log.len() - used);
    }
}

/// How many records of each kind the log holds, as written.
fn record_kinds(records: &[Record]) -> BTreeMap<&'static str, usize> {
    let mut kinds = BTreeMap::new();
    for r in records {
        *kinds.entry(match r {
            Record::AddressTraffic {..} => "address_traffic",
            Record::AddressMap {..} => "address_map",
            Record::LocalTraffic {..} => "local_traffic",
            Record::Bursts(_) => "bursts",
            Record::Fine(_) => "run3_history",
            Record::Run3(_) => "run3_totals_inventory",
            Record::Link { .. } => "link",
            Record::Customers(_) => "customers",
            Record::Traffic { .. } => "traffic",
            Record::Latency { .. } => "latency",
            Record::Pairs { .. } => "pairs",
            Record::Capacity { .. } => "capacity",
            Record::Drops { .. } => "drops",
            Record::Links { .. } => "links",
            Record::Routes { .. } => "routes",
            Record::MinTtl { .. } => "min_ttl",
            Record::HostTtls { .. } => "host_ttls",
            Record::LowTtl { .. } => "low_ttl",
            Record::LowTtlHosts { .. } => "low_ttl_hosts",
            Record::PortTraffic { .. } => "port_traffic",
            Record::CustomerDelta { .. } => "customer_delta",
            Record::Hosts { .. } => "hosts",
            Record::SizeQuintiles { .. } => "size_quintiles",
            Record::SizeQuartiles { .. } => "size_quartiles_log",
        })
        .or_default() += 1;
    }
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::{Dropped, Route};

    #[test]
    fn endpoint_protocol_rows_combine_unnumbered_sends_and_keep_receive_separate() {
        let records=vec![Record::Traffic{switch:1,sec:2,cells:vec![
            Cell{cust:1,class:1,pkts:2,bytes:200},
            Cell{cust:1,class:1|UNNUMBERED_BIT,pkts:1,bytes:100},
            Cell{cust:1,class:1|EGRESS_BIT,pkts:4,bytes:400},
            Cell{cust:1,class:CLASS_NEW,pkts:9,bytes:0},
            Cell{cust:1,class:CLASS_ACK|EGRESS_BIT,pkts:2,bytes:80},
        ]}];
        let rows=endpoint_traffic(&records);
        assert_eq!(rows.len(),2);
        assert_eq!(rows[&(2,1,1)],[3,300,4,400]);
        assert_eq!(rows[&(2,1,CLASS_ACK)],[0,0,2,80]);
    }

    // Four switches in a ring: S1 p0 - p0 S2 p1 - p0 S3 p1 - p1 S4 p0 - p1 S1.
    // So S1 -> S3 goes by S2 (p0) or by S4 (p1). Hosts sit on port 100.
    const RING: [(u8, u16, u8); 8] = [(1, 0, 2), (1, 1, 4), (2, 0, 1), (2, 1, 3), (3, 0, 2), (3, 1, 4), (4, 1, 1), (4, 0, 3)];

    /// LATENCY for the ring's window ending at `end_s`, `count` keepalives on every port.
    fn ring(end_s: u16, count: u16) -> Vec<Record> {
        let mut by: BTreeMap<u8, Vec<PortLatency>> = BTreeMap::new();
        for (s, port, neighbour) in RING {
            by.entry(s).or_default().push(PortLatency { port, neighbour, count, p1: 0, p50: 0, p99: 0 });
        }
        by.into_iter().map(|(switch, ports)| Record::Latency { switch, end_s, ports }).collect()
    }

    /// A route for customer 1's data leaving `switch` by `ports`.
    fn route(switch: u8, sec: u16, ports: &[u16]) -> Record {
        let bits = ports.iter().map(|&p| if p < HOST_PORT { 1u8 << (p + 1) } else { 1 << (Route::FIRST_HOST_IDX as u16 + p - HOST_PORT) }).fold(0, |a, b| a | b);
        Record::Routes { switch, sec, routes: vec![Route { cust: 1, dir: 0, ports: bits }] }
    }

    /// Customer 1's TCP entering at S1 in `sec`: 10 packets of 100 B.
    fn tcp(sec: u16) -> Record {
        Record::Traffic { switch: 1, sec, cells: vec![Cell { cust: 1, class: 1, pkts: 10, bytes: 1_000 }] }
    }

    /// S1 -> S2 -> S3 -> host, from second 0.
    fn by_s2() -> Vec<Record> {
        vec![route(1, 0, &[0]), route(2, 0, &[1]), route(3, 0, &[100])]
    }

    #[test]
    fn straight_path_matches_links() {
        let mut log = ring(6, 0);
        log.extend(by_s2());
        log.push(tcp(5));
        log.push(Record::Links { switch: 2, sec: 5, ports: vec![(0, 1_000), (1, 0)] });
        log.push(Record::Links { switch: 3, sec: 5, ports: vec![(0, 1_000), (1, 0)] });
        let r = rebuild(&log);
        assert_eq!(r.link, BTreeMap::from([((1, 0, 5), 1_000.0), ((2, 1, 5), 1_000.0)]));
        assert_eq!(r.delivered, BTreeMap::from([((1, 0, 5), 1_000.0)]));
        assert_eq!((r.unrouted, r.looped, r.dropped), (0.0, 0.0, 0.0));
        let checks = check_links(&log, &r);
        assert_eq!(checks.len(), 4);
        assert!(checks.iter().all(|c| c.error() == 0.0), "{checks:?}");
        assert_eq!(paths(&neighbours(&log), &route_history(&log), 1, 1, 0, 5), ["S1 S2 S3 host"]);
    }

    #[test]
    fn keepalives_are_added_from_the_window_after() {
        // The window ending at 6 covers second 5: 10 keepalives, 640 B.
        let mut log = ring(6, 10);
        log.extend(ring(5, 99));
        log.extend(by_s2());
        log.push(tcp(5));
        log.push(Record::Links { switch: 2, sec: 5, ports: vec![(0, 1_640)] });
        let checks = check_links(&log, &rebuild(&log));
        assert_eq!(checks, [LinkSec { from: (1, 0), to: (2, 0), sec: 5, measured: 1_640.0, rebuilt: 1_000.0, keepalive: 640.0 }]);
        assert_eq!(checks[0].error(), 0.0);
    }

    #[test]
    fn rebuilt_port_maps_to_far_end() {
        let faces = neighbours(&ring(1, 0));
        assert_eq!(far_end(&faces, 1, 0), Some((2, 0)));
        assert_eq!(far_end(&faces, 2, 1), Some((3, 0)));
        assert_eq!(far_end(&faces, 1, 1), Some((4, 1)));
        assert_eq!(far_end(&faces, 4, 0), Some((3, 1)));
        assert_eq!(far_end(&faces, 1, 7), None);
        // LINKS at S4 p1 is checked against what left S1 by p1.
        let mut log = ring(1, 0);
        log.push(Record::Links { switch: 4, sec: 0, ports: vec![(1, 5)] });
        let c = check_links(&log, &Rebuilt::default());
        assert_eq!((c[0].from, c[0].to), ((1, 1), (4, 1)));
    }

    #[test]
    fn route_change_mid_run() {
        let mut log = ring(1, 0);
        log.extend(by_s2());
        // From second 10, S1 sends by S4 instead.
        log.extend([route(1, 10, &[1]), route(4, 10, &[0])]);
        log.extend([tcp(5), tcp(12)]);
        let r = rebuild(&log);
        assert_eq!(r.link, BTreeMap::from([((1, 0, 5), 1_000.0), ((2, 1, 5), 1_000.0), ((1, 1, 12), 1_000.0), ((4, 0, 12), 1_000.0)]));
        assert_eq!(r.delivered.values().sum::<f64>(), 2_000.0);
        let (faces, routes) = (neighbours(&log), route_history(&log));
        assert_eq!(paths(&faces, &routes, 1, 1, 0, 9), ["S1 S2 S3 host"]);
        assert_eq!(paths(&faces, &routes, 1, 1, 0, 10), ["S1 S4 S3 host"]);
    }

    #[test]
    fn no_route_yet_is_unrouted() {
        let mut log = ring(1, 0);
        log.extend([route(1, 3, &[0]), route(2, 3, &[1]), route(3, 3, &[100])]);
        log.push(tcp(2));
        let r = rebuild(&log);
        assert_eq!((r.unrouted, r.link.len()), (1_000.0, 0));
        assert_eq!(paths(&neighbours(&log), &route_history(&log), 1, 1, 0, 2), ["S1 ?"]);
    }

    #[test]
    fn split_halves() {
        let mut log = ring(1, 0);
        log.extend([route(1, 0, &[0, 1]), route(2, 0, &[1]), route(4, 0, &[0]), route(3, 0, &[100])]);
        log.push(tcp(5));
        let r = rebuild(&log);
        assert_eq!(r.link, BTreeMap::from([((1, 0, 5), 500.0), ((1, 1, 5), 500.0), ((2, 1, 5), 500.0), ((4, 0, 5), 500.0)]));
        // The halves meet again at S3 and leave together.
        assert_eq!(r.offered[&(3, 100, 5)], (10.0, 1_000.0));
        assert_eq!(r.delivered[&(1, 0, 5)], 1_000.0);
        assert_eq!(paths(&neighbours(&log), &route_history(&log), 1, 1, 0, 5), ["S1 S2 S3 host", "S1 S4 S3 host"]);
    }

    #[test]
    fn drops_reduce_downstream_load() {
        let mut log = ring(1, 0);
        log.extend(by_s2());
        log.push(tcp(5));
        // S2 refuses 4 of the 10 packets on its way to S3; reports do not count.
        log.push(Record::Drops { switch: 2, sec: 5, ports: vec![Dropped { port: 1, customer: 4, report: 7 }] });
        let r = rebuild(&log);
        assert_eq!(r.link[&(1, 0, 5)], 1_000.0);
        assert_eq!(r.offered[&(2, 1, 5)], (10.0, 1_000.0));
        assert_eq!(r.link[&(2, 1, 5)], 600.0);
        assert_eq!(r.delivered[&(1, 0, 5)], 600.0);
        assert_eq!(r.dropped, 400.0);
        assert!(r.blind.is_empty());
    }

    #[test]
    fn drops_cap_at_all_and_unexplained_drops_show() {
        let mut log = ring(1, 0);
        log.extend(by_s2());
        log.push(tcp(5));
        log.push(Record::Drops { switch: 3, sec: 5, ports: vec![Dropped { port: 100, customer: 50, report: 0 }] });
        log.push(Record::Drops { switch: 4, sec: 5, ports: vec![Dropped { port: 0, customer: 3, report: 0 }] });
        let r = rebuild(&log);
        assert_eq!(r.delivered[&(1, 0, 5)], 0.0);
        assert_eq!(r.blind, BTreeMap::from([((4, 0), 3)]));
    }

    #[test]
    fn a_loop_stops() {
        let mut log = ring(1, 0);
        log.extend([route(1, 0, &[0]), route(2, 0, &[0])]);
        log.push(tcp(5));
        let r = rebuild(&log);
        assert_eq!(r.looped, 1_000.0);
        assert_eq!(paths(&neighbours(&log), &route_history(&log), 1, 1, 0, 5), ["S1 S2 S1 loop"]);
    }

    #[test]
    fn egress_and_new_cells_are_not_ingress() {
        let cells = vec![
            Cell { cust: 1, class: 1, pkts: 2, bytes: 200 },
            Cell { cust: 1, class: 1 | UNNUMBERED_BIT, pkts: 1, bytes: 60 },
            Cell { cust: 1, class: CLASS_ACK, pkts: 2, bytes: 120 },
            Cell { cust: 1, class: 1 | EGRESS_BIT, pkts: 3, bytes: 300 },
            Cell { cust: 1, class: CLASS_ACK | EGRESS_BIT | UNNUMBERED_BIT, pkts: 1, bytes: 60 },
            Cell { cust: 1, class: CLASS_NEW, pkts: 1, bytes: 0 },
        ];
        let log = [Record::Traffic { switch: 1, sec: 5, cells }];
        assert_eq!(ingress(&log), BTreeMap::from([((5, 1, 1, 0), (3.0, 260.0)), ((5, 1, 1, 1), (2.0, 120.0))]));
        assert_eq!(egress(&log), BTreeMap::from([((1, 0, 5), 300.0), ((1, 1, 5), 60.0)]));
    }
}

fn print_bursts(records: &[Record]) {
    use our_logger::bursts::{range, WINDOW_S};
    for r in records {
        let Record::Bursts(r) = r else { continue };
        println!("\n== {} {} [{:.1},{:.1}) s: {} reporting switches; flags={} ==",
            if r.candidates { "local candidates" } else { "top 5 among received reports" },
            if r.links { "dropping outgoing links" } else { "customer peaks (ranked by 100 ms bytes)" },
            r.window as f64 * WINDOW_S as f64, r.window as f64 * WINDOW_S as f64 + r.bins as f64 / 10.0, r.sources, r.flags);
        println!("   Counts are logarithmic ranges. Flags: 1=incomplete sampling, 2=partial window. Missing reports may change ranking.");
        for row in &r.rows {
            let t=&row.traffic;
            let at=|bin:u8| if bin==255 { "none".to_owned() } else {format!("[{:.1},{:.1})s", r.window as f64*WINDOW_S as f64+bin as f64/10.0,r.window as f64*WINDOW_S as f64+(bin as f64+1.0)/10.0)};
            println!("  S{} {}{} packets={} bytes={} peak_packets={} @{} peak_bytes={} @{} active_bins={}",
                row.switch,if r.links {"p"} else {"c"},row.id,range(t[0]),range(t[1]),range(t[2]),at(t[4]),range(t[3]),at(t[5]),t[6]);
            if r.links {println!("      drops={} peak_drops={} @{} drop_bins={}",range(row.drops[0]),range(row.drops[1]),at(row.drops[2]),row.drops[3]);}
        }
        if r.links {
            for customer in records.iter().filter_map(|other| match other {
                Record::Bursts(c) if !c.links && c.candidates == r.candidates && c.window == r.window => Some(c),
                _ => None,
            }).flat_map(|c| &c.rows) {
                let peak = customer.traffic[5];
                if peak == 255 { continue; }
                for link in &r.rows {
                    let offered = peak == link.traffic[5];
                    let dropped = peak == link.drops[2];
                    if offered || dropped {
                        println!("   timing match: S{} c{} byte peak, S{} p{} {} at bin {}",
                            customer.switch, customer.id, link.switch, link.id,
                            match (offered, dropped) { (true,true) => "offered-byte and drop peaks", (true,false) => "offered-byte peak", _ => "drop peak" }, peak);
                    }
                }
            }
            println!("   Timing matches alone do not establish a route or assign drops to a customer.");
        }
    }
}


fn history_bins(bins: &[Option<u8>]) -> String {
    bins.iter().map(|code| code.map(our_logger::bursts::range).unwrap_or_else(|| "missing".into())).collect::<Vec<_>>().join(" ")
}
fn print_fine_series(records: &[Record], detail: bool) {
    use our_logger::fine_series::Report as H;
    if !records.iter().any(|r|matches!(r,Record::Fine(_))) {return;}
    println!("\n== run3 100 ms packet histories ==");
    println!("  Counts are logarithmic ranges; 0 is exact zero, missing is unavailable. Flags: 1=final, 2=truncated, 4=incomplete.");
    println!("  History bin labels share nominal 100 ms boundaries; actual sampling offsets are bounded by each switch's TimingBounds record.");
    println!("  Camera source IP is preserved at both observation points. Host-egress offers are not confirmed host receipt; ACK deficits are not exact loss.");
    println!("  Link offers and far-end arrivals can differ across bin boundaries due to delay/queueing; link aggregates cannot assign camera loss.");
    let print_bins=|label:&str,bins:&[Option<u8>]| {
        println!("    {label}: {}/{} covered bins",bins.iter().filter(|x|x.is_some()).count(),bins.len());
        if detail {println!("      {}",history_bins(bins));}
    };
    for r in records {
        let Record::Fine(h)=r else{continue};
        match h {
            H::Fortnite{switch,id,start,flags,bins}=> {
                println!("  Fortnite-like UDP S{switch} source app-port {id} [{:.1},{:.1})s flags={flags}",*start as f64/10.0,(*start as usize+bins.len()) as f64/10.0);
                print_bins("source-host ingress packets",bins);
            }
            H::CameraCandidate{switch,port,peer,relevant,offered,received}=> {
                println!("  network candidate S{switch}:p{port} peer={peer} camera-route={relevant} [15,25)s; not a paired directed-link result");
                print_bins("outgoing queue offers",offered); print_bins("incoming arrivals on same local port (reverse direction)",received);
            }
            H::Camera{from_switch,from_port,to_switch,to_port,flags,offered,received}=> {
                let far=if *to_switch==255||*to_port==u16::MAX {"unresolved".into()}else{format!("S{to_switch}:p{to_port}")};
                println!("  camera-relevant directed link S{from_switch}:p{from_port} -> {far} [15,25)s flags={flags}");
                print_bins("outgoing queue offers",offered);print_bins("far-end incoming arrivals",received);
            }
            H::CameraIp{switch,ip:addr,flags,emitted,host_offered}=> {
                println!("  camera source {} observed at S{switch} [15,25)s flags={flags}; join same source IP across switches",ip(*addr));
                print_bins("source-host ingress emissions",emitted);print_bins("destination-host queue offers for that source IP",host_offered);
            }
            H::CameraIpWindow{switch,ip:addr,start,flags,emitted,host_offered}=> {
                println!("  reserved camera reference source {} observed at S{switch} [{:.1},{:.1})s flags={flags}; join same source IP across switches",ip(*addr),*start as f64/10.0,(*start as usize+emitted.len()) as f64/10.0);
                print_bins("source-host ingress emissions",emitted);print_bins("destination-host queue offers for that source IP",host_offered);
            }
            H::ClassHistory{switch,port,direction,class,start,flags,total,bins}=> {
                let direction=if *direction==0 {"app-to-switch ingress"} else {"switch-to-app queue offers"};
                let class=["other","TCP data","UDP data","ACK"][*class as usize];
                println!("  Sync attachment S{switch}:p{port} {direction} {class} [{:.1},{:.1})s flags={flags}; exact covered-bin packet total={total}",*start as f64/10.0,(*start as usize+bins.len()) as f64/10.0);
                print_bins("attachment aggregate packets",bins);
            }
            H::End{switch,cutoff,selected,rejected,camera_selected,camera_rejected,flags}=> {
                println!("  S{switch} final production cutoff={:.1}s Fortnite selected={selected} rejected={rejected}; camera IPs selected={camera_selected} rejected={camera_rejected}; flags={flags} (production, not delivery acknowledgement)",*cutoff as f64/10.0);
            }
        }
    }
}

#[cfg(test)]
mod fine_series_print_tests {
    use super::*;
    #[test]
    fn displays_ranges_and_missing_separately_from_zero() {
        let text=history_bins(&[Some(0),None,Some(our_logger::bursts::encode_count(10000)),Some(255)]);
        assert!(text.starts_with("0 missing "));assert!(text.contains(".."));assert!(text.contains(">="));
        assert!(!text.contains(" 255 "));
    }
}

fn print_run3(records: &[Record]) {
    use our_logger::run3::Rows;
    if !records.iter().any(|r|matches!(r,Record::Run3(_))) {return;}
    println!("\n== run3 inventory and cumulative observations ==");
    println!("  Repeated cumulative readings replace older totals; never sum them. Missing reports are unknown. Destinations count locally originating offered traffic, beginning after tracking installation.");
    println!("  Basic source/host-offer counters include data and ACKs. Interface observations may count a packet at multiple switches/directions. TTL rows label arrival (pre-decrement) or legacy program-observed (post-decrement) semantics. Neither reconstructs the original sender TTL across hops.");
    for r in records {
        let Record::Run3(r)=r else{continue};
        let time=r.tick as f64/10.0+r.offset_ns as f64/1e9;
        match &r.rows {
            Rows::SourcePorts(rows)=>for (source,port) in rows {
                println!("  S{} t={time:.9}s source {} observed at app ingress port {port}; basic port totals aggregate every source sharing that port",r.switch,ip(*source));
            },
            Rows::Pairs(rows)=>for (src,dst,class) in rows {
                let class=match class {0=>"other",1=>"TCP",2=>"UDP",3=>"ACK",_=>"invalid"};
                println!("  S{} t={time:.9}s pair {} -> {} class={class} (inventory, no attributed pair volume)",r.switch,ip(*src),ip(*dst));
            },
            Rows::Destinations(rows)=>for (dst,packets,bytes) in rows {
                println!("  S{} t={time:.9}s destination {} tracked offered contribution packets={packets} bytes={bytes} since table installation; earlier/untracked traffic is separate",r.switch,ip(*dst));
            },
            Rows::Basic(rows)=>for (port,v) in rows {
                println!("  S{} p{port} t={time:.9}s cumulative source-ingress packets={} bytes={}; host-egress offered packets={} bytes={}",r.switch,v[0],v[1],v[2],v[3]);
            },
            Rows::Interfaces(rows)=>for (port,v) in rows {
                println!("  S{} p{port} cutoff={time:.9}s cumulative nonzero-transport ingress={} offered-egress={}; observed TTL>64={} TTL>66={}",r.switch,v[0],v[1],v[2],v[3]);
            },
            Rows::ArrivalInterfaces(rows)=>for (port,v) in rows {
                println!("  S{} p{port} cutoff={time:.9}s cumulative nonzero-transport ingress={} offered-egress={}; arrival TTL>64={} TTL>66={} (before this switch decrements TTL)",r.switch,v[0],v[1],v[2],v[3]);
            },
            Rows::Repeats(rows)=>for (port,v) in rows {
                println!("  S{} app-port {port} t={time:.9}s cumulative sequence equal-highest={} below-highest={} (observations, not retransmit classifications)",r.switch,v[0],v[1]);
            },
            Rows::Acks(rows)=>for (port,v) in rows {println!("  S{} p{port} cutoff={time:.9}s ACK packets: source ingress={} offered to host={}",r.switch,v[0],v[1]);},
            Rows::Manifest(ports)=>println!("  S{} summary interface manifest {:?}; absent identities/counter kinds are unknown, not zero",r.switch,ports),
            Rows::CounterResets(rows)=>for (kind,id,tick) in rows {println!("  S{} kind={kind} identity={id} counter reset observed at tick={tick}; do not subtract across reset",r.switch);},
            Rows::DictionaryFull(limit)=>println!("  collector IP dictionary exhausted ({limit} IDs); new-address records omitted, no literal fallback; missing identities are unknown"),
            Rows::SummaryEnd(v)=>println!("  collector summary freeze tick={} cached identities={} written={} pending={} (nonzero pending means incomplete drain)",v[0],v[1],v[2],v[3]),
            Rows::Status(v)=>println!("  S{} t={time:.9}s discovery generation={} IPs={} pairs={} failed-insertion-attempts={}; cumulative untracked-pair packets={} bytes={}, unknown-destination packets={} bytes={}; flags={} skipped-log-records={} (flags: 1=generation exhausted, 2=malformed snapshots, 4=identity capacity rejected, 8=local export queue rejected copies)",r.switch,v[0],v[1],v[2],v[3],v[4],v[5],v[6],v[7],v[8],v[9]),
            Rows::TimingBounds(v)=>if v[0]<=v[1] {println!("  S{} cutoff={time:.9}s sampling offsets from nominal 100 ms boundaries: min={} ns max={} ns; missing callbacks remain missing coverage",r.switch,v[0],v[1]);}else{println!("  S{} cutoff={time:.9}s no valid sampling-offset coverage (empty bounds)",r.switch);},
            Rows::PairCoverage(v)=>println!("  S{} t={time:.9}s pair inventory: {} bytes, {} identities logged, {} omitted by log budget; discovery still operates",r.switch,v[0],v[1],v[2]),
            Rows::SelectionStatus(v)=>println!("  S{} t={time:.9}s global camera qualifying IPs={} selected={} rejected by cap={}; collector skipped log records={}",r.switch,v[0],v[1],v[2],v[3]),
            Rows::CameraPins(rows)=>for (port,source) in rows {
                println!("  S6 p{port} reserved camera attachment at {time:.9}s: {}",source.map(ip).unwrap_or_else(||"missing (reserved slot left empty)".into()));
            },
            Rows::CameraCandidates(rows)|Rows::CameraSelection(rows)=> {
                println!("  S{} t={time:.9}s camera {}: {}",r.switch,if matches!(&r.rows,Rows::CameraCandidates(_)){"candidates"}else{"selection"},rows.iter().map(|(addr,score)|format!("{} aggregate-source 10s score={score}",ip(*addr))).collect::<Vec<_>>().join(", "));
            }
        }
    }
}
