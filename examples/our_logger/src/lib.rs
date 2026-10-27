//! # our_logger — the wide logger for truth runs
//!
//! Started from `broken_link` and kept its chain: a switch notices, makes a
//! record, and the record is written by the logging switch or flooded to it
//! as a report. What it notices is wider, because a truth run is for
//! looking around before we know what the eggs are.
//!
//! - `switch/`: what a switch notices. `dataplane.rs` counts traffic and
//!   new connections and punts keepalives; `measure.rs` turns counters and
//!   keepalives into records; `mod.rs` holds the controller's state and
//!   entry points.
//! - `log/`: what reaches the log. `record.rs` is the format, which
//!   `src/bin/print.rs` reads back; `report.rs` gets a record to the
//!   logging switch.

mod log;
mod switch;

pub use log::record::{
    CLASS_ACK, CLASS_NAMES, CLASS_NEW, CLASSES, Cell, PortLatency, Record, TAG_CAPACITY, TAG_CUSTOMERS, TAG_HEARD,
    TAG_LATENCY, TAG_PAIRS, TAG_SILENT, TAG_TRAFFIC, UNNUMBERED_BIT,
};
pub use log::report::LOGGER;
pub use switch::OurLogger;
pub use switch::dataplane::MAX_CUSTOMERS;

switch_program_sdk::switch_program!(OurLogger);
