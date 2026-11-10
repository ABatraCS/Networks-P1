//! The a4_diary binary on a hand-made log: decodes to CSV, fails loudly.
use std::path::PathBuf;
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Switch 12 at t = 7 ms: header (version 1, build 5), then border unknown.
fn log() -> Vec<u8> {
    let mut b = vec![0, 12, 0, 0, 0, 7, 0, 0, 0, 1, 5, 0, 0, 0];
    b.extend([2, 12, 0, 0, 0, 7, 0, 0, 0, 0]);
    b
}

#[test]
fn a_log_file_decodes_to_diary_csv() {
    let dir = scratch("diary_cli_ok");
    std::fs::write(dir.join("as1.log"), log()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_a4_diary"))
        .arg("--log")
        .arg(dir.join("as1.log"))
        .arg("--out")
        .arg(dir.join("out"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let csv = std::fs::read_to_string(dir.join("out/diary.csv")).unwrap();
    assert_eq!(
        csv,
        "t_ms,switch,record,port,state,cause,origin,detail\n\
         7,12,header,,,,,version=1 build=5\n\
         7,12,border,,unknown,,,\n"
    );
}

#[test]
fn a_corrupt_log_exits_nonzero_with_the_offset() {
    let dir = scratch("diary_cli_bad");
    let mut bad = log();
    bad.push(9);
    std::fs::write(dir.join("bad.log"), bad).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_a4_diary"))
        .arg("--log")
        .arg(dir.join("bad.log"))
        .arg("--out")
        .arg(dir.join("out"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("bad.log") && err.contains("offset 24"), "{err}");
}
