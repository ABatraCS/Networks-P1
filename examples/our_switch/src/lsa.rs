//! The advertisement wire format. Opaque bytes the simulator carries
//! unchanged, so it is hand-rolled little-endian:
//!
//! ```text
//! byte  0        version = 4
//! bytes 1..5     origin switch id      (u32 le)
//! bytes 5..9     sequence number       (u32 le)
//! byte  9        neighbour count
//! bytes 10..     neighbours            (u32 le id, u16 le capacity in Mbit/s each)
//! byte  X        prefix count
//! bytes X+1..    prefixes              (u32 le addr, u8 len each)
//! byte  Y        row count             (this switch's own customers)
//! bytes Y+1..    rows                  (u8 slot, u32 le dest prefix, u8 gen_tagged,
//!                                       u8 gen_advertised, u8 path length,
//!                                       u32 le switch id per path hop)
//! byte  Z        placed count
//! bytes Z+1..    placed                (u32 le owner, u8 slot, u8 gen each)
//! ```
//!
//! A row is the owner's word on one customer's path (PLAN_TE.md T4c, C21):
//! dest prefix 0 means not learned yet, path length 0 means no path. A
//! placed triple says this switch's entries for that path generation have
//! landed, which is the acknowledgement the owner waits for before tagging.

/// Version 3 had bare neighbour ids and no rows; version 4 adds link
/// capacities and the traffic-engineering rows and acknowledgements.
pub(crate) const LSA_VERSION: u8 = 4;

/// One switch's advertisement: who it can reach directly and at what
/// capacity, which customer prefixes hang off it, where its own customers'
/// traffic is placed, and which placements through it have landed.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Lsa {
    pub(crate) seq: u32,
    /// (neighbour id, link capacity in Mbit/s).
    pub(crate) neighbours: Vec<(u32, u16)>,
    pub(crate) prefixes: Vec<(u32, u8)>,
    pub(crate) rows: Vec<Row>,
    /// (owner switch, slot, generation) whose entries have landed here.
    pub(crate) placed: Vec<(u32, u8, u8)>,
}

/// One of the origin's own customers, by its slot (contract index + 1).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Row {
    pub(crate) slot: u8,
    /// The /24 its traffic goes to; 0 while unknown.
    pub(crate) dest: u32,
    /// The generation the owner's data plane tags with; 0 = untagged.
    pub(crate) gen_tagged: u8,
    /// The generation `path` belongs to; 0 = no path yet.
    pub(crate) gen_advertised: u8,
    /// Switch ids, owner first, destination's switch last.
    pub(crate) path: Vec<u32>,
}

impl Lsa {
    /// The neighbour ids alone, in advertised order.
    pub(crate) fn neighbour_ids(&self) -> Vec<u32> {
        self.neighbours.iter().map(|&(id, _)| id).collect()
    }
}

/// Each list is cut at 255 entries, the most its one-byte count can say.
pub(crate) fn encode(origin: u32, lsa: &Lsa) -> Vec<u8> {
    let n = lsa.neighbours.len().min(255);
    let p = lsa.prefixes.len().min(255);
    let r = lsa.rows.len().min(255);
    let k = lsa.placed.len().min(255);
    let mut b = Vec::with_capacity(13 + 6 * n + 5 * p + 6 * k);
    b.push(LSA_VERSION);
    b.extend_from_slice(&origin.to_le_bytes());
    b.extend_from_slice(&lsa.seq.to_le_bytes());
    b.push(n as u8);
    for (id, mbps) in &lsa.neighbours[..n] {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&mbps.to_le_bytes());
    }
    b.push(p as u8);
    for (addr, len) in &lsa.prefixes[..p] {
        b.extend_from_slice(&addr.to_le_bytes());
        b.push(*len);
    }
    b.push(r as u8);
    for row in &lsa.rows[..r] {
        let hops = row.path.len().min(255);
        b.push(row.slot);
        b.extend_from_slice(&row.dest.to_le_bytes());
        b.extend_from_slice(&[row.gen_tagged, row.gen_advertised, hops as u8]);
        for id in &row.path[..hops] {
            b.extend_from_slice(&id.to_le_bytes());
        }
    }
    b.push(k as u8);
    for (owner, slot, generation) in &lsa.placed[..k] {
        b.extend_from_slice(&owner.to_le_bytes());
        b.extend_from_slice(&[*slot, *generation]);
    }
    b
}

/// Parse an advertisement into its origin and contents. Every read is
/// length-checked: a panic in here kills the program for the rest of the
/// run.
///
/// Unusable prefixes are dropped, not trusted. A zero-length prefix would
/// install a route matching every address, and a zero address collides with
/// the entry id that reads as a table miss.
pub(crate) fn decode(b: &[u8]) -> Option<(u32, Lsa)> {
    let u32_at = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
    let u16_at = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?));

    if *b.first()? != LSA_VERSION {
        return None;
    }
    let origin = u32_at(1)?;
    let seq = u32_at(5)?;
    let n = *b.get(9)? as usize;
    let neighbours = (0..n).map(|i| Some((u32_at(10 + 6 * i)?, u16_at(14 + 6 * i)?))).collect::<Option<Vec<_>>>()?;

    let mut at = 10 + 6 * n;
    let p = *b.get(at)? as usize;
    let mut prefixes = Vec::with_capacity(p);
    for i in 0..p {
        let o = at + 1 + 5 * i;
        let (addr, len) = (u32_at(o)?, *b.get(o + 4)?);
        if addr != 0 && (1..=32).contains(&len) {
            prefixes.push((addr, len));
        }
    }

    at += 1 + 5 * p;
    let r = *b.get(at)? as usize;
    at += 1;
    let mut rows = Vec::with_capacity(r);
    for _ in 0..r {
        let hops = *b.get(at + 7)? as usize;
        let path = (0..hops).map(|j| u32_at(at + 8 + 4 * j)).collect::<Option<Vec<_>>>()?;
        rows.push(Row {
            slot: *b.get(at)?,
            dest: u32_at(at + 1)?,
            gen_tagged: *b.get(at + 5)?,
            gen_advertised: *b.get(at + 6)?,
            path,
        });
        at += 8 + 4 * hops;
    }

    let k = *b.get(at)? as usize;
    let placed = (0..k)
        .map(|i| {
            let o = at + 1 + 6 * i;
            Some((u32_at(o)?, *b.get(o + 4)?, *b.get(o + 5)?))
        })
        .collect::<Option<Vec<_>>>()?;
    Some((origin, Lsa { seq, neighbours, prefixes, rows, placed }))
}
