//! One pass over a replay file, filling every table.
use crate::crossings::Borders;
use crate::ledger::Ledger;
use crate::tier1::Tier1Map;
use crate::view::WorldView;
use competitive_net_sim::sim_log;
use std::path::Path;

#[derive(Default)]
pub struct Tables {
    pub ledger: Ledger,
    pub tier1: Tier1Map,
}

pub fn analyze(replay: &Path, view: &WorldView) -> Result<Tables, String> {
    let mut borders = Borders::new(view);
    let mut tables = Tables::default();
    sim_log::writer::for_each_frame(replay, |frame| {
        if let Some(crossing) = borders.observe(&frame) {
            tables.ledger.add(&crossing, view);
            tables.tier1.add(&crossing, view);
        }
    })
    .map_err(|e| format!("{}: {e:?}", replay.display()))?;
    Ok(tables)
}
