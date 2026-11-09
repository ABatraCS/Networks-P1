//! The log record: one switch's cumulative run totals per host port.

/// First byte of every record, so a foreign byte ends the parse.
pub const TAG: u8 = 0xec;
/// Host ports 100..132 are tracked; a row's port is the offset from 100.
pub const PORTS: usize = 32;

const HEADER: usize = 5;
const ROW: usize = 9;

/// Since the run started: closed runs of repeated (seq, size) data
/// packets in from one host port, and how many of them had odd length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortRuns {
    pub port: u8,
    pub runs: u32,
    pub odd: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub switch: u8,
    /// Snapshot time in tenths of a second.
    pub at_ds: u16,
    pub ports: Vec<PortRuns>,
}

/// `[TAG, switch, at_ds u16 LE, n]`, then n rows of `[port, runs u32 LE, odd u32 LE]`.
pub fn encode(report: &Report) -> Vec<u8> {
    let header = [TAG, report.switch].into_iter().chain(report.at_ds.to_le_bytes()).chain([report.ports.len() as u8]);
    let rows = report
        .ports
        .iter()
        .flat_map(|row| [row.port].into_iter().chain(row.runs.to_le_bytes()).chain(row.odd.to_le_bytes()));
    header.chain(rows).collect()
}

/// Every whole record up to the first one that is cut short or malformed.
pub fn decode(log: &[u8]) -> Vec<Report> {
    let mut reports = Vec::new();
    let mut at = 0;
    while let Some((report, len)) = record(&log[at..]) {
        reports.push(report);
        at += len;
    }
    reports
}

fn record(bytes: &[u8]) -> Option<(Report, usize)> {
    let header = bytes.get(..HEADER)?;
    let n = header[4] as usize;
    if header[0] != TAG || n > PORTS {
        return None;
    }
    let len = HEADER + n * ROW;
    let ports: Vec<PortRuns> = bytes
        .get(HEADER..len)?
        .chunks_exact(ROW)
        .map(|r| PortRuns {
            port: r[0],
            runs: u32::from_le_bytes(r[1..5].try_into().unwrap()),
            odd: u32::from_le_bytes(r[5..9].try_into().unwrap()),
        })
        .collect();
    // Rows are written in increasing port order, each with odd <= runs.
    let valid = ports.iter().all(|r| (r.port as usize) < PORTS && r.odd <= r.runs)
        && ports.windows(2).all(|w| w[0].port < w[1].port);
    let report = Report { switch: header[1], at_ds: u16::from_le_bytes([header[2], header[3]]), ports };
    valid.then_some((report, len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(switch: u8, at_ds: u16, rows: &[(u8, u32, u32)]) -> Report {
        Report { switch, at_ds, ports: rows.iter().map(|&(port, runs, odd)| PortRuns { port, runs, odd }).collect() }
    }

    #[test]
    fn records_round_trip_in_order() {
        let reports = vec![report(3, 40, &[(0, 210, 0), (31, u32::MAX, 7)]), report(14, 65_535, &[(5, 1, 1)])];
        let log: Vec<u8> = reports.iter().flat_map(encode).collect();
        assert_eq!(log.len(), 2 * HEADER + 3 * ROW);
        assert_eq!(decode(&log), reports);
    }

    #[test]
    fn an_empty_log_has_no_records() {
        assert!(decode(&[]).is_empty());
    }

    #[test]
    fn a_log_cut_mid_record_keeps_every_whole_record_before_the_cut() {
        let whole = [report(3, 40, &[(0, 210, 0)]), report(3, 80, &[(0, 420, 0)])];
        let log: Vec<u8> = whole.iter().flat_map(encode).collect();
        assert_eq!(decode(&log[..log.len() - 1]), whole[..1]);
        assert_eq!(decode(&log[..HEADER - 1]), vec![]);
    }

    #[test]
    fn a_foreign_tag_ends_the_parse() {
        let mut log: Vec<u8> = [report(3, 40, &[(0, 210, 0)]), report(3, 80, &[(0, 420, 0)])].iter().flat_map(encode).collect();
        log[HEADER + ROW] = 0;
        assert_eq!(decode(&log).len(), 1);
    }

    #[test]
    fn malformed_rows_end_the_parse() {
        let bad = [
            report(3, 40, &[(PORTS as u8, 10, 0)]),
            report(3, 40, &[(0, 10, 11)]),
            report(3, 40, &[(4, 10, 0), (4, 10, 0)]),
            report(3, 40, &[(5, 10, 0), (4, 10, 0)]),
        ];
        for r in bad {
            let mut log = encode(&report(1, 10, &[(0, 1, 1)]));
            log.extend(encode(&r));
            assert_eq!(decode(&log).len(), 1, "{r:?}");
        }
        let mut too_many = vec![TAG, 3, 40, 0, PORTS as u8 + 1];
        too_many.extend(vec![0; (PORTS + 1) * ROW]);
        assert!(decode(&too_many).is_empty());
    }
}
