//! The a4_diary binary on hand-made website log text: decodes to CSV,
//! summarises a probe run, fails loudly.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Switch 12 at t = 7 ms: header (version 2, build 5), then border unknown.
fn log() -> Vec<u8> {
    b"7 12 \x00\x02\x05\n7 12 \x02\x00\n".to_vec()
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
         7,12,header,,,,,version=2 build=5\n\
         7,12,border,,unknown,,,\n"
    );
}

#[test]
fn a_probe_run_reports_the_escape_probe_the_last_fill_and_the_cut() {
    let dir = scratch("diary_cli_probe");
    let mut text = b"0 14 \x08".to_vec();
    text.extend((0u8..0x80).flat_map(|b| if b == b'\r' { b"\\r".to_vec() } else { vec![b] }));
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
        "escape probe from switch 14: intact".to_string(),
        format!("as1.log: {len} bytes of text; last fill seq 1 from switch 14"),
    ] {
        assert!(stdout.contains(&want), "{want:?} not in {stdout}");
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("as1.log ends inside a line from switch 14"), "{stderr}");
}

#[test]
fn a_corrupt_log_exits_nonzero_with_the_offset() {
    let dir = scratch("diary_cli_bad");
    let mut bad = log();
    bad.extend(b"8 12 \x09\n");
    let out = run(&dir, &bad);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("as1.log") && err.contains("offset 22"), "{err}");
}
