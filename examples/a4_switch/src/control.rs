//! A2 hello/liveness and LSA flooding, constrained to A4's known internal
//! links. Border peers need not run our program; no discovery crosses ASes.
use crate::{lsa, router};
use std::collections::{BTreeMap, BTreeSet};
use switch_program_sdk::*;

pub const TICK_NS: u64 = 50_000_000;
pub const DEAD_NS: u64 = 200_000_000;
const REFRESH_NS: u64 = 500_000_000;
pub const PROTO_LSA: u8 = 90;

struct Link {
    neighbour: u32,
    last_seen: u64,
    down: bool,
    dead_ns: u64,
}

pub struct Control {
    links: BTreeMap<u16, Link>,
    lsdb: BTreeMap<u32, lsa::Lsa>,
    seq: u32,
    last_advertised: Option<u64>,
    last_hello: Option<u64>,
    hello_ns: u64,
    refresh_ns: u64,
}

fn degree(info: &wire::A4InfoW, switch: u32) -> u64 {
    info.internal
        .iter()
        .filter(|l| l.a == switch || l.b == switch)
        .count() as u64
}

fn hello_period(info: &wire::A4InfoW, switch: u32) -> u64 {
    // About 2 KB/s even after many purchased links: 24 bytes per hello.
    TICK_NS.max(degree(info, switch) * 12_000_000)
}

pub fn refresh_period(info: &wire::A4InfoW) -> u64 {
    REFRESH_NS.max(
        info.switches
            .iter()
            .map(|&s| degree(info, s))
            .max()
            .unwrap_or(0)
            .pow(2)
            .saturating_mul(40_000_000_000)
            / 3000,
    )
}

impl Control {
    pub fn new(info: &wire::A4InfoW, me: u32) -> Self {
        let links = info
            .internal
            .iter()
            .filter_map(|l| {
                let (port, neighbour) = if l.a == me {
                    (l.a_port, l.b)
                } else if l.b == me {
                    (l.b_port, l.a)
                } else {
                    return None;
                };
                Some((
                    port,
                    Link {
                        neighbour,
                        last_seen: 0,
                        down: false,
                        dead_ns: DEAD_NS.max(4 * hello_period(info, neighbour)),
                    },
                ))
            })
            .collect();
        Self {
            links,
            lsdb: BTreeMap::new(),
            seq: 0,
            last_advertised: None,
            last_hello: None,
            hello_ns: hello_period(info, me),
            // Flooding across a high-degree hub is quadratic in degree.
            // Slow steady refreshes consistently throughout the AS while
            // still sending topology changes immediately.
            refresh_ns: refresh_period(info),
        }
    }

    pub fn down(&self, info: &wire::A4InfoW, me: u32) -> BTreeSet<(u32, u16)> {
        let mut down: BTreeSet<_> = self
            .links
            .iter()
            .filter(|(_, l)| l.down)
            .map(|(&p, _)| (me, p))
            .collect();
        for (&origin, state) in &self.lsdb {
            for l in &info.internal {
                let (port, neighbour) = if l.a == origin {
                    (l.a_port, l.b)
                } else if l.b == origin {
                    (l.b_port, l.a)
                } else {
                    continue;
                };
                if !state.neighbours.contains(&neighbour) {
                    down.insert((origin, port));
                }
            }
        }
        down
    }

    fn flood(&self, me: u32, payload: Vec<u8>, except: Option<u16>) -> Vec<Action> {
        self.links
            .iter()
            .filter(|(p, l)| Some(**p) != except && !l.down)
            .map(|(&p, _)| {
                actions::inject_packet(p, me, router::CTRL_IP, PROTO_LSA, 1, payload.clone())
            })
            .collect()
    }

    fn advertise(&mut self, me: u32, now: u64) -> Vec<Action> {
        self.seq += 1;
        self.last_advertised = Some(now);
        let neighbours = self
            .links
            .values()
            .filter(|l| !l.down)
            .map(|l| l.neighbour)
            .collect();
        self.flood(
            me,
            lsa::encode(
                me,
                &lsa::Lsa {
                    seq: self.seq,
                    neighbours,
                    prefixes: vec![],
                },
            ),
            None,
        )
    }

    pub fn tick(&mut self, _info: &wire::A4InfoW, me: u32, now: u64) -> (Vec<Action>, bool) {
        let mut out = Vec::new();
        let mut changed = false;
        let hello_due = self
            .last_hello
            .is_none_or(|last| now.saturating_sub(last) >= self.hello_ns);
        if hello_due {
            self.last_hello = Some(now);
        }
        for (&port, link) in &mut self.links {
            if !link.down && now.saturating_sub(link.last_seen) > link.dead_ns {
                link.down = true;
                changed = true;
                out.push(actions::link_down(port));
            }
            // Keep probing failed links, so recovery doesn't need a timer
            // guessed from the failure schedule.
            if hello_due {
                out.push(actions::inject_packet(
                    port,
                    me,
                    router::CTRL_IP,
                    router::PROTO_HELLO,
                    1,
                    me.to_le_bytes().to_vec(),
                ));
            }
        }
        if changed
            || self
                .last_advertised
                .is_none_or(|last| now.saturating_sub(last) >= self.refresh_ns)
        {
            out.extend(self.advertise(me, now));
        }
        (out, changed)
    }

    pub fn receive(
        &mut self,
        info: &wire::A4InfoW,
        me: u32,
        ev: &PuntEvent,
    ) -> (Vec<Action>, bool) {
        // Ignore protocol lookalikes from external peers and customer ports.
        let Some(link) = self.links.get_mut(&ev.ingress_port) else {
            return (vec![], false);
        };
        if ev.ip_proto == router::PROTO_HELLO {
            if ev.payload.as_slice() != link.neighbour.to_le_bytes() {
                return (vec![], false);
            }
            link.last_seen = ev.now_ns;
            let recovered = link.down;
            link.down = false;
            if recovered {
                let mut out = vec![actions::link_up(ev.ingress_port)];
                out.extend(self.advertise(me, ev.now_ns));
                return (out, true);
            }
        } else if ev.ip_proto == PROTO_LSA {
            let Some((origin, state)) = lsa::decode(&ev.payload) else {
                return (vec![], false);
            };
            if origin == me
                || !info.switches.contains(&origin)
                || !state.prefixes.is_empty()
                || self
                    .lsdb
                    .get(&origin)
                    .is_some_and(|old| old.seq >= state.seq)
            {
                return (vec![], false);
            }
            if state.neighbours.iter().any(|&n| {
                !info
                    .internal
                    .iter()
                    .any(|l| (l.a == origin && l.b == n) || (l.b == origin && l.a == n))
            }) {
                return (vec![], false);
            }
            let changed = self
                .lsdb
                .get(&origin)
                .is_none_or(|old| old.neighbours != state.neighbours);
            self.lsdb.insert(origin, state);
            return (
                self.flood(me, ev.payload.clone(), Some(ev.ingress_port)),
                changed,
            );
        }
        (vec![], false)
    }
}
