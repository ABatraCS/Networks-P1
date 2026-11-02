//! # log_views — what an `our_logger` log says, one module per characteristic
//!
//! Every detector in this workspace decodes its log once, with
//! `Record::decode`, and hands the records to these views. Each view reads
//! `&[Record]` and returns plain maps and vectors, so a detector is a short
//! rule over them and its tests can build records directly.

pub use our_logger::{Cell, PortLatency, Record};
pub use our_logger::Dropped;

pub mod capacity;
pub mod connections;
pub mod customers;
pub mod drops;
pub mod latency;
pub mod links;
pub mod load;
pub mod traffic;
pub mod ifcounters;
