//! a4_diary: our switches' diary from the log download, as CSV; with the
//! round's replay, also each true outage against what our switches noticed.
//! Usage: a4_diary --log LOG [--log LOG2] --out DIR [--world W --as N --replay R]
//! A probe build's log also prints the escape probe verdict and last fill.
use a4_replay::diary::{self, Entry, Record, probe_report};
use a4_replay::{diary_csv, diary_tables, website_log};
use a4_replay::failover::Truth;
use a4_replay::view::WorldView;
use clap::Parser;
use competitive_net_sim::{sim_log, world::World};
use std::path::{Path, PathBuf};

#[derive(Parser)]
struct Args {
    /// Log download(s); one per switch or one for the AS.
    #[arg(long, required = true)]
    log: Vec<PathBuf>,
    /// Directory for the CSV tables; created if missing.
    #[arg(long)]
    out: PathBuf,
    /// The round's replay, to join true outages (needs --world and --as).
    #[arg(long, requires_all = ["world", "as_id"])]
    replay: Option<PathBuf>,
    #[arg(long)]
    world: Option<PathBuf>,
    #[arg(long = "as")]
    as_id: Option<u32>,
}

fn write(path: PathBuf, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Which of the 256 probe bytes survived as the escape rule says, and what
/// replaced the rest (hex of the stored text).
fn probe_summary(rendered: &[u8]) -> String {
    let report = probe_report(rendered);
    if report.changes.is_empty() && report.extra == 0 {
        return "intact (all 256 bytes stored as the escape rule says)".into();
    }
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    // Runs of consecutive bytes with the same stored text print as a range.
    let mut runs: Vec<(u8, u8, &Option<Vec<u8>>)> = vec![];
    for (byte, found) in &report.changes {
        match runs.last_mut() {
            Some((_, last, previous)) if *last + 1 == *byte && *previous == found => *last = *byte,
            _ => runs.push((*byte, *byte, found)),
        }
    }
    let changes = runs
        .iter()
        .map(|(first, last, found)| {
            let range = if first == last { format!("0x{first:02x}") } else { format!("0x{first:02x}-0x{last:02x}") };
            format!("{range}->{}", found.as_deref().map_or("missing".into(), hex))
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("{} of 256 bytes changed, {} extra characters: {changes}", report.changes.len(), report.extra)
}

/// What a probe build's log says about the website, and any cut line.
fn report(path: &Path, len: usize, entries: &[Entry]) {
    for e in entries {
        match &e.record {
            Record::EscapeProbe { rendered } => {
                println!("escape probe from switch {}: {}", e.switch, probe_summary(rendered));
            }
            Record::Cut { bytes } => eprintln!(
                "a4_diary: {} ends inside a line from switch {} after {bytes} bytes",
                path.display(),
                e.switch
            ),
            Record::LogFull { dropped } => eprintln!(
                "a4_diary: {} hit the website's log cap: {dropped} later writes were dropped",
                path.display()
            ),
            _ => {}
        }
    }
    let last_fill = entries.iter().rev().find_map(|e| match e.record {
        Record::Fill { seq } => Some((seq, e.switch)),
        _ => None,
    });
    if let Some((seq, switch)) = last_fill {
        println!("{}: {len} bytes of text; last fill seq {seq} from switch {switch}", path.display());
    }
}

fn run(args: &Args) -> Result<(), String> {
    let entries = args.log.iter().try_fold(Vec::new(), |mut all, path| {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let entries = diary::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        report(path, bytes.len(), &entries);
        let (raw, escaped) = website_log::payload_totals(&bytes);
        println!("{}: payload bytes kept: {raw} raw, {escaped} escaped", path.display());
        all.extend(entries);
        Ok::<_, String>(all)
    })?;
    std::fs::create_dir_all(&args.out).map_err(|e| format!("{}: {e}", args.out.display()))?;
    write(args.out.join("diary.csv"), diary_csv::to_csv(&entries))?;
    write(args.out.join("selfcheck.csv"), diary_tables::selfcheck_csv(&entries))?;
    write(args.out.join("coverage.csv"), diary_tables::coverage_csv(&entries))?;
    write(args.out.join("delivery.csv"), diary_tables::delivery_csv(&entries)?)?;
    write(args.out.join("drop_causes.csv"), diary_tables::drop_causes_csv(&entries))?;
    write(args.out.join("link_delay.csv"), diary_tables::link_delay_csv(&entries))?;
    write(args.out.join("border_rtt.csv"), diary_tables::border_rtt_csv(&entries))?;
    write(args.out.join("routes_offered.csv"), diary_tables::routes_offered_csv(&entries))?;
    write(args.out.join("selected_routes.csv"), diary_tables::routes_offered_csv(&entries))?;
    let snapshot = diary_tables::route_snapshot_csv(&entries);
    for row in snapshot.lines().skip(1) {
        let fields: Vec<_> = row.split(',').collect();
        eprintln!("a4_diary: selected-route snapshot {} (switch {}, {} ms): {}/{} routes saved, {} omitted; {}/{} ports saved, {} omitted",
            fields[10], fields[1], fields[0], fields[5], fields[2], fields[4], fields[9], fields[6], fields[8]);
    }
    if snapshot.lines().count() == 1 {
        eprintln!("a4_diary: selected-route completeness unknown (no format 7 snapshot manifest)");
    }
    write(args.out.join("route_snapshot.csv"), snapshot)?;
    write(args.out.join("ports.csv"), diary_tables::ports_csv(&entries))?;
    let full: Vec<u32> = entries
        .iter()
        .filter(|e| matches!(e.record, Record::Full { .. }))
        .map(|e| e.switch)
        .collect();
    if !full.is_empty() {
        eprintln!("a4_diary: switches {full:?} spent their share (see full rows); their later records are lost");
    }
    println!("{} records written to {}/diary.csv", entries.len(), args.out.display());
    if let (Some(replay), Some(world), Some(as_id)) = (&args.replay, &args.world, args.as_id) {
        let world = World::load(world).map_err(|e| format!("{}: {e}", world.display()))?;
        let view = WorldView::new(&world, as_id)?;
        let mut truth = Truth::new(&view);
        sim_log::writer::for_each_frame(replay, |frame| truth.observe(&frame))
            .map_err(|e| format!("{}: {e:?}", replay.display()))?;
        write(args.out.join("failover.csv"), truth.to_csv(&entries))?;
        println!("wrote failover.csv");
    }
    Ok(())
}

fn main() {
    let args = Args::parse();
    if let Err(e) = run(&args) {
        eprintln!("a4_diary: {e}");
        std::process::exit(1);
    }
}
