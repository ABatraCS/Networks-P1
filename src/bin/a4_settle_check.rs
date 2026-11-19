//! Check what a downloaded agreement program would pay on our downloaded
//! meter readings (rule R18). Offline: reads a local wasm and
//! `DIR/readings-wW-rR.csv`; never touches the website.
#![cfg(feature = "wasm")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::Parser;
use competitive_net_sim::a4::readings_csv::{parse, RoundReadings};
use competitive_net_sim::a4::settle::SettleLimits;
use competitive_net_sim::a4::settle_check::{check_rounds, load_deal, merge_teams, party_ids, render, world_block};

#[derive(Parser)]
#[command(about = "Run an agreement wasm on downloaded readings, round by round")]
struct Args {
    #[arg(long)]
    wasm: PathBuf,
    /// World of the readings; defaults to the deal's world
    #[arg(long)]
    world: Option<u32>,
    /// Rounds to settle, in order (for example 2,3)
    #[arg(long, value_delimiter = ',', required_unless_present = "world_block")]
    rounds: Vec<u32>,
    /// Print the deal as a practice-world agreement block for these AS ids (one per party), then exit
    #[arg(long, value_delimiter = ',', requires = "program_path")]
    world_block: Option<Vec<u32>>,
    /// Path written to the block's `program` (with --world-block)
    #[arg(long)]
    program_path: Option<String>,
    #[arg(long, default_value = "runs")]
    runs: PathBuf,
    /// Map a party code to an AS id (CODE=ID), repeatable
    #[arg(long = "as", value_name = "CODE=ID")]
    overrides: Vec<String>,
}

fn parse_override(text: &str) -> Result<(String, u32), String> {
    text.split_once('=')
        .and_then(|(code, id)| id.trim().parse().ok().map(|id| (code.trim().to_string(), id)))
        .ok_or_else(|| format!("bad --as value {text:?}: expected CODE=ID with a numeric ID"))
}

fn load_round(args: &Args, world: u32, round: u32) -> Result<(u32, RoundReadings), String> {
    let path = args.runs.join(format!("readings-w{world}-r{round}.csv"));
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse(&text).map(|readings| (round, readings)).map_err(|error| format!("{}: {error}", path.display()))
}

fn run(args: &Args) -> Result<String, String> {
    let overrides: BTreeMap<String, u32> = args.overrides.iter().map(|text| parse_override(text)).collect::<Result<_, _>>()?;
    let module = std::fs::read(&args.wasm).map_err(|error| format!("{}: {error}", args.wasm.display()))?;
    let deal = load_deal(&module)?;
    if let Some(ids) = &args.world_block {
        return world_block(&deal, ids, args.program_path.as_deref().unwrap_or_default());
    }
    let world = match args.world {
        Some(requested) if requested != deal.world => {
            return Err(format!("--world {requested} does not match the deal's world {}", deal.world));
        }
        _ => deal.world,
    };
    let rounds: Vec<(u32, RoundReadings)> = args.rounds.iter().map(|round| load_round(args, world, *round)).collect::<Result<_, _>>()?;
    let first = &rounds[0].1;
    let ids = party_ids(&deal, &merge_teams(&rounds)?, &overrides)?;
    let results = check_rounds(&module, &deal, &ids, &rounds, &SettleLimits::default());
    Ok(render(&deal, &ids, first.our_as, &results))
}

fn main() {
    let args = Args::parse();
    match run(&args) {
        Ok(report) => print!("{report}"),
        Err(error) => {
            eprintln!("a4_settle_check: {error}");
            std::process::exit(1);
        }
    }
}
