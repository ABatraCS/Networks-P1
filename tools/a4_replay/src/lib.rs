//! Offline analysis of one A4 round's replay from one AS's point of view.
//! Uses only events at that AS's own switches, which is what the website
//! replay contains (R6), and the world file for ownership and classes.
pub mod analyze;
pub mod crossings;
pub mod diary;
pub mod diary_csv;
pub mod diary_tables;
pub mod failover;
pub mod ledger;
pub mod tier1;
pub mod view;
pub mod website_log;

#[cfg(test)]
#[path = "../../../tests/common/website_log.rs"]
#[allow(dead_code)]
mod website_model;
