//! The a4_diary binary on hand-made website log text: decodes to CSV,
//! summarises a probe run, fails loudly.
#[path = "../../../tests/common/website_log.rs"]
#[allow(dead_code)]
mod website_log;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Switch 12 at t = 7 ms: header (version 3, build 5, 40 ms window, 8/8/4/2 per sample), then border unknown.
fn log() -> Vec<u8> {
    b"7 12 \x00\x03\x05\x28\x08\x08\x04\x02\n7 12 \x02\x00\n".to_vec()
}

fn run(dir: &Path, log: &[u8]) -> Output {
    std::fs::write(dir.join("as1.log"), log).unwrap();
    Command::new(env!("CARGO_BIN_EXE_a4_diary"))
        .arg("--log")
        .arg(dir.join("as1.log"))
        .arg("--out")
        .arg(dir.join("out"))
        .output()
        .unwrap()
}

#[test]
fn a_log_file_decodes_to_diary_csv() {
    let dir = scratch("diary_cli_ok");
    let out = run(&dir, &log());
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let csv = std::fs::read_to_string(dir.join("out/diary.csv")).unwrap();
    assert_eq!(
        csv,
        "t_ms,switch,record,port,state,cause,origin,detail\n\
         7,12,header,,,,,version=3 build=5 window_ms=40 every=8/8/4/2\n\
         7,12,border,,unknown,,,\n"
    );
}

#[test]
fn a_probe_run_reports_the_escape_probe_the_last_fill_and_the_cut() {
    let dir = scratch("diary_cli_probe");
    let mut text = b"0 14 \x08".to_vec();
    text.extend(website_log::escape(&(0u8..=0xff).collect::<Vec<_>>()));
    text.push(b'\n');
    for seq in 0..3 {
        let mut fill = format!("0 14 \x0b{seq}").into_bytes();
        fill.resize(5 + 64, b'.');
        text.extend(fill);
        text.push(b'\n');
    }
    text.truncate(text.len() - 30);
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let len = text.len();
    for want in [
        "escape probe from switch 14: intact (all 256 bytes stored as the escape rule says)".to_string(),
        format!("as1.log: {len} bytes of text; last fill seq 1 from switch 14"),
    ] {
        assert!(stdout.contains(&want), "{want:?} not in {stdout}");
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("as1.log ends inside a line from switch 14"), "{stderr}");
}

#[test]
fn a_probe_whose_upper_half_became_replacement_characters_is_reported_byte_by_byte() {
    let dir = scratch("diary_cli_probe_ufffd");
    let mut text = b"0 14 \x08".to_vec();
    text.extend(website_log::escape(&(0u8..0x80).collect::<Vec<_>>()));
    text.extend(std::iter::repeat_n([0xef, 0xbf, 0xbd], 128).flatten());
    text.extend(b"\n");
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("128 of 256 bytes changed") && stdout.contains("0x80-0xff->efbfbd"), "{stdout}");
    assert!(!stdout.contains("0x7f->"), "{stdout}");
    assert!(stdout.contains("payload bytes kept: 257 raw, 607 escaped"), "{stdout}");
}

#[test]
fn selfcheck_and_coverage_records_get_their_own_tables() {
    let dir = scratch("diary_cli_tables");
    let mut text = log();
    text.extend(b"5000 12 \x0c\x01\x66\x01\x00\x00\n5000 12 \x14\x01\x05\x03\n");
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let read = |name: &str| std::fs::read_to_string(dir.join("out").join(name)).unwrap();
    assert!(read("selfcheck.csv").contains("5000,12,1,102,0,0,0,0,\n"));
    assert!(read("coverage.csv").ends_with("5000,12,drops,3,3\n"));
}

#[test]
fn offered_routes_and_ports_records_get_their_own_tables() {
    let dir = scratch("diary_cli_offered");
    let mut text = log();
    text.extend(b"0 11 \x0e\x01\x00\x00\x0b\x03\x05\x01\x63\x01\n0 11 \x0f\x54\x43\x03\x01\x0b\x03\x63\x01\x05\n");
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let read = |name: &str| std::fs::read_to_string(dir.join("out").join(name)).unwrap();
    assert!(read("routes_offered.csv").ends_with("0,11,0.0.0.0/0,11,3,tier1,,99\n"));
    assert!(read("ports.csv").ends_with("0,11,12500,11,3,99,tier1\n"));
}

#[test]
fn a_log_that_hit_the_website_cap_warns_with_the_number_of_dropped_writes() {
    let dir = scratch("diary_cli_full");
    let mut text = log();
    text.extend(b"log full: 12 later writes dropped\n");
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("as1.log") && stderr.contains("12 later writes were dropped"), "{stderr}");
}

#[test]
fn a_corrupt_log_exits_nonzero_with_the_offset() {
    let dir = scratch("diary_cli_bad");
    let mut bad = log();
    bad.extend(b"8 12 \x09\n");
    let out = run(&dir, &bad);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("as1.log") && err.contains("offset 27"), "{err}");
}

#[test]
fn a_link_delay_record_gets_its_own_table() {
    let dir = scratch("diary_cli_link_delay");
    let mut text = log();
    text.extend(b"5000 12 \x12\x01\x01\x05\x24\x07\n");
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let table = std::fs::read_to_string(dir.join("out/link_delay.csv")).unwrap();
    assert!(table.ends_with("5000,12,1,5,5,36,36,7.2,7.2,7\n"), "{table}");
}

#[test]
fn a_border_rtt_record_gets_its_own_table() {
    let dir = scratch("diary_cli_border_rtt");
    let mut text = log();
    text.extend(b"5000 12 \x13\x01\x0b\x03\x05\x04\x50\x1f\x68\x0f\n");
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let table = std::fs::read_to_string(dir.join("out/border_rtt.csv")).unwrap();
    assert!(table.ends_with("5000,12,11,3,5,5,4,4,2000,2000,500.0,500.0,1000\n"), "{table}");
}


#[test]
fn heartbeat_v7_roundtrips_escaped_counts_and_separate_stop_scopes() {
    let dir = scratch("diary_cli_heartbeat_v7");
    let mut text = website_log::line(0, 11, &[0, 7, 1, 40, 8, 8, 4, 2]);
    // Counts deliberately contain literal backslash, LF, and CR bytes.
    text.extend(website_log::line(1000, 11, &[22, 1, 3, 2, 92, 10, 13, 12, 1, 0]));
    text.extend(website_log::line(1000, 11, &[23, 1, 3, 100, 110, 120, 1, 1, 1, 125, 20]));
    text.extend(website_log::line(2000, 11, &[4, 2, 4, 3]));
    let out = run(&dir, &text);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let read = |name: &str| std::fs::read_to_string(dir.join("out").join(name)).unwrap();
    assert!(read("peer_heartbeats.csv").ends_with("1000,11,3,2,92,10,13,12,0,0,true\n"));
    assert!(read("peer_evidence.csv").ends_with("1000,11,3,100,110,120,true,true,true,125,20\n"));
    assert!(read("diary.csv").contains("full,,ordinary"));
    assert!(read("diary.csv").contains("full,,evidence"));
}
