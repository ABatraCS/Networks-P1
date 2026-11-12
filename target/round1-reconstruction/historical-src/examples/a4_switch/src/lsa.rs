//! Copied from our A2 PR #12 reference. A4 uses empty prefix lists;
//! the platform supplies prefixes and inter-AS routes.
//! The advertisement wire format. Opaque bytes the simulator carries
//! unchanged, so it is hand-rolled little-endian:
//!
//! ```text
//! byte  0        version = 3
//! bytes 1..5     origin switch id      (u32 le)
//! bytes 5..9     sequence number       (u32 le)
//! byte  9        neighbour count
//! bytes 10..     neighbour switch ids  (u32 le each)
//! byte  X        prefix count
//! bytes X+1..    prefixes              (u32 le addr, u8 len each)
//! ```

/// Version 2 was the distance-vector prefix advertisement; version 3
/// describes links instead of routes.
pub(crate) const LSA_VERSION: u8 = 3;

/// One switch's advertisement: who it can reach directly, and which
/// customer prefixes hang off it.
#[derive(Debug, PartialEq)]
pub(crate) struct Lsa {
    pub(crate) seq: u32,
    pub(crate) neighbours: Vec<u32>,
    pub(crate) prefixes: Vec<(u32, u8)>,
}

/// Each list is cut at 255 entries, the most its one-byte count can say.
pub(crate) fn encode(origin: u32, lsa: &Lsa) -> Vec<u8> {
    let n = lsa.neighbours.len().min(255);
    let p = lsa.prefixes.len().min(255);
    let mut b = Vec::with_capacity(11 + 4 * n + 5 * p);
    b.push(LSA_VERSION);
    b.extend_from_slice(&origin.to_le_bytes());
    b.extend_from_slice(&lsa.seq.to_le_bytes());
    b.push(n as u8);
    for id in &lsa.neighbours[..n] {
        b.extend_from_slice(&id.to_le_bytes());
    }
    b.push(p as u8);
    for (addr, len) in &lsa.prefixes[..p] {
        b.extend_from_slice(&addr.to_le_bytes());
        b.push(*len);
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

    if *b.first()? != LSA_VERSION {
        return None;
    }
    let origin = u32_at(1)?;
    let seq = u32_at(5)?;
    let n = *b.get(9)? as usize;
    let neighbours = (0..n).map(|i| u32_at(10 + 4 * i)).collect::<Option<Vec<_>>>()?;

    let at = 10 + 4 * n;
    let p = *b.get(at)? as usize;
    let mut prefixes = Vec::with_capacity(p);
    for i in 0..p {
        let o = at + 1 + 5 * i;
        let (addr, len) = (u32_at(o)?, *b.get(o + 4)?);
        if addr != 0 && (1..=32).contains(&len) {
            prefixes.push((addr, len));
        }
    }
    Some((origin, Lsa { seq, neighbours, prefixes }))
}
