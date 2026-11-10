//! True link outages from the replay joined with the diary's local link
//! records: when each of our ends noticed, why, and alarms with no outage.
use crate::diary::{Cause, Entry, Record};
use crate::view::WorldView;
use competitive_net_sim::sim_log::{LogEvent, LogFrame, NodeRefW};
use std::collections::BTreeMap;

pub struct Truth<'a> {
    view: &'a WorldView,
    /// Link id to its ends at our switches.
    ends: BTreeMap<u32, Vec<(u32, u16)>>,
    outages: Vec<Outage>,
}

struct Outage {
    link: u32,
    failed_ms: u64,
    restored_ms: Option<u64>,
}

impl<'a> Truth<'a> {
    pub fn new(view: &'a WorldView) -> Self {
        Self {
            view,
            ends: BTreeMap::new(),
            outages: Vec::new(),
        }
    }

    fn ours(&self, node: &NodeRefW) -> Option<u32> {
        match node {
            NodeRefW::Switch(s) if self.view.owner(*s) == Some(self.view.our_as) => Some(*s),
            _ => None,
        }
    }

    pub fn observe(&mut self, frame: &LogFrame) {
        let ms = frame.at_ns / 1_000_000;
        match &frame.event {
            LogEvent::LinkAdded {
                id,
                a,
                a_port,
                b,
                b_port,
                ..
            } => {
                let ends: Vec<_> = [(a, *a_port), (b, *b_port)]
                    .into_iter()
                    .filter_map(|(node, port)| self.ours(node).map(|s| (s, port)))
                    .collect();
                if !ends.is_empty() {
                    self.ends.insert(*id, ends);
                }
            }
            LogEvent::LinkFailed { id } if self.ends.contains_key(id) => self.outages.push(Outage {
                link: *id,
                failed_ms: ms,
                restored_ms: None,
            }),
            LogEvent::LinkRestored { id } => {
                if let Some(open) = self
                    .outages
                    .iter_mut()
                    .rev()
                    .find(|o| o.link == *id && o.restored_ms.is_none())
                {
                    open.restored_ms = Some(ms);
                }
            }
            _ => {}
        }
    }

    /// One row per outage end, then one per down record no outage explains.
    /// Detection counts only inside [failed, restored]; recovery is the
    /// first up at or after the restore.
    pub fn to_csv(&self, entries: &[Entry]) -> String {
        let mut local: Vec<(u32, u16, u64, bool, Cause)> = entries
            .iter()
            .filter_map(|e| match e.record {
                Record::Link {
                    port,
                    up,
                    cause,
                    origin: 0,
                } => Some((e.switch, port, e.t_ms as u64, up, cause)),
                _ => None,
            })
            .collect();
        local.sort_by_key(|r| (r.2, r.0, r.1));
        let first = |switch: u32, port: u16, up: bool, from: u64, to: Option<u64>| {
            local
                .iter()
                .filter(|r| (r.0, r.1, r.3) == (switch, port, up) && r.2 >= from && to.is_none_or(|t| r.2 <= t))
                .min_by_key(|r| r.2)
                .map(|r| (r.2, r.4))
        };
        let blank = |v: Option<u64>| v.map_or(String::new(), |v| v.to_string());
        let mut outages: Vec<&Outage> = self.outages.iter().collect();
        outages.sort_by_key(|o| (o.failed_ms, o.link));
        let mut csv = String::from(
            "link,switch,port,failed_ms,restored_ms,down_ms,down_cause,detect_ms,up_ms,up_cause,recover_ms\n",
        );
        for o in outages {
            for &(switch, port) in &self.ends[&o.link] {
                let down = first(switch, port, false, o.failed_ms, Some(o.restored_ms.unwrap_or(u64::MAX)));
                let up = o.restored_ms.and_then(|r| first(switch, port, true, r, None));
                csv.push_str(&format!(
                    "{},{switch},{port},{},{},{},{},{},{},{},{}\n",
                    o.link,
                    o.failed_ms,
                    blank(o.restored_ms),
                    blank(down.map(|d| d.0)),
                    down.map_or("", |d| d.1.label()),
                    blank(down.map(|d| d.0 - o.failed_ms)),
                    blank(up.map(|u| u.0)),
                    up.map_or("", |u| u.1.label()),
                    blank(up.zip(o.restored_ms).map(|(u, r)| u.0 - r)),
                ));
            }
        }
        let explained = |switch: u32, port: u16, t: u64| {
            self.outages.iter().any(|o| {
                self.ends[&o.link].contains(&(switch, port))
                    && t >= o.failed_ms
                    && o.restored_ms.is_none_or(|r| t <= r)
            })
        };
        for &(switch, port, t, _, cause) in local.iter().filter(|r| !r.3 && !explained(r.0, r.1, r.2)) {
            csv.push_str(&format!(",{switch},{port},,,{t},{},,,,\n", cause.label()));
        }
        csv
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::practice_world;
    use competitive_net_sim::sim_log::LinkConfigW;

    fn link(id: u32, a: u32, a_port: u16, b: u32, b_port: u16) -> LogFrame {
        LogFrame {
            at_ns: 0,
            event: LogEvent::LinkAdded {
                id,
                a: NodeRefW::Switch(a),
                a_port,
                b: NodeRefW::Switch(b),
                b_port,
                config: LinkConfigW {
                    latency_ns: 0,
                    bandwidth_bps: 0,
                    queue_capacity_bytes: 0,
                },
            },
        }
    }

    fn at(ms: u64, event: LogEvent) -> LogFrame {
        LogFrame {
            at_ns: ms * 1_000_000,
            event,
        }
    }

    fn local(t_ms: u32, switch: u32, port: u16, up: bool, cause: Cause) -> Entry {
        Entry {
            switch,
            t_ms,
            record: Record::Link {
                port,
                up,
                cause,
                origin: 0,
            },
        }
    }

    #[test]
    fn each_outage_end_gets_its_detection_and_recovery_and_stray_downs_are_false_alarms() {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        let mut truth = Truth::new(&view);
        for frame in [
            link(2, 11, 1, 12, 1),
            link(0, 11, 2, 13, 1),
            link(80, 11, 3, 31, 1),
            link(90, 31, 2, 32, 1),
            at(2_000, LogEvent::LinkFailed { id: 2 }),
            at(17_000, LogEvent::LinkFailed { id: 80 }),
            at(18_000, LogEvent::LinkFailed { id: 90 }),
            at(19_000, LogEvent::LinkRestored { id: 80 }),
            at(30_000, LogEvent::LinkFailed { id: 0 }),
            at(30_100, LogEvent::LinkRestored { id: 0 }),
        ] {
            truth.observe(&frame);
        }
        let mut status = local(17_760, 13, 3, false, Cause::Status);
        if let Record::Link { origin, .. } = &mut status.record {
            *origin = 11;
        }
        let entries = vec![
            local(2_200, 11, 1, false, Cause::Hello),
            local(2_201, 12, 1, false, Cause::Hello),
            local(5_000, 13, 0, false, Cause::Hello),
            local(17_754, 11, 3, false, Cause::ProbeSilence),
            status,
            local(20_062, 11, 3, true, Cause::ProbeReply),
        ];
        assert_eq!(
            truth.to_csv(&entries),
            "link,switch,port,failed_ms,restored_ms,down_ms,down_cause,detect_ms,up_ms,up_cause,recover_ms\n\
             2,11,1,2000,,2200,hello,200,,,\n\
             2,12,1,2000,,2201,hello,201,,,\n\
             80,11,3,17000,19000,17754,probe_silence,754,20062,probe_reply,1062\n\
             0,11,2,30000,30100,,,,,,\n\
             0,13,1,30000,30100,,,,,,\n\
             ,13,0,,,5000,hello,,,,\n"
        );
    }
}
