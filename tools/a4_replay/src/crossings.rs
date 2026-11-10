//! Border crossings seen at our own switches: a packet leaving one of our
//! switches toward another AS's switch, or arriving from one.
use crate::view::{CONTROL, WorldView};
use competitive_net_sim::sim_log::{LogEvent, LogFrame, NodeRefW};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Out,
    In,
}

impl Direction {
    pub fn label(self) -> &'static str {
        match self {
            Direction::Out => "out",
            Direction::In => "in",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Crossing {
    pub neighbour_as: u32,
    pub direction: Direction,
    /// When it reached the far side, which is how the meters file it.
    pub at_ns: u64,
    pub class: String,
    pub bytes: u64,
    /// Header addresses; `None` when the packet never entered one of our
    /// switches (our controller injected it).
    pub src: Option<u32>,
    pub dst: Option<u32>,
}

pub struct Borders<'a> {
    view: &'a WorldView,
    /// Link id to its two ends, from the replay's `LinkAdded` frames.
    link_ends: BTreeMap<u32, [(Option<u32>, u16); 2]>,
    /// (switch, port) to the switch at the far end; `None` is an app.
    far_switch: BTreeMap<(u32, u16), Option<u32>>,
    /// Packets inside our AS: id to (src, dst), dropped once they leave.
    headers: BTreeMap<u64, (u32, u32)>,
}

impl<'a> Borders<'a> {
    pub fn new(view: &'a WorldView) -> Self {
        Self {
            view,
            link_ends: BTreeMap::new(),
            far_switch: BTreeMap::new(),
            headers: BTreeMap::new(),
        }
    }

    fn ours(&self, switch: u32) -> bool {
        self.view.owner(switch) == Some(self.view.our_as)
    }

    /// The neighbour AS when `far` is another AS's switch.
    fn foreign(&self, far: Option<u32>) -> Option<u32> {
        far.and_then(|s| self.view.owner(s))
            .filter(|&a| a != self.view.our_as)
    }

    fn crossing(
        &self,
        neighbour_as: u32,
        direction: Direction,
        at_ns: u64,
        bytes: u64,
        header: Option<(u32, u32)>,
    ) -> Crossing {
        let class = header
            .map_or(CONTROL, |(src, _)| self.view.class_of_source(src))
            .to_string();
        Crossing {
            neighbour_as,
            direction,
            at_ns,
            class,
            bytes,
            src: header.map(|h| h.0),
            dst: header.map(|h| h.1),
        }
    }

    pub fn observe(&mut self, frame: &LogFrame) -> Option<Crossing> {
        match &frame.event {
            LogEvent::LinkAdded {
                id,
                a,
                a_port,
                b,
                b_port,
                ..
            } => {
                let switch = |n: &NodeRefW| match n {
                    NodeRefW::Switch(s) => Some(*s),
                    NodeRefW::App(_) => None,
                };
                let ends = [(switch(a), *a_port), (switch(b), *b_port)];
                for (near, far) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                    if let Some(s) = near.0 {
                        self.far_switch.insert((s, near.1), far.0);
                    }
                }
                self.link_ends.insert(*id, ends);
                None
            }
            LogEvent::PacketIngress {
                switch,
                port,
                packet,
            } if self.ours(*switch) => {
                let header = (packet.ip_src, packet.ip_dst);
                self.headers.insert(packet.id, header);
                let far = self.far_switch.get(&(*switch, *port)).copied().flatten();
                let neighbour = self.foreign(far)?;
                Some(self.crossing(
                    neighbour,
                    Direction::In,
                    frame.at_ns,
                    packet.size_bytes,
                    Some(header),
                ))
            }
            LogEvent::PacketEgress {
                switch,
                link,
                packet_id,
                size_bytes,
                arrive_at_ns,
                ..
            } if self.ours(*switch) => {
                let ends = self.link_ends.get(link)?;
                let far = if ends[0].0 == Some(*switch) {
                    ends[1].0
                } else {
                    ends[0].0
                };
                if far.is_some_and(|s| self.ours(s)) {
                    return None;
                }
                let header = self.headers.remove(packet_id);
                let neighbour = self.foreign(far)?;
                Some(self.crossing(
                    neighbour,
                    Direction::Out,
                    *arrive_at_ns,
                    *size_bytes,
                    header,
                ))
            }
            LogEvent::PacketDropped {
                at: NodeRefW::Switch(s),
                packet_id,
                ..
            } if self.ours(*s) => {
                self.headers.remove(packet_id);
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::practice_world;
    use competitive_net_sim::sim_log::{LinkConfigW, PacketSnapshotW};

    const WEB_AS1: u32 = 0x0a01_0101; // 10.1.1.1, app 1 (Web)
    const WEB_AS4: u32 = 0x0a04_0101; // 10.4.1.1, app 31 (Web)

    fn frame(at_ns: u64, event: LogEvent) -> LogFrame {
        LogFrame { at_ns, event }
    }

    fn link(id: u32, a: u32, a_port: u16, b: u32, b_port: u16) -> LogFrame {
        let config = LinkConfigW {
            latency_ns: 0,
            bandwidth_bps: 0,
            queue_capacity_bytes: 0,
        };
        frame(
            0,
            LogEvent::LinkAdded {
                id,
                a: NodeRefW::Switch(a),
                a_port,
                b: NodeRefW::Switch(b),
                b_port,
                config,
            },
        )
    }

    fn ingress(at_ns: u64, switch: u32, port: u16, id: u64, src: u32, dst: u32) -> LogFrame {
        let packet = PacketSnapshotW {
            id,
            kind: 0,
            size_bytes: 1_000,
            ip_src: src,
            ip_dst: dst,
            ip_proto: 17,
            ip_ttl: 64,
            label_top: 0,
            label_depth: 0,
            flow_id: 0,
            seq: None,
        };
        frame(
            at_ns,
            LogEvent::PacketIngress {
                switch,
                port,
                packet,
            },
        )
    }

    fn egress(
        at_ns: u64,
        switch: u32,
        port: u16,
        link: u32,
        id: u64,
        arrive_at_ns: u64,
    ) -> LogFrame {
        frame(
            at_ns,
            LogEvent::PacketEgress {
                switch,
                port,
                link,
                packet_id: id,
                size_bytes: 1_000,
                arrive_at_ns,
            },
        )
    }

    fn run(frames: &[LogFrame]) -> Vec<Crossing> {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        let mut borders = Borders::new(&view);
        frames.iter().filter_map(|f| borders.observe(f)).collect()
    }

    #[test]
    fn egress_toward_tier1_is_an_outbound_crossing_classed_by_its_sender() {
        let got = run(&[
            link(7, 11, 2, 1000, 0),
            ingress(10, 13, 0, 5, WEB_AS1, WEB_AS4),
            egress(20, 11, 2, 7, 5, 6_000_000_000),
        ]);
        let want = Crossing {
            neighbour_as: 100,
            direction: Direction::Out,
            at_ns: 6_000_000_000,
            class: "Web".into(),
            bytes: 1_000,
            src: Some(WEB_AS1),
            dst: Some(WEB_AS4),
        };
        assert_eq!(got, vec![want]);
    }

    #[test]
    fn ingress_from_a_foreign_switch_is_an_inbound_crossing_at_arrival() {
        let got = run(&[
            link(8, 41, 3, 11, 5),
            ingress(900, 11, 5, 6, WEB_AS4, WEB_AS1),
        ]);
        let want = Crossing {
            neighbour_as: 4,
            direction: Direction::In,
            at_ns: 900,
            class: "Web".into(),
            bytes: 1_000,
            src: Some(WEB_AS4),
            dst: Some(WEB_AS1),
        };
        assert_eq!(got, vec![want]);
    }

    #[test]
    fn internal_links_and_foreign_switches_yield_no_crossing() {
        let got = run(&[
            link(1, 11, 0, 13, 0),
            link(8, 41, 3, 11, 5),
            ingress(10, 13, 0, 5, WEB_AS1, WEB_AS4),
            egress(20, 13, 0, 1, 5, 30),
            ingress(40, 41, 3, 9, WEB_AS1, WEB_AS4),
            egress(50, 41, 3, 8, 9, 60),
        ]);
        assert_eq!(got, vec![]);
    }

    #[test]
    fn a_packet_our_controller_injected_is_control_without_addresses() {
        let got = run(&[link(7, 11, 2, 1000, 0), egress(20, 11, 2, 7, 42, 30)]);
        assert_eq!(got.len(), 1);
        assert_eq!(
            (got[0].class.as_str(), got[0].src, got[0].dst),
            (CONTROL, None, None)
        );
    }
}
