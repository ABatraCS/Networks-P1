//! Reads `signed.txt` (the transit files a person has seen signed by both
//! sides) and resolves each line to (our AS, their AS, price) through the
//! tracked `submission/sell/README.md`. Shared by `build.rs` (this crate's,
//! which writes the table the policy uses, and the simulator crate's, for
//! `a4_export_audit`) and by the unit tests. Every mistake is a build error,
//! never a silent no-op: a misspelled or unknown name, a peer or cache-access
//! file, a duplicate seat, or a World 3/4 entry whose seat number also
//! belongs to another, unlisted team (see `shared_seat_error`).
#![allow(dead_code)]

/// Our seat in each world (fixed for the game, R2). The README lists only
/// the other side, so this is the one hand-kept number here.
pub const OUR_AS: [(u32, u32); 4] = [(1, 5), (2, 29), (3, 13), (4, 13)];

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The sell-file name, or `w<N>:AS<n>` for an explicit-price line.
    pub name: String,
    pub world: u32,
    pub team: String,
    pub our_as: u32,
    pub their_as: u32,
    /// Price in millionths of a dollar per Mb.
    pub price_micros: u64,
}

/// One row of the README's file table.
#[derive(Clone, Debug)]
struct Row {
    world: u32,
    team: String,
    as_id: u32,
    name: String,
    kind: String,
    price: String,
}

fn readme_rows(readme: &str) -> Vec<Row> {
    readme
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
            if cells.len() < 9 {
                return None;
            }
            let file = cells[4].trim_matches('`');
            let name = file.rsplit('/').next()?.strip_suffix(".wasm")?;
            Some(Row {
                world: cells[0].parse().ok()?,
                team: cells[1].to_string(),
                as_id: cells[2].parse().ok()?,
                name: name.to_string(),
                kind: cells[5].to_string(),
                price: cells[6].to_string(),
            })
        })
        .collect()
}

/// "$0.85/Mb" -> 850_000 millionths of a dollar, exactly (no floats).
pub fn price_micros(cell: &str) -> Option<u64> {
    let num = cell.strip_prefix('$')?.strip_suffix("/Mb")?;
    let (whole, frac) = num.split_once('.').unwrap_or((num, ""));
    if whole.is_empty() || frac.len() > 6 || !whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let frac: u64 = format!("{frac:0<6}").parse().ok()?;
    whole.parse::<u64>().ok()?.checked_mul(1_000_000)?.checked_add(frac)
}

fn our_as(world: u32) -> u32 {
    OUR_AS.iter().find(|(w, _)| *w == world).map(|(_, a)| *a).unwrap()
}

/// Parse the list. `file_exists(world, name)` says whether
/// `submission/sell/w<world>/<name>.rs` is there.
///
/// Lines (anything after `#` is a comment):
/// - `<sell file name>`: a `_transit` file from submission/sell, at its
///   README price;
/// - `transit w<N> AS<n> $<price>/Mb`: a transit agreement in which AS n
///   buys from us that is not one of those files (e.g. an older file at a
///   lower price); AS n must have a row in the README for that world;
/// - `shared-seat-ok <name>`: see `shared_seat_error`.
pub fn parse(
    list: &str,
    readme: &str,
    file_exists: &dyn Fn(u32, &str) -> bool,
) -> Result<Vec<Entry>, String> {
    let rows = readme_rows(readme);
    if rows.is_empty() {
        return Err("submission/sell/README.md has no file table".into());
    }
    let mut entries: Vec<Entry> = Vec::new();
    let mut accepted: Vec<String> = Vec::new();
    for (i, raw) in list.lines().enumerate() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let at = |msg: String| format!("signed.txt line {}: {msg}", i + 1);
        let words: Vec<&str> = line.split_whitespace().collect();
        let entry = match words.as_slice() {
            ["shared-seat-ok", name] => {
                accepted.push(name.to_string());
                continue;
            }
            ["transit", world, asn, price] => {
                let world: u32 = world
                    .strip_prefix('w')
                    .and_then(|w| w.parse().ok())
                    .filter(|w| (1..=4).contains(w))
                    .ok_or_else(|| at(format!("world {world:?}: write w1 to w4")))?;
                let their_as: u32 = asn
                    .strip_prefix("AS")
                    .and_then(|a| a.parse().ok())
                    .ok_or_else(|| at(format!("{asn:?}: write the AS as AS25")))?;
                let row = rows
                    .iter()
                    .find(|r| r.world == world && r.as_id == their_as)
                    .ok_or_else(|| at(format!("World {world} AS{their_as} has no row in submission/sell/README.md")))?;
                let price_micros = price_micros(price)
                    .ok_or_else(|| at(format!("price {price:?}: write it as $0.50/Mb")))?;
                Entry {
                    name: format!("w{world}:AS{their_as}"),
                    world,
                    team: row.team.clone(),
                    our_as: our_as(world),
                    their_as,
                    price_micros,
                }
            }
            [name] => {
                let name = *name;
                let row = rows.iter().find(|r| r.name == name).ok_or_else(|| {
                    at(format!(
                        "{name} is not a file in submission/sell/README.md (write the name without .rs or .wasm, e.g. w2_network_transit)"
                    ))
                })?;
                if !file_exists(row.world, name) {
                    return Err(at(format!("submission/sell/w{}/{name}.rs does not exist", row.world)));
                }
                if !(row.kind == "transit" && name.ends_with("_transit")) {
                    return Err(at(format!(
                        "{name} is a {} file: only transit files change the switch, so do not list it",
                        row.kind
                    )));
                }
                Entry {
                    name: name.to_string(),
                    world: row.world,
                    team: row.team.clone(),
                    our_as: our_as(row.world),
                    their_as: row.as_id,
                    price_micros: price_micros(&row.price)
                        .ok_or_else(|| at(format!("{name}: cannot read price {:?}", row.price)))?,
                }
            }
            _ => {
                return Err(at(format!(
                    "expected a file name, `transit w<N> AS<n> $<price>/Mb` or `shared-seat-ok <name>`, got {line:?}"
                )));
            }
        };
        if entry.their_as == entry.our_as {
            return Err(at(format!("{}: AS{} is our own seat", entry.name, entry.their_as)));
        }
        if let Some(dup) = entries.iter().find(|e| e.world == entry.world && e.their_as == entry.their_as) {
            return Err(at(format!(
                "{} and {} are the same buyer (World {} AS{}); list one",
                dup.name, entry.name, entry.world, entry.their_as
            )));
        }
        entries.push(entry);
    }
    for name in &accepted {
        if !entries.iter().any(|e| &e.name == name && (e.world == 3 || e.world == 4)) {
            return Err(format!("signed.txt: shared-seat-ok {name}: not a listed World 3 or World 4 entry"));
        }
    }
    for e in &entries {
        if let Some(msg) = shared_seat_error(e, &entries, &rows) {
            if !accepted.contains(&e.name) {
                return Err(msg);
            }
        }
    }
    Ok(entries)
}

/// Our seat is AS13 in both World 3 and World 4, and the policy is never
/// told which world it is in (its input has no world id). An entry (13, n)
/// from one of those worlds therefore also fires in the other, for whichever
/// team sits at AS n there. That is harmless only if that team is listed as
/// a buyer too, at the same price; otherwise any agreement we hold with it
/// gets the full customer export set without paying for it.
fn shared_seat_error(e: &Entry, entries: &[Entry], rows: &[Row]) -> Option<String> {
    if !(e.world == 3 || e.world == 4) {
        return None;
    }
    let other = 7 - e.world;
    if let Some(o) = entries.iter().find(|o| o.world == other && o.their_as == e.their_as) {
        if o.price_micros == e.price_micros {
            return None;
        }
        // One table row per (AS13, n) serves both worlds.
        return Some(format!(
            "signed.txt: {} and {} share seat (AS13, AS{}) but have different prices",
            e.name, o.name, e.their_as
        ));
    }
    let team = rows
        .iter()
        .find(|r| r.world == other && r.as_id == e.their_as)
        .map(|r| r.team.as_str())
        .unwrap_or("an unknown team");
    Some(format!(
        "signed.txt: {} also fires in World {other}, where AS{} is {team}: our seat is AS13 in both worlds and the \
         policy cannot tell them apart. List that team's World {other} transit file too, or, if we hold no peer or \
         transit agreement with {team} in World {other} (or accept giving it transit unpaid), add the line \
         `shared-seat-ok {}`",
        e.name, e.their_as, e.name
    ))
}

/// The Rust expression `build.rs` writes for `policy_rules::SIGNED`.
/// A W3 and a W4 entry for the same AS number become one row.
pub fn render(entries: &[Entry]) -> String {
    let mut out = String::from("// Generated by build.rs from signed.txt and submission/sell/README.md.\n&[\n");
    let mut seen: Vec<(u32, u32)> = Vec::new();
    for e in entries {
        out += &format!("    // {}: World {}, {}\n", e.name, e.world, e.team.replace('\n', " "));
        if seen.contains(&(e.our_as, e.their_as)) {
            continue;
        }
        seen.push((e.our_as, e.their_as));
        out += &format!(
            "    Buyer {{ our_as: {}, their_as: {}, price_micros: {} }},\n",
            e.our_as, e.their_as, e.price_micros
        );
    }
    out += "]\n";
    out
}

/// Distinct (our AS, their AS) seats, i.e. the rows `render` writes.
pub fn seats(entries: &[Entry]) -> usize {
    let mut s: Vec<(u32, u32)> = entries.iter().map(|e| (e.our_as, e.their_as)).collect();
    s.sort();
    s.dedup();
    s.len()
}

/// Called by `build.rs` (this crate) and the simulator crate's `build.rs`
/// (for `a4_export_audit`): read the list and the README under `repo`,
/// write `signed.rs` into `out_dir`, or fail the build.
/// `A4_SIGNED_LIST` replaces the list path (tests build a second wasm with it).
pub fn generate(repo: &std::path::Path, out_dir: &std::path::Path) {
    let list_path = std::env::var_os("A4_SIGNED_LIST")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo.join("examples/a4_switch/signed.txt"));
    let readme_path = repo.join("submission/sell/README.md");
    println!("cargo:rerun-if-env-changed=A4_SIGNED_LIST");
    println!("cargo:rerun-if-changed={}", list_path.display());
    println!("cargo:rerun-if-changed={}", readme_path.display());
    let read = |p: &std::path::Path| {
        std::fs::read_to_string(p).unwrap_or_else(|e| panic!("signed list: read {}: {e}", p.display()))
    };
    let exists = |world: u32, name: &str| repo.join(format!("submission/sell/w{world}/{name}.rs")).is_file();
    let entries = parse(&read(&list_path), &read(&readme_path), &exists).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(out_dir.join("signed.rs"), render(&entries)).unwrap();
}
