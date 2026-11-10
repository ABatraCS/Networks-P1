//! a4_diary: our switches' diary from the log download, as CSV; with the
//! round's replay, also each true outage against what our switches noticed.
//! Usage: a4_diary --log LOG [--log LOG2] --out DIR [--world W --as N --replay R]
//! A probe build's log also prints the escape probe verdict and last fill.
use a4_replay::diary::{self, Entry, Record, probe_intact};
use a4_replay::{diary_csv, diary_tables};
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

/// What a probe build's log says about the website, and any cut line.
fn report(path: &Path, len: usize, entries: &[Entry]) {
    for e in entries {
        match &e.record {
            Record::EscapeProbe { rendered } => {
                let verdict = if probe_intact(rendered) { "intact" } else { "changed; see diary.csv" };
                println!("escape probe from switch {}: {verdict}", e.switch);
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
