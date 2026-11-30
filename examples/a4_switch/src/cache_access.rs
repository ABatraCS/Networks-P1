//! Reads `cache_access.txt` (which shared-cache partners get our cache
//! traffic) and resolves each line to the seat pair (our AS, their AS) that
//! `cache_gate.rs` blocks. Used by `build.rs`, which writes the table, and by
//! the unit tests. Every mistake is a build error, never a silent no-op: an
//! unknown world or team, a word other than allow/block, two lines for one
//! partner, or a World 3/4 block that would also hit an allowed partner in
//! the other world (see `parse`).
#![allow(dead_code)]

/// Our seat in each world (fixed for the game, R2).
pub const OUR_AS: [(u32, u32); 4] = [(1, 5), (2, 29), (3, 13), (4, 13)];

/// Who our shared caches send to: (world, their AS, team name as the
/// website shows it). These are the joint-bid partners at the cache's IXP
/// (Round 4 replays: cache packets go only to these ASes' homes). Add a row
/// here when a new joint bid adds a partner; `cache_access.txt` then names it.
pub const PARTNERS: &[(u32, u32, &str)] = &[
    (1, 3, "123455"),
    (1, 6, "Bmobile"),
    (2, 26, "Rapid Otters"),
    (2, 3, "spatulameow"),
    (2, 31, "Burst Lanterns"),
    (2, 32, "bevo_baddies"),
    (3, 15, "jknetwork"),
    (3, 19, "spatulameow"),
    (4, 10, "Bmobile"),
];

/// One resolved line of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub world: u32,
    pub team: String,
    pub our_as: u32,
    pub their_as: u32,
    pub block: bool,
}

fn our_as(world: u32) -> u32 {
    OUR_AS.iter().find(|(w, _)| *w == world).map(|(_, a)| *a).unwrap()
}

/// Parse the file against a partner table (`PARTNERS` in the build).
///
/// A line is `w<N> <team name> allow|block`; anything after `#` is a
/// comment, and the team name is everything between the world and the last
/// word, so it may hold spaces. A partner with no line is allowed.
///
/// Our seat is AS13 in World 3 and World 4 and the switch is never told
/// which world it is in, so one W3 or W4 line applies to whichever AS has
/// that number in the other world too. That is harmless when that AS is
/// not a cache partner there (the cache never sends to it). It is a clash,
/// and fails the build, when that AS is a partner in both worlds and the
/// two worlds' decisions (listed or default allow) differ.
pub fn parse(text: &str, partners: &[(u32, u32, &str)]) -> Result<Vec<Line>, String> {
    let mut lines: Vec<Line> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let at = |msg: String| format!("cache_access.txt line {}: {msg}", i + 1);
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() < 3 {
            return Err(at(format!("expected `w<N> <team name> allow` or `... block`, got {line:?}")));
        }
        let world: u32 = words[0]
            .strip_prefix('w')
            .and_then(|w| w.parse().ok())
            .filter(|w| (1..=4).contains(w))
            .ok_or_else(|| at(format!("world {:?}: start the line with w1, w2, w3 or w4", words[0])))?;
        let block = match *words.last().unwrap() {
            "allow" => false,
            "block" => true,
            other => return Err(at(format!("{other:?}: the last word must be allow or block"))),
        };
        let team = words[1..words.len() - 1].join(" ");
        let their_as = partners
            .iter()
            .find(|(w, _, name)| *w == world && *name == team)
            .map(|(_, a, _)| *a)
            .ok_or_else(|| {
                let known: Vec<String> = partners
                    .iter()
                    .filter(|(w, _, _)| *w == world)
                    .map(|(_, a, name)| format!("{name} (AS{a})"))
                    .collect();
                at(format!(
                    "{team:?} is not a World {world} cache partner; partners there: {}. A new partner needs a row in \
                     PARTNERS (src/cache_access.rs)",
                    if known.is_empty() { "none".to_string() } else { known.join(", ") }
                ))
            })?;
        if let Some(dup) = lines.iter().find(|l| l.world == world && l.their_as == their_as) {
            return Err(at(format!("World {world} {team} is listed twice (also as {:?}); keep one line", dup.team)));
        }
        lines.push(Line { world, team, our_as: our_as(world), their_as, block });
    }
    for l in lines.iter().filter(|l| l.world == 3 || l.world == 4) {
        let other = 7 - l.world;
        let Some(&(_, _, name)) = partners.iter().find(|(w, a, _)| *w == other && *a == l.their_as) else {
            continue;
        };
        let other_block = lines.iter().find(|o| o.world == other && o.their_as == l.their_as).is_some_and(|o| o.block);
        if l.block && !other_block {
            return Err(format!(
                "cache_access.txt: w{} {} block also blocks World {other}'s {name} (AS{}), which is a cache partner \
                 there and allowed: our seat is AS13 in both worlds and the switch cannot tell them apart. Block both \
                 or neither",
                l.world, l.team, l.their_as
            ));
        }
    }
    Ok(lines)
}

/// The blocked seats, (our AS, their AS), sorted and without duplicates.
pub fn blocked(lines: &[Line]) -> Vec<(u32, u32)> {
    let mut v: Vec<(u32, u32)> = lines.iter().filter(|l| l.block).map(|l| (l.our_as, l.their_as)).collect();
    v.sort();
    v.dedup();
    v
}

/// The Rust expression `build.rs` writes for `cache_gate::BLOCKED`.
pub fn render(lines: &[Line]) -> String {
    let mut out = String::from("// Generated by build.rs from cache_access.txt.\n&[\n");
    for l in lines.iter().filter(|l| l.block) {
        out += &format!("    // World {} {} (AS{}): block\n", l.world, l.team, l.their_as);
    }
    for (us, them) in blocked(lines) {
        out += &format!("    ({us}, {them}),\n");
    }
    out += "]\n";
    out
}

/// Called by `build.rs`: read the file, write `cache_access.rs` into
/// `out_dir`, or fail the build. `A4_CACHE_ACCESS` names another file
/// instead (the actual-WASM test builds a second switch with it).
pub fn generate(crate_dir: &std::path::Path, out_dir: &std::path::Path) {
    let path = std::env::var_os("A4_CACHE_ACCESS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate_dir.join("cache_access.txt"));
    println!("cargo:rerun-if-env-changed=A4_CACHE_ACCESS");
    println!("cargo:rerun-if-changed={}", path.display());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cache access: read {}: {e}", path.display()));
    let lines = parse(&text, PARTNERS).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(out_dir.join("cache_access.rs"), render(&lines)).unwrap();
}
