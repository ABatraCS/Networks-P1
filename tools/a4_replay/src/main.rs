//! a4_replay: one AS's border ledger and Tier-1 cost map from a replay.
//! Usage: a4_replay --world W.toml --as N --replay R.simlog --out DIR
use a4_replay::analyze::analyze;
use a4_replay::view::WorldView;
use clap::Parser;
use competitive_net_sim::world::World;
use std::path::PathBuf;

#[derive(Parser)]
struct Args {
    /// The round's world file (ownership, prefixes, classes, prices).
    #[arg(long)]
    world: PathBuf,
    /// Our AS number.
    #[arg(long = "as")]
    as_id: u32,
    #[arg(long)]
    replay: PathBuf,
    /// Directory for the CSV tables; created if missing.
    #[arg(long)]
    out: PathBuf,
}

fn run(args: &Args) -> Result<(), String> {
    let world = World::load(&args.world).map_err(|e| format!("{}: {e}", args.world.display()))?;
    let view = WorldView::new(&world, args.as_id)?;
    let tables = analyze(&args.replay, &view)?;
    std::fs::create_dir_all(&args.out).map_err(|e| format!("{}: {e}", args.out.display()))?;
    for (name, csv) in [
        ("border_ledger.csv", tables.ledger.to_csv(&view)),
        ("tier1_map.csv", tables.tier1.to_csv(&view)),
    ] {
        let path = args.out.join(name);
        std::fs::write(&path, csv).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let mb = tables.tier1.total_mb(&view);
    println!(
        "AS {}: Tier-1 {mb:.1} Mb, ${:.0} (arrivals only; excludes bytes in flight at the end)",
        args.as_id,
        mb * view.tier1_price
    );
    println!(
        "wrote border_ledger.csv and tier1_map.csv to {}",
        args.out.display()
    );
    Ok(())
}

fn main() {
    let args = Args::parse();
    if let Err(e) = run(&args) {
        eprintln!("a4_replay: {e}");
        std::process::exit(1);
    }
}
