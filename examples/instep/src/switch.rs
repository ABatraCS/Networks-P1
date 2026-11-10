//! S6's logger: counts each source's data packets offered to the port
//! toward S7, and the port's drops, every 100 ms.

use crate::program::{COLLISIONS, KEYS, PACKETS, TABLE, setup};
use crate::record::encode;
use crate::recorder::{Counters, Recorder};
use switch_program_sdk::*;

const LOGGER: u32 = 6;
const PEER: u32 = 7;
const TICK_NS: u64 = 100_000_000;
const LOG_CAP: usize = 24_576;

pub struct Logger {
    me: u32,
    named: bool,
    /// S6's port toward S7, from S7's keepalive.
    port: Option<u16>,
    recorder: Recorder,
    logged: usize,
}

impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let logger = Self { me, named: false, port: None, recorder: Recorder::default(), logged: 0 };
        (logger, setup())
    }

    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let from_peer = keepalive(&ev.payload).is_some_and(|k| k.switch == PEER);
        if self.me != LOGGER || self.port.is_some() || !from_peer {
            return vec![];
        }
        self.port = Some(ev.ingress_port);
        let entry = TableEntry {
            id: wire::EntryIdW(1),
            // harness_egress is the port + 1; 0 means none.
            key: ev.ingress_port as u64 + 1,
            prefix_len: 0,
            priority: 0,
            action: TableAction::SetMeta { key: wire::MetaKeyW(1), value: 1 },
        };
        vec![actions::install_entry(TABLE, entry)]
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != LOGGER {
            return vec![];
        }
        let mut out = vec![actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS)];
        if !self.named {
            self.named = true;
            out.push(actions::name_logging_switch());
        }
        let Some(port) = self.port else {
            return out;
        };
        let drops = ev.port_drops.iter().filter(|d| d.port == port).map(|d| d.dropped as u64).sum();
        let array = |id: u32| ev.counters.iter().find(|c| c.id.0 == id).map(|c| c.values.as_slice());
        let counters = match (array(KEYS), array(PACKETS), array(COLLISIONS)) {
            (Some(keys), Some(packets), Some(collisions)) => {
                Some(Counters { keys, packets, collided: collisions.iter().any(|&n| n > 0) })
            }
            _ => None,
        };
        // A timer may fire up to 1 ms early.
        let tick = (ev.now_ns + 1_000_000) / TICK_NS;
        let record = self.recorder.record(tick, counters, drops).map(|second| encode(&second));
        if let Some(bytes) = record.filter(|b| self.logged + b.len() <= LOG_CAP) {
            self.logged += bytes.len();
            out.push(actions::log_write(bytes));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assembles_two_stages_on_every_switch() {
        for me in [0, 6, 7] {
            let (_, setup) = Logger::init(me, vec![0]);
            assert_eq!(setup.into_wire().program.stages.len(), 2);
        }
    }
}
