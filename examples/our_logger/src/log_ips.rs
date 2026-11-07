//! Collector-only, lossless address dictionary. Network records retain full IPs.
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
    pub fn encode(&self, record: &Record, plain: &[u8]) -> Option<Vec<u8>> {
        use run3::Rows::*;
        match record {
            Record::Run3(report)
                if matches!(
                    report.rows,
                    Pairs(_)
                        | Destinations(_)
                        | SourcePorts(_)
                        | CameraCandidates(_)
                        | CameraSelection(_)
                        | CameraPins(_)
                ) => {}
            Record::Fine(fine_series::Report::CameraIp { .. }) => {}
            _ => return None,
        }
        let mut d = Preview {
            base: self,
            pending: BTreeMap::new(),
        };
        let mut b = plain.to_vec();
        match record {
            Record::Run3(report) => {
                use run3::Rows::*;
                if !matches!(
                    report.rows,
                    Pairs(_)
                        | Destinations(_)
                        | SourcePorts(_)
                        | CameraCandidates(_)
                        | CameraSelection(_)
                        | CameraPins(_)
                ) {
                    return None;
                }
                // Keep the original subtype, switch, cutoff and row count.
                let mut reader = Reader { b: &b, at: 5 };
                run3::read_var(&mut reader)?;
                let header_len = reader.at + 1;
                b.truncate(header_len);
                b[0] = RUN3_TAG;
                match &report.rows {
                    Pairs(rows) => {
                        for &(src, dst, class) in rows {
                            let (sm, s) = d.endpoint(src);
                            let (dm, t) = d.endpoint(dst);
                            b.push(class | sm << 2 | dm << 4);
                            b.extend(s);
                            b.extend(t);
                        }
                    }
                    Destinations(rows) => {
                        for &(ip, pkts, bytes) in rows {
                            d.put_ip(&mut b, ip);
                            run3::var(&mut b, pkts);
                            run3::var(&mut b, bytes);
                        }
                    }
                    SourcePorts(rows) => {
                        for &(ip, port) in rows {
                            d.put_ip(&mut b, ip);
                            b.extend(port.to_le_bytes());
                        }
                    }
                    CameraCandidates(rows) | CameraSelection(rows) => {
                        for &(ip, score) in rows {
                            d.put_ip(&mut b, ip);
                            run3::var(&mut b, score);
                        }
                    }
                    CameraPins(rows) => {
                        for &(port, ip) in rows {
                            b.extend(port.to_le_bytes());
                            b.push(u8::from(ip.is_some()));
                            if let Some(ip) = ip {
                                d.put_ip(&mut b, ip);
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Record::Fine(fine_series::Report::CameraIp { ip, .. }) => {
                let suffix = b.split_off(7);
                b.truncate(3);
                b[0] = FINE_TAG;
                d.put_ip(&mut b, *ip);
                b.extend(suffix);
            }
            _ => return None,
        }
        Some(b)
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

// Encoding must not clone the 512-entry dictionary on every log attempt: that
// exhausts WASM fuel when a callback handles a batch. Only newly proposed IDs
// need temporary storage; successful writes commit through Dictionary::wrote.
struct Preview<'a> {
    base: &'a Dictionary,
    pending: BTreeMap<u32, u16>,
}
impl Preview<'_> {
    fn endpoint(&mut self, ip: u32) -> (u8, Vec<u8>) {
        if let Some(&id) = self.base.ids.get(&ip).or_else(|| self.pending.get(&ip)) {
            return if id < 256 {
                (0, vec![id as u8])
            } else {
                (1, id.to_le_bytes().to_vec())
            };
        }
        let host = CustomerHost::from_ip(ip, &self.base.customers);
        let encoded = if host.ip(&self.base.customers) == Some(ip) {
            (2, vec![host.customer, host.host])
        } else {
            (3, ip.to_le_bytes().to_vec())
        };
        let next = self.base.ips.len() + self.pending.len();
        if next < LIMIT {
            self.pending.insert(ip, next as u16);
        }
        encoded
    }
    fn put_ip(&mut self, b: &mut Vec<u8>, ip: u32) {
        let (mode, bytes) = self.endpoint(ip);
        b.push(mode);
        b.extend(bytes);
    }
}

#[cfg(all(test, feature = "run3"))]
mod tests {
    use super::*;
    use crate::{LOG_LIMIT_BYTES, LOGGER, OurLogger, written::Written};
    use switch_program_sdk::Action;
    fn report(rows: run3::Rows) -> Record {
        Record::Run3(run3::Report {
            switch: 6,
            tick: 170,
            offset_ns: 2_000_000,
            rows,
        })
    }
    fn emit(w: &mut Written, r: &Record, log: &mut Vec<u8>) {
        log.extend(w.encode(r));
        w.wrote(r);
    }
    #[test]
    fn shared_dictionary_roundtrips_every_address_record_and_preserves_network_format() {
        use run3::Rows::*;
        let records = vec![
            Record::Customers(vec![(0x0a010200, 24), (0xffffffff, 32), (0x0b000000, 16)]),
            report(Pairs(vec![
                (0x0a010203, 0xffffffff, 2),
                (0, 0x0b000001, 1),
                (0x0a010203, 0xffffffff, 3),
            ])),
            report(Destinations(vec![(0x0a010203, 500, 999999), (0, 0, 0)])),
            report(SourcePorts(vec![(0x0b000001, 100)])),
            report(CameraCandidates(vec![(0xffffffff, 20)])),
            report(CameraSelection(vec![(0xffffffff, 20)])),
            report(CameraPins(vec![(101, Some(0xffffffff)), (102, None)])),
            Record::Fine(fine_series::Report::CameraIp {
                switch: 7,
                ip: 0xffffffff,
                flags: 0,
                emitted: vec![Some(255); 100],
                host_offered: vec![None; 100],
            }),
            Record::Fine(fine_series::Report::CameraIp {
                switch: 6,
                ip: 0xffffffff,
                flags: 1,
                emitted: vec![None; 100],
                host_offered: vec![None; 100],
            }),
        ];
        let mut w = Written::default();
        let mut log = vec![];
        for r in &records {
            emit(&mut w, r, &mut log);
            assert_eq!(Record::decode(&r.encode()), vec![r.clone()]);
        }
        assert_eq!(
            Record::decode_with_consumed(&log),
            (records.clone(), log.len())
        );
        assert!(log.len() < records.iter().map(|r| r.encode().len()).sum::<usize>());
    }
    #[test]
    fn boundary_ids_and_saturation_never_alias_or_evict_addresses() {
        let mut d = Dictionary::default();
        for ip in 0..512 {
            d.learn(ip);
        }
        let mut preview = Preview {
            base: &d,
            pending: BTreeMap::new(),
        };
        assert_eq!(preview.endpoint(255), (0, vec![255]));
        assert_eq!(preview.endpoint(256), (1, vec![0, 1]));
        assert_eq!(preview.endpoint(511), (1, vec![255, 1]));
        assert_eq!(preview.endpoint(512), (3, 512u32.to_le_bytes().to_vec()));
        assert_eq!(d.ips.len(), 512);
        assert_eq!(preview.endpoint(0), (0, vec![0]));
        let mut w = Written::default();
        let mut log = vec![];
        let mut expected = vec![];
        for chunk in (0..600u32).collect::<Vec<_>>().chunks(100) {
            let r = report(run3::Rows::Destinations(
                chunk.iter().map(|ip| (*ip, 1, 99)).collect(),
            ));
            emit(&mut w, &r, &mut log);
            expected.push(r);
        }
        let r = report(run3::Rows::Pairs(vec![
            (255, 256, 1),
            (511, 512, 2),
            (599, 0, 3),
        ]));
        emit(&mut w, &r, &mut log);
        expected.push(r);
        assert_eq!(Record::decode_with_consumed(&log), (expected, log.len()));
    }
    #[test]
    fn malformed_or_truncated_references_do_not_decode_as_other_ips() {
        let first = report(run3::Rows::Pairs(vec![(12, 34, 1)]));
        let mut w = Written::default();
        let mut prefix = vec![];
        emit(&mut w, &first, &mut prefix);
        let packed = w.encode(&first);
        assert_eq!(packed[0], RUN3_TAG);
        assert!(
            Record::decode(&packed).is_empty(),
            "references require the defining log prefix"
        );
        for cut in 0..packed.len() {
            let mut log = prefix.clone();
            log.extend(&packed[..cut]);
            assert_eq!(
                Record::decode_with_consumed(&log),
                (vec![first.clone()], prefix.len())
            );
        }
        let mut bad = packed.clone();
        let body = bad.len() - 3;
        bad[body] |= 0x80;
        let mut log = prefix.clone();
        log.extend(bad);
        assert_eq!(Record::decode_with_consumed(&log).1, prefix.len());
        let mut bad = packed;
        let last = bad.len() - 1;
        bad[last] = 250;
        let mut log = prefix.clone();
        log.extend(bad);
        assert_eq!(Record::decode_with_consumed(&log).1, prefix.len());
    }
    #[test]
    fn failed_log_write_cannot_define_dictionary_ids() {
        let mut me = OurLogger::new(LOGGER, vec![], &[]).0;
        let first = report(run3::Rows::Pairs(vec![(123, 456, 1)]));
        let second = report(run3::Rows::Pairs(vec![(123, 789, 2)]));
        me.logged = LOG_LIMIT_BYTES;
        let mut out = vec![];
        assert!(run3::log(&mut me, &first, &mut out));
        assert!(out.is_empty());
        me.logged = 0;
        run3::log(&mut me, &second, &mut out);
        let bytes: Vec<_> = out
            .into_iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => bytes,
                _ => vec![],
            })
            .collect();
        assert_eq!(bytes, Written::default().encode(&second));
        assert_eq!(Record::decode(&bytes), vec![second]);
    }
    #[test]
    fn pair_allowance_counts_encoded_bytes_and_stays_within_four_kib() {
        let mut me = OurLogger::new(LOGGER, vec![], &[]).0;
        let mut out = vec![];
        let r = report(run3::Rows::Pairs(vec![(123, 456, 1); 40]));
        for _ in 0..100 {
            run3::log(&mut me, &r, &mut out);
        }
        // Early/general traffic cannot consume the late UDP floor.
        let general_bytes:usize=out.iter().filter_map(|a|if let Action::LogWrite{bytes}=a{Some(bytes.len())}else{None}).sum();
        assert!(general_bytes<=3584 && general_bytes>3500);
        let late=report(run3::Rows::Pairs((0..32).map(|i|(0xf0000000+i,0xe0000000,2)).collect()));
        run3::log(&mut me,&late,&mut out);
        let bytes: Vec<_> = out
            .into_iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => bytes,
                _ => vec![],
            })
            .collect();
        assert!(bytes.len() <= 4096 && bytes.len() > general_bytes + 200);
        let (rows, used) = Record::decode_with_consumed(&bytes);
        assert_eq!(used, bytes.len());
        assert!(
            rows.len() * 40 > 1000,
            "dictionary rows really use the new byte allowance"
        );
    }
    #[test]
    fn quota_rejected_pair_cannot_define_ids_used_by_later_destination() {
        let mut me = OurLogger::new(LOGGER, vec![], &[]).0;
        let mut out = vec![];
        let fill = report(run3::Rows::Pairs(vec![(123, 456, 1); 40]));
        for _ in 0..100 {
            run3::log(&mut me, &fill, &mut out);
        }
        let rejected = report(run3::Rows::Pairs(vec![(0xfedcba98, 0xabcdef01, 1); 40]));
        let before = out.len();
        run3::log(&mut me, &rejected, &mut out);
        assert_eq!(
            out.len(),
            before,
            "must actually exercise a quota rejection"
        );
        let accepted = report(run3::Rows::Destinations(vec![
            (0xfedcba98, 17, 2176),
            (0xabcdef01, 3, 384),
        ]));
        run3::log(&mut me, &accepted, &mut out);
        let mut cache=std::mem::take(&mut me.run3.as_mut().unwrap().summaries);
        cache.freeze(385);
        cache.prepare(128);
        for r in cache.pending {assert!(me.write(&r,&mut out)>0);}
        let bytes: Vec<_> = out
            .into_iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => bytes,
                _ => vec![],
            })
            .collect();
        let (decoded, used) = Record::decode_with_consumed(&bytes);
        assert_eq!(used, bytes.len());
        let mut expected=accepted.clone();
        if let Record::Run3(run3::Report{rows:run3::Rows::Destinations(v),..})=&mut expected {v.sort_by_key(|x|x.0);}
        assert_eq!(decoded.last(), Some(&expected));
        assert!(!decoded.contains(&rejected));
    }
}
