//! a4_diary: our switches' diary from the log download, as CSV; with the
//! round's replay, also each true outage against what our switches noticed.
//! Usage: a4_diary --log LOG [--log LOG2] --out DIR [--world W --as N --replay R]
use a4_replay::diary::{self, Record};
use a4_replay::failover::Truth;
use a4_replay::view::WorldView;
use clap::Parser;
use competitive_net_sim::{sim_log, world::World};
use std::path::PathBuf;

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

fn run(args: &Args) -> Result<(), String> {
    let entries = args.log.iter().try_fold(Vec::new(), |mut all, path| {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        all.extend(diary::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?);
        Ok::<_, String>(all)
    })?;
    std::fs::create_dir_all(&args.out).map_err(|e| format!("{}: {e}", args.out.display()))?;
    write(args.out.join("diary.csv"), diary::to_csv(&entries))?;
    let full: Vec<u32> = entries
        .iter()
        .filter(|e| e.record == Record::Full)
        .map(|e| e.switch)
        .collect();
    if !full.is_empty() {
        eprintln!("a4_diary: switches {full:?} spent their share; their later records are lost");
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
