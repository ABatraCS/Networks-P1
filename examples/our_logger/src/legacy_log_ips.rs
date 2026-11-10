//! Read-only compatibility for historical tag52/53 mode-based logs.
//! IDs are assigned in first-written order, never on an attempted/skipped write.
use super::{CustomerHost, Reader, Record, fine_series, run3};
use std::collections::BTreeMap;

pub const LIMIT: usize = 512;
pub const RUN3_TAG: u8 = 52;
pub const FINE_TAG: u8 = 53;
#[derive(Clone, Default)]
pub(crate) struct Dictionary {
    ips: Vec<u32>,
    ids: BTreeMap<u32, u16>,
    customers: Vec<(u32, u8)>,
}
impl Dictionary {
    fn learn(&mut self, ip: u32) {
        if self.ips.len() < LIMIT && !self.ids.contains_key(&ip) {
            self.ids.insert(ip, self.ips.len() as u16);
            self.ips.push(ip);
        }
    }
    fn read_ip(&mut self, mode: u8, r: &mut Reader<'_>) -> Option<u32> {
        let ip = match mode {
            0 => *self.ips.get(r.u8()? as usize)?,
            1 => {
                let id = r.u16()? as usize;
                if id < 256 {
                    return None;
                }
                *self.ips.get(id)?
            }
            2 => CustomerHost {
                customer: r.u8()?,
                host: r.u8()?,
            }
            .ip(&self.customers)?,
            3 => r.u32()?,
            _ => return None,
        };
        self.learn(ip);
        Some(ip)
    }
    fn single(&mut self, r: &mut Reader<'_>) -> Option<u32> {
        let mode = r.u8()?;
        self.read_ip(mode, r)
    }
    pub fn wrote(&mut self, record: &Record) {
        use run3::Rows::*;
        match record {
            Record::Customers(c) => self.customers = c.clone(),
            Record::Run3(report) => match &report.rows {
                Pairs(rows) => {
                    for &(s, d, _) in rows {
                        self.learn(s);
                        self.learn(d);
                    }
                }
                Destinations(rows) => {
                    for &(ip, _, _) in rows {
                        self.learn(ip);
                    }
                }
                SourcePorts(rows) => {
                    for &(ip, _) in rows {
                        self.learn(ip);
                    }
                }
                CameraCandidates(rows) | CameraSelection(rows) => {
                    for &(ip, _) in rows {
                        self.learn(ip);
                    }
                }
                CameraPins(rows) => {
                    for &(_, ip) in rows {
                        if let Some(ip) = ip {
                            self.learn(ip);
                        }
                    }
                }
                _ => {}
            },
            Record::Fine(fine_series::Report::CameraIp { ip, .. }) => self.learn(*ip),
            _ => {}
        }
    }
    pub fn read(&self, tag: u8, r: &mut Reader<'_>) -> Option<Record> {
        let mut d = self.clone();
        // Reconstruct a canonical full-IP record, then use its existing strict reader.
        let subtype = r.u8()?;
        let switch = r.u8()?;
        let mut b = vec![
            if tag == RUN3_TAG {
                run3::TAG
            } else {
                fine_series::TAG
            },
            subtype,
            switch,
        ];
        if tag == RUN3_TAG {
            b.extend(r.u16()?.to_le_bytes());
            run3::var(&mut b, run3::read_var(r)?);
            let n = r.u8()?;
            b.push(n);
            if ![0, 1, 6, 7, 10, 14].contains(&subtype) {
                return None;
            }
            for _ in 0..n {
                match subtype {
                    0 => {
                        let flags = r.u8()?;
                        if flags & 0xc0 != 0 {
                            return None;
                        }
                        let src = d.read_ip((flags >> 2) & 3, r)?;
                        let dst = d.read_ip((flags >> 4) & 3, r)?;
                        b.extend(src.to_le_bytes());
                        b.extend(dst.to_le_bytes());
                        b.push(flags & 3);
                    }
                    1 | 6 | 7 | 10 => {
                        b.extend(d.single(r)?.to_le_bytes());
                        if subtype == 10 {
                            b.extend(r.u16()?.to_le_bytes());
                        } else {
                            run3::var(&mut b, run3::read_var(r)?);
                            if subtype == 1 {
                                run3::var(&mut b, run3::read_var(r)?);
                            }
                        }
                    }
                    14 => {
                        b.extend(r.u16()?.to_le_bytes());
                        let present = r.u8()?;
                        b.push(present);
                        match present {
                            0 => {}
                            1 => b.extend(d.single(r)?.to_le_bytes()),
                            _ => return None,
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Some(Record::Run3(run3::Report::read(&mut Reader {
                b: &b,
                at: 1,
            })?))
        } else {
            if ![4, 5].contains(&subtype) {
                return None;
            }
            b.extend(d.single(r)?.to_le_bytes());
            b.push(r.u8()?);
            if subtype == 4 {
                for _ in 0..2 {
                    let n = r.u8()? as usize;
                    if n != 100 {
                        return None;
                    }
                    b.push(n as u8);
                    for _ in 0..n.div_ceil(8) + n {
                        b.push(r.u8()?);
                    }
                }
            }
            Some(Record::Fine(fine_series::Report::read(&mut Reader {
                b: &b,
                at: 1,
            })?))
        }
    }
}
