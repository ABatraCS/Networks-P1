//! Collector-only exact-IP IDs. New traffic records contain no endpoint modes.
//! Definitions and their first referencing record are committed in one LogWrite.
use super::{Reader, Record, fine_series, run3};
use std::collections::BTreeMap;

pub const LIMIT: usize = 2048;
// Tag 54 explicitly carried each contiguous ID; retain its original decoder.
pub const LEGACY_DEFINITIONS_TAG: u8 = 54;
pub const DEFINITIONS_TAG: u8 = 57;
pub const RUN3_TAG: u8 = 55;
pub const FINE_TAG: u8 = 56;
#[derive(Clone, Default)]
pub(crate) struct Dictionary {
    ips: Vec<u32>,
    ids: BTreeMap<u32, u16>,
}
fn addresses(record: &Record) -> Option<Vec<u32>> {
    use run3::Rows::*;
    Some(match record {
        Record::Run3(r) => match &r.rows {
            Pairs(v) => v.iter().flat_map(|(s, d, _)| [*s, *d]).collect(),
            Destinations(v) => v.iter().map(|x| x.0).collect(),
            SourcePorts(v) => v.iter().map(|x| x.0).collect(),
            CameraCandidates(v) | CameraSelection(v) => v.iter().map(|x| x.0).collect(),
            CameraPins(v) => v.iter().filter_map(|x| x.1).collect(),
            _ => return None,
        },
        Record::Fine(
            fine_series::Report::CameraIp { ip, .. }
            | fine_series::Report::CameraIpWindow { ip, .. },
        ) => vec![*ip],
        _ => return None,
    })
}
impl Dictionary {
    fn additions(&self, record: &Record) -> Result<Option<Vec<u32>>, ()> {
        let Some(ips) = addresses(record) else {
            return Ok(None);
        };
        let mut added = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for ip in ips {
            if !self.ids.contains_key(&ip) && seen.insert(ip) {
                if self.ips.len() + added.len() == LIMIT {
                    return Err(());
                }
                added.push(ip);
            }
        }
        Ok(Some(added))
    }
    /// None means this record has no IP fields. Err means dictionary exhaustion;
    /// the caller must report omission, never substitute literals or alias IDs.
    pub fn encode(&self, record: &Record, plain: &[u8]) -> Result<Option<Vec<u8>>, ()> {
        let Some(added) = self.additions(record)? else {
            return Ok(None);
        };
        let pending: BTreeMap<_, _> = added
            .iter()
            .enumerate()
            .map(|(i, ip)| (*ip, (self.ips.len() + i) as u16))
            .collect();
        let id = |ip: &u32| {
            *self
                .ids
                .get(ip)
                .or_else(|| pending.get(ip))
                .expect("planned address")
        };
        let mut out = Vec::new();
        if !added.is_empty() {
            out.push(DEFINITIONS_TAG);
            out.extend((added.len() as u16).to_le_bytes());
            for ip in &added {
                out.extend(ip.to_le_bytes());
            }
        }
        match record {
            Record::Run3(report) => {
                let mut reader = Reader { b: plain, at: 5 };
                run3::read_var(&mut reader).expect("encoded cutoff");
                let header_len = reader.at + 1;
                out.push(RUN3_TAG);
                out.extend(&plain[1..header_len]);
                use run3::Rows::*;
                match &report.rows {
                    Pairs(rows) => {
                        for (src, dst, class) in rows {
                            assert!(*class < 4);
                            let packed = u32::from(*class)
                                | (u32::from(id(src)) << 2)
                                | (u32::from(id(dst)) << 13);
                            out.extend(&packed.to_le_bytes()[..3]);
                        }
                    }
                    Destinations(rows) => {
                        for (ip, p, b) in rows {
                            out.extend(id(ip).to_le_bytes());
                            run3::var(&mut out, *p);
                            run3::var(&mut out, *b);
                        }
                    }
                    SourcePorts(rows) => {
                        for (ip, p) in rows {
                            out.extend(id(ip).to_le_bytes());
                            out.extend(p.to_le_bytes());
                        }
                    }
                    CameraCandidates(rows) | CameraSelection(rows) => {
                        for (ip, score) in rows {
                            out.extend(id(ip).to_le_bytes());
                            run3::var(&mut out, *score);
                        }
                    }
                    CameraPins(rows) => {
                        for (p, ip) in rows {
                            out.extend(p.to_le_bytes());
                            out.push(u8::from(ip.is_some()));
                            if let Some(ip) = ip {
                                out.extend(id(ip).to_le_bytes());
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Record::Fine(_) => {
                let ip = addresses(record).unwrap()[0];
                out.push(FINE_TAG);
                out.extend(&plain[1..3]);
                out.extend(id(&ip).to_le_bytes());
                out.extend(&plain[7..]);
            }
            _ => unreachable!(),
        }
        Ok(Some(out))
    }
    pub fn wrote(&mut self, record: &Record) {
        // Only successful full records reach here. Never commit partial plans.
        if let Ok(Some(added)) = self.additions(record) {
            for ip in added {
                self.ids.insert(ip, self.ips.len() as u16);
                self.ips.push(ip);
            }
        }
    }
    fn ip(&self, id: u16) -> Option<u32> {
        self.ips.get(usize::from(id)).copied()
    }
    pub fn read(&self, tag: u8, r: &mut Reader<'_>) -> Option<Record> {
        if tag == DEFINITIONS_TAG || tag == LEGACY_DEFINITIONS_TAG {
            let n = usize::from(r.u16()?);
            if n == 0 || n > LIMIT - self.ips.len() {
                return None;
            }
            let mut next = self.clone();
            let mut added = Vec::new();
            for _ in 0..n {
                let id = if tag == LEGACY_DEFINITIONS_TAG {
                    r.u16()?
                } else {
                    next.ips.len() as u16
                };
                let ip = r.u32()?;
                if usize::from(id) != next.ips.len() || next.ids.contains_key(&ip) {
                    return None;
                }
                next.ids.insert(ip, id);
                next.ips.push(ip);
                added.push(ip);
            }
            let tag = r.u8()?;
            if tag != RUN3_TAG && tag != FINE_TAG {
                return None;
            }
            let record = next.read(tag, r)?;
            // Reject unused/reordered definitions: wrote() must reproduce exactly
            // the IDs in the atomic frame, even after an unsuccessful parse.
            if self.additions(&record).ok()?? != added {
                return None;
            }
            return Some(record);
        }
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
            for _ in 0..n {
                match subtype {
                    0 => {
                        let v = r.u24()?;
                        b.extend(self.ip(((v >> 2) & 2047) as u16)?.to_le_bytes());
                        b.extend(self.ip((v >> 13) as u16)?.to_le_bytes());
                        b.push((v & 3) as u8);
                    }
                    1 | 6 | 7 | 10 => {
                        b.extend(self.ip(r.u16()?)?.to_le_bytes());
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
                            1 => b.extend(self.ip(r.u16()?)?.to_le_bytes()),
                            _ => return None,
                        }
                    }
                    _ => return None,
                }
            }
            if ![0, 1, 6, 7, 10, 14].contains(&subtype) {
                return None;
            }
            Some(Record::Run3(run3::Report::read(&mut Reader {
                b: &b,
                at: 1,
            })?))
        } else if tag == FINE_TAG && [4, 5, 6].contains(&subtype) {
            b.extend(self.ip(r.u16()?)?.to_le_bytes());
            if subtype == 6 {
                b.extend(r.u16()?.to_le_bytes());
            }
            b.push(r.u8()?);
            if subtype != 5 {
                for _ in 0..2 {
                    let n = r.u8()? as usize;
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
        } else {
            None
        }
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
        assert!(log.len() < records.iter().map(|r| r.encode().len()).sum::<usize>() + 64);
    }
    #[test]
    fn all_2048_ids_use_fixed_width_and_exhaustion_never_aliases() {
        let mut w = Written::default();
        let mut log = vec![];
        let mut expected = vec![];
        for chunk in (0..2048u32).collect::<Vec<_>>().chunks(100) {
            let r = report(run3::Rows::Destinations(
                chunk.iter().map(|ip| (*ip, 1, 99)).collect(),
            ));
            emit(&mut w, &r, &mut log);
            expected.push(r);
        }
        let pairs = report(run3::Rows::Pairs(vec![
            (0, 255, 0),
            (256, 511, 1),
            (512, 1023, 2),
            (1024, 2047, 3),
        ]));
        let packed = w.encode(&pairs);
        assert_eq!(packed[0], RUN3_TAG);
        assert_eq!(packed.len(), pairs.encode().len() - 4 * 6);
        emit(&mut w, &pairs, &mut log);
        expected.push(pairs);
        assert_eq!(Record::decode_with_consumed(&log), (expected, log.len()));
        let overflow = report(run3::Rows::Destinations(vec![(2048, 1, 2)]));
        assert!(w.encode(&overflow).is_empty());
        // Previously known addresses remain usable after exhaustion.
        assert!(
            !w.encode(&report(run3::Rows::Pairs(vec![(2047, 0, 3)])))
                .is_empty()
        );
    }
    #[test]
    fn reference_camera_uses_dictionary_and_definitions_are_atomic() {
        let r = Record::Fine(fine_series::Report::CameraIpWindow {
            switch: 6,
            ip: 0xfedcba98,
            start: 10,
            flags: 0,
            emitted: vec![Some(3); 50],
            host_offered: vec![None; 50],
        });
        let mut w = Written::default();
        let bytes = w.encode(&r);
        assert_eq!(bytes[0], DEFINITIONS_TAG);
        for cut in 0..bytes.len() {
            assert_eq!(Record::decode_with_consumed(&bytes[..cut]), (vec![], 0));
        }
        assert_eq!(Record::decode(&bytes), vec![r.clone()]);
        w.wrote(&r);
        let again = w.encode(&r);
        assert_eq!(again[0], FINE_TAG);
        assert_eq!(again.len() + 2, r.encode().len());
        let mut bad = bytes.clone();
        bad[1] = 0;
        assert!(Record::decode(&bad).is_empty()); // empty frame
    }
    #[test]
    fn implicit_definitions_save_exactly_two_bytes_per_new_ip() {
        let r = report(run3::Rows::Pairs(vec![(0, u32::MAX, 2)]));
        let mut w = Written::default();
        let bytes = w.encode(&r);
        assert_eq!(&bytes[..11], &[57, 2, 0, 0, 0, 0, 0, 255, 255, 255, 255]);
        w.wrote_output(&r);
        let body = w.encode(&r);
        assert_eq!(&bytes[11..], body);
        // Old framing needed 3 + 2 * 6 bytes; new needs 3 + 2 * 4.
        assert_eq!(bytes.len(), body.len() + 11);
        assert_eq!(Record::decode(&bytes), vec![r]);
    }

    #[test]
    fn explicit_and_implicit_frames_share_ids_without_reinterpreting_old_bytes() {
        let first = report(run3::Rows::Pairs(vec![(123, 456, 1)]));
        let mut w = Written::default();
        w.wrote_output(&first);
        // Construct the historical tag54 frame independently of today's writer.
        let mut old = vec![54, 2, 0];
        for (id, ip) in [(0u16, 123u32), (1, 456)] {
            old.extend(id.to_le_bytes());
            old.extend(ip.to_le_bytes());
        }
        old.extend(w.encode(&first));
        assert_eq!(Record::decode(&old), vec![first.clone()]);
        assert!(Record::decode_network(&old).is_empty());
        for cut in 0..old.len() {
            assert_eq!(Record::decode_with_consumed(&old[..cut]), (vec![], 0));
        }
        let mut bad = old.clone();
        bad[3] = 1; // Historical explicit IDs still cannot skip slots.
        assert!(Record::decode(&bad).is_empty());
        let second = report(run3::Rows::Pairs(vec![(456, 789, 2)]));
        let next = w.encode(&second);
        assert_eq!(&next[..7], &[57, 1, 0, 21, 3, 0, 0]);
        old.extend(next);
        assert_eq!(Record::decode_with_consumed(&old), (vec![first, second], old.len()));
    }

    #[test]
    fn implicit_frames_reject_duplicate_unused_reordered_or_oversized_definitions() {
        let record = report(run3::Rows::Pairs(vec![(123, 456, 2)]));
        let valid = Written::default().encode(&record);
        let body = valid.len() - 3;
        let mut duplicate = valid.clone();
        duplicate[7..11].copy_from_slice(&123u32.to_le_bytes());
        let mut reordered = valid.clone();
        reordered[body..].copy_from_slice(&6u32.to_le_bytes()[..3]); // ID1 before ID0.
        let mut unused = valid.clone();
        unused[body..].copy_from_slice(&2u32.to_le_bytes()[..3]); // Only ID0 referenced.
        let mut oversized = valid.clone();
        oversized[1..3].copy_from_slice(&2049u16.to_le_bytes());
        let mut wrong_record = valid.clone();
        wrong_record[11] = run3::TAG;
        for bad in [duplicate, reordered, unused, oversized, wrong_record] {
            assert_eq!(Record::decode_with_consumed(&bad), (vec![], 0));
        }
        // Read failure cannot publish planned definitions to subsequent records.
        let dictionary = Dictionary::default();
        let mut reader = Reader { b: &valid[..valid.len()-1], at: 1 };
        assert!(dictionary.read(DEFINITIONS_TAG, &mut reader).is_none());
        assert!(dictionary.ips.is_empty());
        let mut reader = Reader { b: &valid, at: 1 };
        assert_eq!(dictionary.read(DEFINITIONS_TAG, &mut reader), Some(record));
    }

    #[test]
    fn exhaustion_is_explicit_once_and_failed_rows_never_commit() {
        let mut me = OurLogger::new(LOGGER, vec![], &[]).0;
        let mut out = vec![];
        for chunk in (0..2048u32).collect::<Vec<_>>().chunks(100) {
            assert!(
                me.write(
                    &report(run3::Rows::Destinations(
                        chunk.iter().map(|ip| (*ip, 1, 2)).collect()
                    )),
                    &mut out
                ) > 0
            );
        }
        let overflow = report(run3::Rows::Destinations(vec![(2048, 1, 2)]));
        let before = out.len();
        assert_eq!(me.write(&overflow, &mut out), 0);
        assert_eq!(out.len(), before + 1);
        assert_eq!(me.write(&overflow, &mut out), 0);
        assert_eq!(out.len(), before + 1);
        let Action::LogWrite { bytes } = &out[before] else {
            panic!()
        };
        assert!(matches!(
            &Record::decode(bytes)[0],
            Record::Run3(run3::Report {
                rows: run3::Rows::DictionaryFull(2048),
                ..
            })
        ));
        assert!(
            me.write(
                &report(run3::Rows::Destinations(vec![(2047, 2, 3)])),
                &mut out
            ) > 0
        );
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
        bad[body] = 0xfc;
        bad[body + 1] |= 0x1f;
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
    fn network_decode_accepts_full_ips_but_never_log_definitions_or_ids() {
        let record=report(run3::Rows::Destinations((0..200).map(|ip|(ip,1,2)).collect()));
        assert_eq!(Record::decode_network(&record.encode()),vec![record.clone()]);
        let mut w=Written::default();let first=w.encode(&record);
        assert!(Record::decode_network(&first).is_empty());
        w.wrote_output(&record);
        assert!(Record::decode_network(&w.encode(&record)).is_empty());
        let mut mixed=record.encode();mixed.extend(first);
        assert_eq!(Record::decode_network(&mixed),vec![record]);
    }
    #[test]
    fn historical_mode_records_still_decode_without_changing_new_encoder() {
        let first = report(run3::Rows::Pairs(vec![(12, 34, 1)]));
        let mut old = first.encode();
        old.truncate(old.len() - 9);
        old[0] = 52;
        old.push(1 | 3 << 2 | 3 << 4);
        old.extend(12u32.to_le_bytes());
        old.extend(34u32.to_le_bytes());
        let mut again = first.encode();
        again.truncate(again.len() - 9);
        again[0] = 52;
        again.extend([1, 0, 1]);
        old.extend(again);
        assert_eq!(Record::decode(&old), vec![first.clone(), first.clone()]);
        assert_eq!(Written::default().encode(&first)[0], DEFINITIONS_TAG);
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
        let general_bytes: usize = out
            .iter()
            .filter_map(|a| {
                if let Action::LogWrite { bytes } = a {
                    Some(bytes.len())
                } else {
                    None
                }
            })
            .sum();
        assert!(general_bytes <= 3584 && general_bytes > 3500);
        let late = report(run3::Rows::Pairs(
            (0..32).map(|i| (0xf0000000 + i, 0xe0000000, 2)).collect(),
        ));
        run3::log(&mut me, &late, &mut out);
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
        let mut cache = std::mem::take(&mut me.run3.as_mut().unwrap().summaries);
        cache.freeze(385);
        cache.prepare(128);
        for r in cache.pending {
            assert!(me.write(&r, &mut out) > 0);
        }
        let bytes: Vec<_> = out
            .into_iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => bytes,
                _ => vec![],
            })
            .collect();
        let (decoded, used) = Record::decode_with_consumed(&bytes);
        assert_eq!(used, bytes.len());
        let mut expected = accepted.clone();
        if let Record::Run3(run3::Report {
            rows: run3::Rows::Destinations(v),
            ..
        }) = &mut expected
        {
            v.sort_by_key(|x| x.0);
        }
        assert_eq!(decoded.last(), Some(&expected));
        assert!(!decoded.contains(&rejected));
    }
}
