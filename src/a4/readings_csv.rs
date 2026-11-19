//! Parse a downloaded readings CSV (`runs/readings-wW-rR.csv`) into the
//! meter readings a settlement program reads. Offline: reads text only.

use std::collections::{BTreeMap, BTreeSet};

use switch_program_types as wire;

const HEADER: &str = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time";
const FIELDS: usize = 15;

#[derive(Debug, Clone)]
pub struct RoundReadings {
    /// The AS present in every row (ours).
    pub our_as: u32,
    /// Team name or id (either team column) to its AS.
    pub teams: BTreeMap<String, u32>,
    pub epoch_ms: u64,
    pub round_ms: u64,
    pub readings: Vec<wire::ReadingW>,
}

fn field<T: std::str::FromStr>(value: &str, name: &str, line: usize) -> Result<T, String> {
    value.trim().parse().map_err(|_| format!("line {line}: bad {name} {value:?}"))
}

fn seconds_to_ms(value: &str, name: &str, line: usize) -> Result<u64, String> {
    let seconds: f64 = field(value, name, line)?;
    Ok((seconds * 1000.0).round() as u64)
}

pub fn parse(text: &str) -> Result<RoundReadings, String> {
    let mut lines = text.lines().enumerate().map(|(index, line)| (index + 1, line.trim_end_matches('\r')));
    match lines.next() {
        Some((_, head)) if head.trim() == HEADER => {}
        Some((_, head)) => return Err(format!("line 1: bad header {head:?}, expected {HEADER:?}")),
        None => return Err("empty readings file: missing header".to_string()),
    }
    let mut teams = BTreeMap::new();
    let mut readings = Vec::new();
    let mut common: Option<BTreeSet<u32>> = None;
    let mut first_row: Option<(u32, u32)> = None;
    let mut epoch_ms = 0;
    let mut round_ms = 0;
    for (line, row) in lines.filter(|(_, row)| !row.trim().is_empty()) {
        let cols: Vec<&str> = row.split(',').collect();
        if cols.len() != FIELDS {
            return Err(format!("line {line}: expected {FIELDS} fields, got {}", cols.len()));
        }
        let from: u32 = field(cols[0], "from", line)?;
        let to: u32 = field(cols[2], "to", line)?;
        teams.insert(cols[1].to_string(), from);
        teams.insert(cols[3].to_string(), to);
        let start_ms = seconds_to_ms(cols[5], "start_s", line)?;
        let end_ms = seconds_to_ms(cols[6], "end_s", line)?;
        if first_row.is_none() {
            first_row = Some((from, to));
            epoch_ms = end_ms.saturating_sub(start_ms);
        }
        round_ms = round_ms.max(end_ms);
        let row_ases = BTreeSet::from([from, to]);
        common = Some(match common {
            None => row_ases,
            Some(so_far) => so_far.intersection(&row_ases).copied().collect(),
        });
        readings.push(wire::ReadingW {
            from,
            to,
            epoch: field(cols[4], "epoch", line)?,
            class: field(cols[7], "class", line)?,
            bytes: field(cols[9], "bytes", line)?,
            on_time: field(cols[10], "on_time", line)?,
            late: field(cols[11], "late", line)?,
            lost: field(cols[12], "lost", line)?,
            returned: field(cols[13], "returned", line)?,
            returned_on_time: field(cols[14], "returned_on_time", line)?,
        });
    }
    let (first_from, first_to) = first_row.ok_or("readings file has no rows")?;
    let common = common.unwrap_or_default();
    let our_as = [first_from, first_to]
        .into_iter()
        .find(|candidate| common.contains(candidate))
        .ok_or("no AS appears in every row")?;
    Ok(RoundReadings { our_as, teams, epoch_ms, round_ms, readings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time\n";

    #[test]
    fn parses_rows_into_readings_and_team_map() {
        let csv = format!("{HEAD}13,JalebiStreet,18,Rapid Otters,0,0,5,1,Web,1000,900,50,50,0,0\n18,Rapid Otters,13,JalebiStreet,1,5,10,2,Video,2000,2000,0,0,10,10\n");
        let r = parse(&csv).unwrap();
        assert_eq!(r.our_as, 13);
        assert_eq!(r.teams["Rapid Otters"], 18);
        assert_eq!((r.epoch_ms, r.round_ms), (5000, 10000));
        assert_eq!(r.readings[1].class, 2);
        assert_eq!((r.readings[0].on_time, r.readings[0].late, r.readings[1].returned), (900, 50, 10));
    }

    #[test]
    fn parses_crlf_line_endings_like_the_downloaded_files() {
        let csv = format!("{HEAD}13,JalebiStreet,18,Rapid Otters,0,0,5,1,Web,1000,900,50,50,0,0\n").replace('\n', "\r\n");
        let r = parse(&csv).unwrap();
        assert_eq!((r.our_as, r.readings[0].bytes, r.readings[0].returned_on_time), (13, 1000, 0));
        assert_eq!(r.teams["Rapid Otters"], 18);
    }

    #[test]
    fn rejects_wrong_header() {
        assert!(parse("a,b\n1,2\n").unwrap_err().contains("header"));
    }

    #[test]
    fn rejects_file_with_no_common_as() {
        let csv = format!("{HEAD}1,A,2,B,0,0,5,1,Web,1,1,0,0,0,0\n3,C,4,D,0,0,5,1,Web,1,1,0,0,0,0\n");
        assert!(parse(&csv).unwrap_err().contains("no AS appears in every row"));
    }

    #[test]
    fn picks_the_as_common_to_three_ases() {
        let csv = format!("{HEAD}1,A,2,B,0,0,5,1,Web,1,1,0,0,0,0\n3,C,1,A,0,0,5,1,Web,1,1,0,0,0,0\n");
        assert_eq!(parse(&csv).unwrap().our_as, 1);
    }

    #[test]
    fn names_the_line_of_a_short_row_and_a_bad_number() {
        let short = format!("{HEAD}1,A,2,B\n");
        assert!(parse(&short).unwrap_err().contains("line 2"));
        let bad = format!("{HEAD}1,A,2,B,0,0,5,1,Web,x,1,0,0,0,0\n");
        let err = parse(&bad).unwrap_err();
        assert!(err.contains("line 2") && err.contains("\"x\""), "{err}");
    }
}
