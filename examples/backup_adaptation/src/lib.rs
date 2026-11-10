//! Continuous TCP sender tracking changing delivered throughput across S12-S13.
use std::collections::BTreeMap;
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
pub const N: usize = 36;
pub const PROFILE: usize = 32 + N * 32;
pub const HALF: usize = PROFILE / 2;
pub const FRAME: usize = HALF + 8;
pub const MAX: usize = 4;
/// Shared capacity fraction for local report filtering and the paired peak test.
pub const PEAK_CAPACITY_FRACTION: f64 = 0.9;
pub const MAX_PATH_LOAD: f64 = 0.7;
pub const MAX_AVERAGE_FRACTION: f64 = 0.5;
pub const MIN_ACTIVE_INTERVALS: usize = 8;
#[derive(Clone, Debug)]
pub struct Profile {
    pub side: u8,
    pub slot: u8,
    pub src: u32,
    pub dst: u32,
    pub host: u16,
    pub link: u16,
    pub host_cap: u64,
    pub link_cap: u64,
    // Actual cutoff ms, TCP pair bytes, host RX/TX, link RX/TX, cumulative host/link drops.
    pub rows: [[u32; 8]; N],
}
impl Profile {
    pub fn encode(&self) -> Vec<Vec<u8>> {
        let mut b = Vec::new();
        b.extend(self.src.to_le_bytes());
        b.extend(self.dst.to_le_bytes());
        b.extend(self.host.to_le_bytes());
        b.extend(self.link.to_le_bytes());
        b.extend(self.host_cap.to_le_bytes());
        b.extend(self.link_cap.to_le_bytes());
        b.extend([0; 4]);
        for r in self.rows {
            for v in r {
                b.extend(v.to_le_bytes());
            }
        }
        b.chunks_exact(HALF)
            .enumerate()
            .map(|(part, c)| {
                let mut frame = b"BAC1".to_vec();
                frame.extend([self.side, self.slot, part as u8, 0]);
                frame.extend(c);
                frame
            })
            .collect()
    }
    pub fn parse(side: u8, slot: u8, b: &[u8]) -> Option<Self> {
        if b.len() != PROFILE || b[28..32] != [0; 4] {
            return None;
        }
        let u32at = |i| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let p = Self {
            side,
            slot,
            src: u32at(0),
            dst: u32at(4),
            host: u16::from_le_bytes(b[8..10].try_into().unwrap()),
            link: u16::from_le_bytes(b[10..12].try_into().unwrap()),
            host_cap: u64::from_le_bytes(b[12..20].try_into().unwrap()),
            link_cap: u64::from_le_bytes(b[20..28].try_into().unwrap()),
            rows: std::array::from_fn(|i| std::array::from_fn(|j| u32at(32 + i * 32 + j * 4))),
        };
        if p.host != 100 + slot as u16
            || p.link >= 100
            || p.src == p.dst
            || [p.host_cap, p.link_cap]
                .iter()
                .any(|c| *c == 0 || *c > 1_000_000_000)
        {
            return None;
        }
        for (i, r) in p.rows.iter().enumerate() {
            if r[0].abs_diff((i as u32 + 1) * 1000) > 250 {
                return None;
            }
            if i > 0 && (r[0] <= p.rows[i - 1][0] || (1..8).any(|j| r[j] < p.rows[i - 1][j])) {
                return None;
            }
        }
        Some(p)
    }
    pub fn rates(&self, i: usize) -> [f64; 5] {
        let dt = (self.rows[i + 1][0] - self.rows[i][0]) as f64 / 1000.;
        std::array::from_fn(|j| (self.rows[i + 1][j + 1] - self.rows[i][j + 1]) as f64 * 8. / dt)
    }
    pub fn no_drops(&self, i: usize) -> bool {
        (6..8).all(|j| self.rows[i + 1][j] == self.rows[i][j])
    }
    pub fn has_spare_capacity(&self, i: usize) -> bool {
        let rates = self.rates(i);
        rates[1..3]
            .iter()
            .all(|r| *r <= MAX_PATH_LOAD * self.host_cap as f64)
            && rates[3..5]
                .iter()
                .all(|r| *r <= MAX_PATH_LOAD * self.link_cap as f64)
    }
    pub fn peak(&self) -> f64 {
        (0..N - 2)
            .map(|i| {
                (self.rows[i + 2][1] - self.rows[i][1]) as f64 * 8000.
                    / (self.rows[i + 2][0] - self.rows[i][0]) as f64
            })
            .fold(0., f64::max)
    }
}
pub fn invalid(side: u8) -> Vec<u8> {
    let mut b = vec![0; FRAME];
    b[..4].copy_from_slice(b"BAC1");
    b[4] = side;
    b[7] = 1;
    b
}
pub fn profiles(log: &[u8]) -> Option<Vec<Profile>> {
    if log.is_empty() || log.len() % FRAME != 0 || log.len() > 24576 {
        return None;
    }
    let mut parts = BTreeMap::new();
    for b in log.chunks_exact(FRAME) {
        if &b[..4] != b"BAC1" || ![12, 13].contains(&b[4]) || b[5] >= 64 || b[6] > 1 || b[7] != 0 {
            return None;
        }
        if let Some(old) = parts.insert((b[4], b[5], b[6]), &b[8..]) {
            if old != &b[8..] {
                return None;
            }
        }
    }
    let mut result = Vec::new();
    for (&(side, slot, part), a) in &parts {
        if part != 0 {
            continue;
        }
        let Some(b) = parts.get(&(side, slot, 1)) else {
            continue;
        };
        let bytes = [*a, *b].concat();
        result.push(Profile::parse(side, slot, &bytes)?);
    }
    for side in [12, 13] {
        if result.iter().filter(|p| p.side == side).count() > MAX {
            return None;
        }
    }
    Some(result)
}

#[derive(Debug)]
pub struct Evidence {
    pub sent: Vec<f64>,
    pub offered: Vec<f64>,
    pub rises: usize,
    pub falls: usize,
    pub tracking: usize,
    pub deficit: f64,
    pub matched: bool,
}
pub fn compare(a: &Profile, b: &Profile) -> Option<Evidence> {
    if a.side != 12 || b.side != 13 || (a.src,a.dst)!=(b.src,b.dst)
        || a.rows.iter().zip(&b.rows).any(|(x,y)|x[0].abs_diff(y[0])>100) {
        return None;
    }
    // Eight disjoint four-second windows, [1,5), ... [29,33).
    let rates = |p: &Profile| -> Vec<f64> {
        (0..8).map(|k| {
            let lo=p.rows[k*4];let hi=p.rows[k*4+4];
            (hi[1]-lo[1]) as f64*1000. / (hi[0]-lo[0]) as f64
        }).collect()
    };
    let sent=rates(a);let offered=rates(b);
    let peak=sent.iter().copied().fold(0.,f64::max);
    let continuous=peak>0. && sent.iter().all(|v|*v>=0.2*peak);
    let tracking=sent.iter().zip(&offered).filter(|(s,d)|**d>0. && **s>=0.8* **d && **s<=1.4* **d).count();
    let (mut rises,mut falls)=(0,0);
    for i in 1..8 {
        if sent[i]>=1.2*sent[i-1] && offered[i]>=1.2*offered[i-1] {rises+=1;}
        if sent[i]<=0.8*sent[i-1] && offered[i]<=0.8*offered[i-1] {falls+=1;}
    }
    let total=sent.iter().sum::<f64>();
    let deficit=if total>0. {(total-offered.iter().sum::<f64>())/total} else {0.};
    let cap=a.host_cap.min(a.link_cap).min(b.host_cap).min(b.link_cap) as f64;
    let matched=continuous && peak*8.>=0.7*cap && tracking>=6 && rises>=2 && falls>=2 && deficit>=-0.05 && deficit<=0.3;
    Some(Evidence{sent,offered,rises,falls,tracking,deficit,matched})
}
pub fn detect(log: &[u8]) -> bool {
    let Some(p)=profiles(log) else {return false;};
    p.iter().filter(|a|a.side==12).any(|a|p.iter().filter(|b|b.side==13)
        .any(|b|compare(a,b).is_some_and(|e|e.matched)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(side:u8,rates:&[u32;8])->Profile {
        let mut p=Profile{side,slot:0,src:1,dst:2,host:100,link:0,
            host_cap:10_000_000,link_cap:10_000_000,rows:[[0;8];N]};
        let mut sum=0;
        for i in 0..N {
            if i>0 {sum+=rates[((i-1)/4).min(7)];}
            p.rows[i][0]=(i as u32+1)*1000;p.rows[i][1]=sum;
        }
        p
    }
    fn check(s:[u32;8],d:[u32;8])->bool {
        let a=profile(12,&s);let b=profile(13,&d);
        detect(&[a.encode().concat(),b.encode().concat()].concat())
    }
    #[test]
    fn adaptation_and_alternatives() {
        let s=[900_000,500_000,900_000,500_000,900_000,500_000,900_000,500_000];
        let d=s.map(|x|x*9/10);
        assert!(check(s,d));
        assert!(!check([900_000;8],d)); // Nonresponsive sender.
        assert!(!check([500_000;8],[450_000;8])); // Steady lossy flow.
        assert!(check(s,s)); // Lossless tracking qualifies; demand-driven changes can mimic it.
        assert!(!check([900_000,0,900_000,0,900_000,0,900_000,0],d));
        assert!(!check(s,[450_000,810_000,450_000,810_000,450_000,810_000,450_000,810_000]));
    }
    #[test]
    fn identity_and_integrity() {
        let a=profile(12,&[900_000,500_000,900_000,500_000,900_000,500_000,900_000,500_000]);
        let mut b=profile(13,&[810_000,450_000,810_000,450_000,810_000,450_000,810_000,450_000]);
        let log=[a.encode().concat(),b.encode().concat()].concat();
        assert!(detect(&log));assert!(!detect(&log[..log.len()-1]));
        b.src=3;assert!(!detect(&[a.encode().concat(),b.encode().concat()].concat()));
        assert!(!detect(&invalid(12)));
    }
}
