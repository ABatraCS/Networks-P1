//! Run a downloaded agreement program on real meter readings, round by
//! round, and render what each party would pay. Offline: no website.

use std::collections::BTreeMap;

use super::deal::Deal;
use super::hex;
use super::readings_csv::RoundReadings;
use super::settle::{settle, SettleLimits};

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

/// One AS id per party, in deal order: an override, else the team of that name.
pub fn party_ids(deal: &Deal, teams: &BTreeMap<String, u32>, overrides: &BTreeMap<String, u32>) -> Result<Vec<u32>, String> {
    deal.parties
        .iter()
        .map(|code| {
            overrides.get(code).or_else(|| teams.get(code)).copied().ok_or_else(|| {
                let known: Vec<String> = teams.iter().map(|(team, id)| format!("{team}={id}")).collect();
                format!("party {code} matches no team in the readings (known: {}); pass --as {code}=ID", known.join(", "))
            })
        })
        .collect()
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
            let mut agreement = deal.agreement(ids);
            agreement.rounds_run = index as u32;
            agreement.state = hex(&state);
            let input = agreement.input(readings.epoch_ms, readings.round_ms, readings.readings.clone(), Vec::new());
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
        report += "  party | AS | pays | uncapped\n";
        for (index, code) in deal.parties.iter().enumerate() {
            report += &format!("  {code} | {} | {:.2} | {:.2}\n", ids[index], result.pay[index], result.uncapped[index]);
        }
        let reached = result.pay.iter().zip(&result.uncapped).any(|(pay, uncapped)| (pay - uncapped).abs() > CAP_TOLERANCE);
        report += &format!("  cap ${} {}\n", deal.cap, if reached { "reached" } else { "not reached" });
    }
    report
}
