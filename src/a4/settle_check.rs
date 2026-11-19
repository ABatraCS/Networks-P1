//! Run a downloaded agreement program on real meter readings, round by
//! round, and render what each party would pay. Offline: no website.

use std::collections::BTreeMap;

use super::deal::Deal;
use super::hex;
use super::readings_csv::RoundReadings;
use super::settle::{settle, SettleLimits};
use switch_program_types as wire;

const CAP_TOLERANCE: f64 = 0.005;

#[derive(Debug, Clone)]
pub struct RoundResult {
    pub round: u32,
    pub pay: Vec<f64>,
    pub uncapped: Vec<f64>,
    pub error: Option<String>,
}

pub fn load_deal(module: &[u8]) -> Result<Deal, String> {
    Deal::read(module).map_err(|error| {
        if error.contains("na.deal is missing") {
            "no na.deal section: build it with agreement_program!".to_string()
        } else {
            error
        }
    })
}

/// The deal as a practice-world `[[a4.agreement]]` block, one AS id per party.
pub fn world_block(deal: &Deal, ids: &[u32], program_path: &str) -> Result<String, String> {
    if ids.len() != deal.parties.len() {
        return Err(format!("the deal has {} parties; got {} AS id{}", deal.parties.len(), ids.len(), if ids.len() == 1 { "" } else { "s" }));
    }
    let agreement = deal.agreement(ids);
    let list = |items: Vec<String>| format!("[{}]", items.join(", "));
    let links = agreement.links.iter().map(|(x, y, kind)| format!("[{x}, {y}, \"{kind}\"]")).collect();
    let terms: Vec<String> = agreement.terms.iter().map(|(name, value)| format!("{name} = {value}")).collect();
    let path = program_path.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!(
        "[[a4.agreement]]\nparties = {}\nlinks = {}\nprogram = \"{path}\"\nterms = {{ {} }}\ncaps = {}\n",
        list(agreement.parties.iter().map(u32::to_string).collect()),
        list(links),
        terms.join(", "),
        list(agreement.caps.iter().map(f64::to_string).collect()),
    ))
}

/// Team name to AS over every round; one name with two ids is an error.
pub fn merge_teams(rounds: &[(u32, RoundReadings)]) -> Result<BTreeMap<String, u32>, String> {
    let mut merged: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for (round, readings) in rounds {
        for (team, id) in &readings.teams {
            let (first_id, first_round) = *merged.entry(team.clone()).or_insert((*id, *round));
            if first_id != *id {
                return Err(format!("team {team:?} is AS {first_id} in round {first_round} but AS {id} in round {round}"));
            }
        }
    }
    Ok(merged.into_iter().map(|(team, (id, _))| (team, id)).collect())
}

/// One AS id per party, in deal order: an override, else the team of that name.
pub fn party_ids(deal: &Deal, teams: &BTreeMap<String, u32>, overrides: &BTreeMap<String, u32>) -> Result<Vec<u32>, String> {
    let ids = deal
        .parties
        .iter()
        .map(|code| {
            overrides.get(code).or_else(|| teams.get(code)).copied().ok_or_else(|| {
                let known: Vec<String> = teams.iter().map(|(team, id)| format!("{team}={id}")).collect();
                format!("party {code} matches no team in the readings (known: {}); pass --as {code}=ID", known.join(", "))
            })
        })
        .collect::<Result<Vec<u32>, String>>()?;
    for (index, id) in ids.iter().enumerate() {
        if let Some(other) = ids[..index].iter().position(|earlier| earlier == id) {
            return Err(format!("parties {} and {} share AS {id}", deal.parties[other], deal.parties[index]));
        }
    }
    Ok(ids)
}

/// What the program reads in one round: the readings between its parties
/// only (as the simulator's `settle_inputs` does), no outages.
pub fn round_input(deal: &Deal, ids: &[u32], rounds_run: u32, state: &[u8], readings: &RoundReadings) -> wire::SettleInput2W {
    let mut agreement = deal.agreement(ids);
    agreement.rounds_run = rounds_run;
    agreement.state = hex(state);
    let between_parties = readings.readings.iter().filter(|r| r.from != r.to && ids.contains(&r.from) && ids.contains(&r.to)).copied().collect();
    agreement.input(readings.epoch_ms, readings.round_ms, between_parties, Vec::new())
}

/// Settle each round in order, handing each round's state to the next.
pub fn check_rounds(module: &[u8], deal: &Deal, ids: &[u32], rounds: &[(u32, RoundReadings)], limits: &SettleLimits) -> Vec<RoundResult> {
    let party_count = ids.len();
    let capped = vec![deal.cap as f64; party_count];
    let uncapped_caps = vec![f64::MAX; party_count];
    let mut state: Vec<u8> = Vec::new();
    rounds
        .iter()
        .enumerate()
        .map(|(index, (round, readings))| {
            let input = round_input(deal, ids, index as u32, &state, readings);
            let outcome = settle(module, &input, &capped, limits)
                .and_then(|(pay, next)| settle(module, &input, &uncapped_caps, limits).map(|(uncapped, _)| (pay, uncapped, next)));
            match outcome {
                Ok((pay, uncapped, next)) => {
                    state = next;
                    RoundResult { round: *round, pay, uncapped, error: None }
                }
                Err(error) => RoundResult { round: *round, pay: vec![0.0; party_count], uncapped: vec![0.0; party_count], error: Some(error) },
            }
        })
        .collect()
}

pub fn render(deal: &Deal, ids: &[u32], our_as: u32, results: &[RoundResult]) -> String {
    let others = ids.iter().filter(|id| **id != our_as).count();
    let mut report = deal.show();
    report += "\noutages: none supplied (outage-based refunds not checked)\n";
    if others >= 2 || !ids.contains(&our_as) {
        report += &format!("readings cover only links touching AS {our_as}\n");
    }
    for result in results {
        report += &format!("\nRound {}\n", result.round);
        if let Some(error) = &result.error {
            report += &format!("  paid nothing: {error}\n");
            continue;
        }
        report += "  party | AS | pays (negative: receives) | uncapped\n";
        for (index, code) in deal.parties.iter().enumerate() {
            report += &format!("  {code} | {} | {:.2} | {:.2}\n", ids[index], result.pay[index], result.uncapped[index]);
        }
        let reached = result.pay.iter().zip(&result.uncapped).any(|(pay, uncapped)| (pay - uncapped).abs() > CAP_TOLERANCE);
        report += &format!("  cap ${} {}\n", deal.cap, if reached { "reached" } else { "not reached" });
    }
    report
}
