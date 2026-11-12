//! End to end on a real local replay: the practice world, our switch as
//! AS 1, three simulated seconds. Needs `make practice-programs` first.
use a4_replay::analyze::analyze;
use a4_replay::view::WorldView;
use competitive_net_sim::world::World;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn need(path: PathBuf) -> PathBuf {
    assert!(
        path.exists(),
        "{} is missing: run `make practice-programs` in the repo root",
        path.display()
    );
    path
}

/// One simulator run shared by every test: (replay, AS 1's tier1_mb).
fn practice_run() -> &'static (PathBuf, f64) {
    static RUN: OnceLock<(PathBuf, f64)> = OnceLock::new();
    RUN.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("practice_replay");
        std::fs::create_dir_all(&dir).unwrap();
        simulate(&dir)
    })
}

fn simulate(dir: &Path) -> (PathBuf, f64) {
    let sim = need(Path::new(ROOT).join("target/release/competitive_net_sim"));
    let program = need(
        Path::new(ROOT)
            .join("examples/a4_switch/target/wasm32-unknown-unknown/release/a4_switch.wasm"),
    );
    let (replay, statement) = (dir.join("practice.simlog"), dir.join("practice.json"));
    let status = Command::new(sim)
        .arg("run-a4")
        .arg(Path::new(ROOT).join("worlds/practice/practice.toml"))
        .args(["--as", "1", "--until-ms", "3000"])
        .arg("--program")
        .arg(program)
        .arg("--log")
        .arg(&replay)
        .arg("--json")
        .arg(&statement)
        .output()
        .expect("simulator starts");
    assert!(
        status.status.success(),
        "simulator failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let text = std::fs::read_to_string(&statement).expect("statement written");
    let all: serde_json::Value = serde_json::from_str(&text).expect("statement is JSON");
    let ours = all
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["as_id"] == 1)
        .expect("AS 1 statement");
    (replay, ours["tier1_mb"].as_f64().unwrap())
}

/// Real Mb that can be on our Tier-1 links at the end: the statement bills
/// Tier-1's sends, but our replay only sees them arrive.
fn tier1_in_flight_mb(world: &World, view: &WorldView) -> f64 {
    let packet_bits = (world.workload.packet_size_bytes() * 8) as f64;
    world
        .links
        .iter()
        .filter(|l| {
            let owners = [view.owner(l.a), view.owner(l.b)];
            owners.contains(&Some(1)) && owners.contains(&Some(view.tier1_as))
        })
        .map(|l| {
            let bps = l.capacity_mbps.expect("Tier-1 links name a capacity") as f64 * 1e6;
            let seconds =
                l.latency_us.expect("Tier-1 links name a latency") as f64 / 1e6 + packet_bits / bps;
            bps * seconds / 1e6 / view.mb_scale
        })
        .sum()
}

#[test]
fn tier1_megabits_from_the_replay_trail_the_statement_only_by_in_flight_bytes() {
    let (replay, statement_mb) = practice_run();
    let world = World::load(Path::new(ROOT).join("worlds/practice/practice.toml")).unwrap();
    let view = WorldView::new(&world, 1).unwrap();
    let tables = analyze(replay, &view).expect("replay decodes");
    let gap = *statement_mb - tables.tier1.total_mb(&view);
    assert!(
        *statement_mb > 100.0,
        "the run should use Tier-1 heavily, got {statement_mb}"
    );
    let bound = tier1_in_flight_mb(&world, &view);
    assert!(
        (-1e-6..=bound + 1e-6).contains(&gap),
        "gap {gap:.3} Mb outside 0..{bound:.3} Mb"
    );
}

#[test]
fn the_cli_writes_both_tables_as_csv() {
    let (replay, _) = practice_run();
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("practice_tables");
    let run = Command::new(env!("CARGO_BIN_EXE_a4_replay"))
        .arg("--world")
        .arg(Path::new(ROOT).join("worlds/practice/practice.toml"))
        .args(["--as", "1"])
        .arg("--replay")
        .arg(replay)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("analyzer starts");
    assert!(
        run.status.success(),
        "analyzer failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let ledger = std::fs::read_to_string(out.join("border_ledger.csv")).expect("ledger written");
    let tier1 = std::fs::read_to_string(out.join("tier1_map.csv")).expect("Tier-1 map written");
    assert!(ledger.starts_with("neighbour_as,direction,epoch,class,"));
    // Our switch keeps outbound traffic off the Tier-1, so check the
    // content that arrives over it.
    assert!(
        ledger.contains("\n100,in,0,Web,"),
        "AS 1 receives Web from the Tier-1 in the first epoch"
    );
    assert!(tier1.starts_with("remote_as,direction,class,real_mb,fee\n"));
    assert!(
        tier1.lines().count() > 10,
        "many remote ASes reach us through Tier-1"
    );
}

#[test]
fn the_cli_fails_loudly_on_a_missing_replay() {
    let run = Command::new(env!("CARGO_BIN_EXE_a4_replay"))
        .arg("--world")
        .arg(Path::new(ROOT).join("worlds/practice/practice.toml"))
        .args([
            "--as",
            "1",
            "--replay",
            "/nonexistent.simlog",
            "--out",
            "/tmp/unused",
        ])
        .output()
        .expect("analyzer starts");
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("/nonexistent.simlog"));
}
