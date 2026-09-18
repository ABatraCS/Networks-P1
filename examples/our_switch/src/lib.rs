//! # our_switch — flooded prefix advertisement
//!
//! Every switch discovers the customer hanging off it, floods that customer's
//! prefix to the whole network in a sequence-numbered advertisement, and
//! installs a longest-prefix-match route toward whichever port heard the
//! advertisement with the fewest hops.
//!
//! See DESIGN.md next to this file for the requirements, the four places
//! where the simulator forces a different reading than the obvious one, and
//! why the re-flood rule is shaped the way it is.
//!
//! The short version of the parts that are easy to get wrong:
//!
//! - The simulator decrements TTL itself, before the pipeline runs, so
//!   `ev.ip_ttl` is already one lower than what the sender wrote. That makes
//!   `ADV_TTL - ev.ip_ttl` the hop count to the origin, for free.
//! - The controller cannot read register arrays back, and the data plane has
//!   neither an ingress-port field nor a clock. All per-port state therefore
//!   lives here, in ordinary Rust memory, fed by `PuntEvent`.
//! - An advertisement is re-flooded only when it carries a strictly newer
//!   sequence number. Without that, TTL 16 in a mesh is exponential.
//! - Nothing is known at t=0, so advertisements fire on change, not only on
//!   the timer. A purely periodic schedule converges after the scoring
//!   window has already opened.
//! - A link dying is noticed here too, by a neighbour that stops greeting.
//!   The port is marked down and an epoch counter is bumped; every switch
//!   that hears a newer epoch originates at once, so the whole network
//!   re-floods on the failure rather than on the refresh timer. That is what
//!   lets the refresh interval be long.

use std::collections::HashMap;
use switch_program_sdk::*;

/// Table ids. These are ours to choose; the numbers just have to match
/// between `declare_table`, the pipeline text, and the installs.
const T_PROTO: u32 = 1;
const T_ROUTE: u32 = 2;

/// The IP protocol numbers our control traffic rides on. Customer traffic
/// uses proto 0, so anything else is ours.
const PROTO_GREETING: u8 = 89;
const PROTO_ROUTE_ADV: u8 = 90;

/// Where to address control packets. Nothing routes either of these; the
/// proto table catches the packets and punts them before the route lookup.
const CTRL_IP: u32 = 0xe000_0005; // 224.0.0.5
const ADV_DST_IP: u32 = 0x0000_0000;

/// How often the clock wakes us up, and how many of those ticks make one
/// advertisement refresh.
///
/// These two used to be one knob: the refresh decided how fast a route could
/// move after a failure, so it had to be short, and a short refresh floods
/// the whole network on a timer. Now that a dead neighbour is detected from
/// missed greetings, they pull apart. The tick is the greeting cadence and
/// therefore the detection latency, so it wants to be short; a greeting is
/// 24 bytes on one cable (`inject_packet` charges 20 bytes of header plus the
/// 4-byte payload) and costs a fraction of what a flood does. The
/// refresh only has to cover a lost advertisement, so it wants to be long.
const TICK_NS: u64 = 20_000_000; // 20 ms
const ADV_TICKS: u32 = 12; // 12 * 20 ms = 240 ms

/// How many greeting periods a neighbour may miss before we call its port
/// dead. Greetings go out every tick, so this is the detection latency, and
/// since the refresh no longer carries recovery it is the dominant term in
/// it. Two reacts faster and is likelier to read a delayed greeting as a
/// death; a false death costs one needless re-flood, not correctness. Three
/// ticks is 60 ms, against a worst-case queueing delay on a full 64 KB queue
/// of about half a millisecond, so there is no realistic false positive.
const DEAD_AFTER_TICKS: u64 = 3;

/// Advertisements start here and lose one per hop, so the hop count to the
/// origin is `ADV_TTL - ev.ip_ttl`.
const ADV_TTL: u8 = 64;

/// A source address tells us an address, not a mask. Every practice world
/// hands each app a /24, so that is the assumption.
const CUSTOMER_PREFIX_LEN: u8 = 24;

/// Clamp customer traffic to TTL 64 in the data plane. Off, because the
/// simulator already starts app traffic at 64 (`Packet::new`), so the stage
/// would never fire. Flip it to true to get the stage back.
const CLAMP_TTL_IN_DATAPLANE: bool = false;

/// Wire version of the advertisement payload. Version 2 added the epoch.
const ADV_VERSION: u8 = 2;

/// Entry ids in T_PROTO. A table miss leaves the result metadata untouched,
/// so 0 is indistinguishable from a miss and is never used.
const ENTRY_GREETING: u64 = 1;
const ENTRY_ROUTE_ADV: u64 = 2;

/// What we have heard on one port. A port that has carried traffic but has
/// never carried a greeting faces a customer, not a switch.
#[derive(Default, Clone)]
struct PortInfo {
    last_greeting_ns: Option<u64>,
    last_src_ip: Option<u32>,
    neighbour: Option<u32>,
    /// Set once the neighbour has missed `DEAD_AFTER_TICKS` greetings, and
    /// cleared by the next greeting to arrive. `last_greeting_ns` is left
    /// alone, because clearing it would make the port look customer-facing
    /// and we would start advertising the dead neighbour's subnet as ours.
    down: bool,
}

/// One row of the route table we build. The sequence number lives per
/// prefix, so this row carries everything the acceptance and re-flood rules
/// need. The chosen port is not here: `installed` is the record of what the
/// data plane actually holds, and keeping one copy of that avoids the two
/// drifting apart.
struct Route {
    seq: u32,
    ttl: u8,
}

/// A decoded advertisement.
struct Adv {
    origin: u32,
    seq: u32,
    epoch: u32,
    prefixes: Vec<(u32, u8)>,
}

pub struct OurSwitch {
    switch_id: u32,
    local_ports: Vec<u16>,

    /// Per-port observations. Keyed by port id, filled in from punts.
    ports: HashMap<u16, PortInfo>,

    /// What we have learned from advertisements, keyed by prefix address.
    routes: HashMap<u32, Route>,

    /// What the data plane's route table currently holds, keyed by prefix
    /// address. `install` does not deduplicate by entry id, so we delete
    /// before installing and only when the egress port actually moved.
    installed: HashMap<u32, u16>,

    /// The prefixes we originate, one per customer-facing port.
    my_prefixes: Vec<(u32, u8)>,
    my_seq: u32,

    /// Highest epoch we have heard of. Any switch that sees a link change
    /// bumps it; everybody else adopts it and re-originates once. One
    /// counter for the whole network, so it needs no per-origin bookkeeping
    /// and a switch cannot be made to re-originate twice for one failure.
    epoch: u32,

    /// An epoch we have adopted but not yet originated under. The
    /// origination waits for the next tick on purpose: injecting on every
    /// port twice in one call is exactly what the 4,096-byte output budget
    /// cannot take on a hub, and the epoch itself has already travelled at
    /// flood speed in the advertisement that carried it.
    reoriginate_pending: bool,

    tick: u32,
}

impl SwitchProgram for OurSwitch {
    fn init(switch_id: u32, local_ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();

        // T_PROTO is an exact match on the IP protocol number, catching our
        // own control traffic before it reaches the route lookup. T_ROUTE is
        // the real forwarding table and starts empty.
        setup.declare_table(T_PROTO, MatchKind::Exact, 8);
        setup.declare_table(T_ROUTE, MatchKind::Lpm, 1024);
        setup.set_program(text::parse_tiny_program(&pipeline_text()).unwrap());

        for (id, proto) in [
            (ENTRY_GREETING, PROTO_GREETING),
            (ENTRY_ROUTE_ADV, PROTO_ROUTE_ADV),
        ] {
            setup.add_entry(
                T_PROTO,
                TableEntry {
                    id: wire::EntryIdW(id),
                    key: proto as u64,
                    prefix_len: 8,
                    priority: 0,
                    action: TableAction::Punt {
                        reason: PuntReason::Custom(proto as u32),
                    },
                },
            );
        }

        let me = Self {
            switch_id,
            local_ports,
            ports: HashMap::new(),
            routes: HashMap::new(),
            installed: HashMap::new(),
            my_prefixes: Vec::new(),
            my_seq: 0,
            epoch: 0,
            reoriginate_pending: false,
            tick: 0,
        };
        (me, setup)
    }

    /// The only way we ever see a packet. Three kinds arrive: a greeting, a
    /// route advertisement, and a customer packet the route table had no
    /// answer for.
    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = Vec::new();
        match ev.ip_proto {
            PROTO_GREETING => self.on_greeting(&ev, &mut out),
            PROTO_ROUTE_ADV => self.on_route_adv(&ev, &mut out),
            _ => self.on_data(&ev, &mut out),
        }
        out
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = Vec::new();

        // Say hello on every cable, forever, the dead ones included: a
        // greeting arriving is the only way we ever find out a link is back.
        let payload = self.switch_id.to_le_bytes().to_vec();
        for port in &self.local_ports {
            out.push(actions::inject_packet(
                *port,
                self.control_src_ip(),
                CTRL_IP,
                PROTO_GREETING,
                1, // for the neighbour, not the network
                payload.clone(),
            ));
        }

        // A neighbour that stops greeting is a neighbour something has broken
        // in front of, and nobody else is going to tell us. Noticing it here
        // is what decouples recovery from ADV_TICKS.
        if self.reap_dead_ports(ev.now_ns) {
            self.topology_changed();
        }

        self.tick = self.tick.wrapping_add(1);
        // A pending repair outranks the schedule, and goes out even with no
        // prefixes of our own: the epoch it carries is the news.
        let repair = self.reoriginate_pending;
        self.reoriginate_pending = false;
        if repair || self.tick % ADV_TICKS == 0 {
            self.send_adv(&mut out, repair);
        }

        // Forget this and we get exactly one wake-up for the whole run.
        out.push(actions::schedule_timer(TICK_NS));
        out
    }
}

impl OurSwitch {
    /// A source address nobody routes, distinct per switch.
    fn control_src_ip(&self) -> u32 {
        0xa9fe_0000 | (self.switch_id & 0xffff)
    }

    /// True once a port has carried traffic but still no greeting.
    fn is_customer_port(&self, port: u16) -> bool {
        match self.ports.get(&port) {
            Some(i) => i.last_src_ip.is_some() && i.last_greeting_ns.is_none(),
            None => false,
        }
    }

    fn is_down(&self, port: u16) -> bool {
        self.ports.get(&port).is_some_and(|i| i.down)
    }

    /// True for a port an advertisement should leave by: a live cable with a
    /// switch on the far side. A port nothing has ever been heard on counts,
    /// since at t=0 that is every port we have.
    fn floods_to(&self, port: u16) -> bool {
        !self.is_customer_port(port) && !self.is_down(port)
    }

    /// Mark every port whose neighbour has gone quiet, and say whether any
    /// changed. A port that has never heard a greeting has no neighbour to
    /// lose, so it is never reaped -- that is the customer's port.
    fn reap_dead_ports(&mut self, now_ns: u64) -> bool {
        let deadline = now_ns.saturating_sub(DEAD_AFTER_TICKS * TICK_NS);
        let mut changed = false;
        for info in self.ports.values_mut() {
            if info.down {
                continue;
            }
            if info.last_greeting_ns.is_some_and(|t| t < deadline) {
                info.down = true;
                changed = true;
            }
        }
        changed
    }

    /// A link went down, or came back. Both are news the whole network needs,
    /// because the switch that has to reroute is rarely the one that noticed:
    /// losing a next hop is repaired by the *origin* of that prefix sending a
    /// fresh sequence number, and only a new epoch makes it do that early.
    fn topology_changed(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.reoriginate_pending = true;
    }

    /// Send our own advertisement. The single path that originates one, so
    /// the sequence number cannot be bumped anywhere else.
    ///
    /// An advertisement with nothing in it teaches nobody anything, and at
    /// t=0 that is every switch — which is exactly why the first timer tick
    /// must not spend a sequence number on one.
    fn originate(&mut self, out: &mut Vec<Action>) {
        self.send_adv(out, false);
    }

    /// `even_if_empty` is the repair path. A switch with no customers still
    /// has to pass a new epoch on, and an empty advertisement carries one.
    fn send_adv(&mut self, out: &mut Vec<Action>, even_if_empty: bool) {
        if self.my_prefixes.is_empty() && !even_if_empty {
            return;
        }
        self.my_seq = self.my_seq.wrapping_add(1);
        let payload = self.encode_adv();
        let src = self.control_src_ip();
        for port in &self.local_ports {
            if !self.floods_to(*port) {
                continue;
            }
            out.push(actions::inject_packet(
                *port,
                src,
                ADV_DST_IP,
                PROTO_ROUTE_ADV,
                ADV_TTL,
                payload.clone(),
            ));
        }
    }

    fn encode_adv(&self) -> Vec<u8> {
        let mut p = Vec::with_capacity(14 + 5 * self.my_prefixes.len());
        p.push(ADV_VERSION);
        p.extend_from_slice(&self.switch_id.to_le_bytes());
        p.extend_from_slice(&self.my_seq.to_le_bytes());
        p.extend_from_slice(&self.epoch.to_le_bytes());
        p.push(self.my_prefixes.len() as u8);
        for (addr, len) in &self.my_prefixes {
            p.extend_from_slice(&addr.to_le_bytes());
            p.push(*len);
        }
        p
    }

    /// Point `addr/len` at `port` in the data plane, but only if it is not
    /// already there. `MatchActionTable::install` pushes without checking
    /// the entry id, so re-installing accumulates duplicates until the table
    /// silently fills; and without the "only on change" guard the periodic
    /// refresh would rewrite every route on every switch every round.
    fn program_forwarding(&mut self, addr: u32, len: u8, port: u16, out: &mut Vec<Action>) {
        if self.installed.get(&addr) == Some(&port) {
            return;
        }
        if self.installed.contains_key(&addr) {
            out.push(actions::delete_entry(T_ROUTE, addr as u64));
        }
        out.push(actions::install_route(
            T_ROUTE, addr as u64, addr as u64, len, port,
        ));
        self.installed.insert(addr, port);
    }

    fn on_greeting(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        let was_customer = self.is_customer_port(ev.ingress_port);

        let info = self.ports.entry(ev.ingress_port).or_default();
        let was_down = info.down;
        info.down = false;
        info.last_greeting_ns = Some(ev.now_ns);
        if ev.payload.len() >= 4 {
            info.neighbour = Some(u32::from_le_bytes([
                ev.payload[0],
                ev.payload[1],
                ev.payload[2],
                ev.payload[3],
            ]));
        }
        let stale_src = info.last_src_ip;

        // A greeting on a port we had written down as customer-facing means
        // we guessed wrong: it is a switch whose greeting merely arrived
        // late. Take the prefix back before we advertise it to anyone else.
        if was_customer {
            if let Some(src) = stale_src {
                let addr = mask_addr(src, CUSTOMER_PREFIX_LEN);
                self.my_prefixes.retain(|(a, _)| *a != addr);
                if self.installed.remove(&addr).is_some() {
                    out.push(actions::delete_entry(T_ROUTE, addr as u64));
                }
                self.originate(out);
            }
        }

        // The cable is back. That is as much a change as losing it was, and
        // nothing else would notice: routes that moved off this port during
        // the outage stay moved until somebody re-floods.
        if was_down {
            self.topology_changed();
        }
    }

    fn on_route_adv(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        let adv = match decode_adv(&ev.payload) {
            Some(a) => a,
            None => return,
        };
        // Our own advertisement, come back around a ring.
        if adv.origin == self.switch_id {
            return;
        }

        // Somebody's link changed. Adopting the epoch and originating under
        // it is the repair: it makes us re-send our own prefixes with a fresh
        // sequence number, which is the only thing that can pull a neighbour
        // off a next hop that has died. Every switch does this once per epoch.
        if adv.epoch > self.epoch {
            self.epoch = adv.epoch;
            self.reoriginate_pending = true;
        }

        let mut saw_newer = false;
        for (addr, len) in &adv.prefixes {
            // A prefix we originate is directly attached. No flooded copy
            // gets to steal it away from the customer's own port.
            if self.my_prefixes.iter().any(|(a, _)| a == addr) {
                continue;
            }

            let (accept, newer) = match self.routes.get(addr) {
                None => (true, true),
                Some(r) => {
                    if adv.seq > r.seq {
                        (true, true)
                    } else if adv.seq == r.seq && ev.ip_ttl > r.ttl {
                        // Same news, shorter path. Worth taking, not worth
                        // telling anyone: see DESIGN.md section 3.
                        (true, false)
                    } else {
                        (false, false)
                    }
                }
            };
            if newer {
                saw_newer = true;
            }
            if !accept {
                continue;
            }

            self.routes.insert(
                *addr,
                Route {
                    seq: adv.seq,
                    ttl: ev.ip_ttl,
                },
            );
            self.program_forwarding(*addr, *len, ev.ingress_port, out);
        }

        // Re-flood, unchanged, on strictly newer news only. The next switch's
        // ingress does the TTL decrement, so we pass ours along as-is.
        if saw_newer && ev.ip_ttl > 0 {
            for port in &self.local_ports {
                if *port == ev.ingress_port || !self.floods_to(*port) {
                    continue;
                }
                out.push(actions::inject_packet(
                    *port,
                    ev.ip_src,
                    ADV_DST_IP,
                    PROTO_ROUTE_ADV,
                    ev.ip_ttl,
                    ev.payload.clone(),
                ));
            }
        }
    }

    /// A customer packet the route table had no answer for. Its source
    /// address is the only thing that ever tells us a customer exists.
    fn on_data(&mut self, ev: &PuntEvent, out: &mut Vec<Action>) {
        if !matches!(ev.reason, PuntReason::NoRoute) {
            return;
        }

        let info = self.ports.entry(ev.ingress_port).or_default();
        info.last_src_ip = Some(ev.ip_src);
        if info.last_greeting_ns.is_some() {
            // A switch is on this port. Whoever sent this lives further away.
            return;
        }

        let addr = mask_addr(ev.ip_src, CUSTOMER_PREFIX_LEN);
        if addr == 0 || self.my_prefixes.iter().any(|(a, _)| *a == addr) {
            return;
        }

        self.my_prefixes.push((addr, CUSTOMER_PREFIX_LEN));
        self.program_forwarding(addr, CUSTOMER_PREFIX_LEN, ev.ingress_port, out);
        // Immediately, not at the next refresh: waiting 200 ms here spends
        // the whole scoring warmup with an unrouted network.
        self.originate(out);
    }
}

fn mask_addr(ip: u32, len: u8) -> u32 {
    if len == 0 {
        0
    } else if len >= 32 {
        ip
    } else {
        ip & (!0u32 << (32 - len))
    }
}

/// Parse an advertisement. Every read is length-checked: a panic in here
/// kills the program for the rest of the run.
fn decode_adv(b: &[u8]) -> Option<Adv> {
    if b.len() < 14 || b[0] != ADV_VERSION {
        return None;
    }
    let origin = u32::from_le_bytes([b[1], b[2], b[3], b[4]]);
    let seq = u32::from_le_bytes([b[5], b[6], b[7], b[8]]);
    let epoch = u32::from_le_bytes([b[9], b[10], b[11], b[12]]);
    let count = b[13] as usize;
    if b.len() < 14 + 5 * count {
        return None;
    }
    let mut prefixes = Vec::with_capacity(count);
    for i in 0..count {
        let o = 14 + 5 * i;
        prefixes.push((
            u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]),
            b[o + 4],
        ));
    }
    Some(Adv {
        origin,
        seq,
        epoch,
        prefixes,
    })
}

/// Stage 0 classifies the protocol and punts our control traffic. Stage 1 is
/// the forwarding lookup: LPM masks from the MSB of the low 32 bits, so the
/// key is the plain address and `prefix_len` is the mask length.
///
/// The optional clamp stage runs first. Its branch lands on a trailing
/// `noop` because the validator rejects a target past the last instruction.
fn pipeline_text() -> String {
    let mut src = String::new();
    if CLAMP_TTL_IN_DATAPLANE {
        src.push_str(
            "
            stage alu=4 mem=0
                load    r0, ttl
                const   r1, 64
                const   r4, 0
                lt      r2, r1, r0      # 64 < ttl
                eq      r3, r2, r4      # ttl <= 64
                bif     r3 -> 7         # already in range, leave it alone
                store   ttl, r1
                noop
            ",
        );
    }
    src.push_str(
        "
        stage alu=4 mem=1
            load    r0, ip_proto
            table   t1, r0 -> m0
        stage alu=4 mem=1
            load    r1, ip_dst
            table   t2, r1 -> m1
        ",
    );
    src
}

switch_program!(OurSwitch);
