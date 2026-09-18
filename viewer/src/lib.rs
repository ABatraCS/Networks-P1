//! Browser-side replay of a `.simlog` file.
//!
//! Single `LogPlayer` struct exposed to JS via `wasm-bindgen`. Owns:
//!
//! * the parsed list of `LogFrame`s,
//! * a static topology snapshot (built once from the head of the log),
//! * a per-switch reconstructable state (`SwitchState`) folded forward
//!   from the most recent `ProgramInstalled` plus subsequent table
//!   deltas as the cursor moves,
//! * an in-flight packet table — packets that have left a switch and
//!   not yet arrived at the next hop.
//!
//! The JS layer asks for:
//!   - `topology()` once, after `new`.
//!   - `seek(t)` / `frame(now, dt)` per animation frame.
//!   - `inspect_switch(id)` when the user clicks while paused.

use std::collections::HashMap;
use wasm_bindgen::prelude::*;

use competitive_net_sim::sim_log::{self, LogEvent, LogFrame, NodeRefW};
use switch_program_types as wire;

/// `serde_wasm_bindgen` defaults to emitting JS `Map` objects for
/// structs, which means JS code can't access fields via dot notation.
/// Also force u64/i64 to JS BigInts (the default coerces them to
/// JS Numbers, which then fail to round-trip into wasm-bindgen u64
/// arguments — wasm-bindgen rejects non-BigInt with "Can't convert N
/// to BigInt").
fn to_js<T: serde::Serialize>(v: &T) -> JsValue {
    let s = serde_wasm_bindgen::Serializer::new()
        .serialize_maps_as_objects(true)
        .serialize_large_number_types_as_bigints(true);
    v.serialize(&s).unwrap()
}

#[wasm_bindgen(start)]
pub fn _start() {
    // Better panic messages in the browser console.
    std::panic::set_hook(Box::new(console_error_hook));
}

fn console_error_hook(info: &std::panic::PanicHookInfo<'_>) {
    let msg = format!("{info}");
    web_log(&msg);
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(s: &str);
}

fn web_log(s: &str) {
    console_error(s);
}

// ---------------------------------------------------------------- types

#[derive(serde::Serialize)]
struct TopologyOut {
    apps: Vec<AppNode>,
    switches: Vec<SwitchNode>,
    links: Vec<LinkEdge>,
    duration_ns: u64,
}

#[derive(serde::Serialize, Clone)]
struct AppNode {
    id: u32,
    ip: u32,
    dst_ip: u32,
}

#[derive(serde::Serialize, Clone)]
struct SwitchNode {
    id: u32,
    owner: Option<u32>,
    /// Set when this switch is the border for an AS in the BGP registry.
    bgp_speaker_ip: Option<u32>,
}

#[derive(serde::Serialize, Clone)]
struct LinkEdge {
    id: u32,
    a_kind: u8, // 0 = app, 1 = switch
    a_id: u32,
    a_port: u16,
    b_kind: u8,
    b_id: u32,
    b_port: u16,
    bandwidth_bps: u64,
    latency_ns: u64,
}

#[derive(serde::Serialize)]
struct FrameOut {
    /// Per-link summary stats, used when packet density is high.
    summaries: Vec<LinkSummary>,
    /// Individual moving packets, otherwise.
    packets: Vec<MovingPacket>,
    /// Static state at this instant: which links/switches are live.
    link_failed: Vec<u32>,
    switch_failed: Vec<u32>,
    cpu_failed: Vec<u32>,
}

#[derive(serde::Serialize)]
struct LinkSummary {
    link: u32,
    packets_per_sec: f64,
    bytes_per_sec: f64,
}

#[derive(serde::Serialize)]
struct MovingPacket {
    link: u32,
    /// Direction: did this packet enter from `a` (0) or from `b` (1)?
    forward: bool,
    /// Position along the link in [0.0, 1.0].
    progress: f64,
    packet_id: u64,
    size_bytes: u64,
    kind: u8,
}

#[derive(serde::Serialize)]
struct PacketInspectOut {
    packet_id: u64,
    kind: u8,
    size_bytes: u64,
    ip_src: u32,
    ip_dst: u32,
    ip_proto: u8,
    ip_ttl: u8,
    label_top: u32,
    label_depth: u32,
    /// Switches the packet has visited so far, oldest first. The ingress
    /// link is what lets the route be drawn: `PacketEgress` is not emitted
    /// for an app's own first hop, but the ingress port of the first switch
    /// resolves to that same cable.
    hops: Vec<ObsHop>,
    /// How the packet ended: 0 in flight, 1 delivered, 2 dropped.
    outcome: u8,
    /// The app that received it, or the node it died on.
    outcome_node: Option<u32>,
    /// That node's kind: 0 = app, 1 = switch. A delivery is always an app,
    /// but a drop can be either, and the label has to say which.
    outcome_kind: Option<u8>,
    outcome_at_ns: Option<u64>,
    /// The last leg, from the final switch to the receiving app. Only set
    /// when `outcome == 1`.
    outcome_link: Option<u32>,
    /// `DropReasonW`, stringified, when `outcome == 2`.
    drop_reason: Option<String>,
}

#[derive(serde::Serialize)]
struct ObsHop {
    switch: u32,
    ingress_port: u16,
    ingress_link: Option<u32>,
    at_ns: u64,
}

/// One switch's forwarding decision for a single destination, plus how the
/// path leaving it ends. See `LogPlayer::forwarding_view`.
#[derive(serde::Serialize)]
struct SwitchFwdOut {
    switch: u32,
    /// None when nothing matched, or the matched action was not SetEgress.
    egress_port: Option<u16>,
    /// The link that port sits on. None for a port with no cable.
    link: Option<u32>,
    peer_kind: Option<u8>, // 0 = app, 1 = switch
    peer_id: Option<u32>,
    /// The entry that matched, so the overlay can label the prefix.
    prefix: Option<u32>,
    prefix_len: Option<u8>,
    entry_id: Option<u64>,
    /// What this switch itself does: `PATH_OK` when it has an egress onto a
    /// live cable, otherwise the fault that is *its* fault.
    status: u8,
    /// How the whole path leaving this switch ends. A switch can be locally
    /// fine and still sit upstream of a blackhole, and the overlay wants
    /// both: `path_status` colours the arrow, `status` marks the culprit.
    path_status: u8,
    /// Links from here to the destination app, when `path_status == PATH_OK`.
    hops_to_dst: Option<u32>,
    /// Simulated ns since this switch last changed a table entry.
    changed_ago_ns: Option<u64>,
}

/// One switch's own forwarding decision, before the rest of the path is
/// known. Intermediate value inside `forwarding_view`.
struct Hop {
    egress_port: Option<u16>,
    link: Option<u32>,
    peer_kind: Option<u8>,
    peer_id: Option<u32>,
    prefix: Option<u32>,
    prefix_len: Option<u8>,
    entry_id: Option<u64>,
    /// Set when this switch alone settles the outcome: it has no program, no
    /// matching entry, an egress port with no cable, or a cut cable.
    local_status: Option<u8>,
}

#[derive(serde::Serialize)]
struct InspectOut {
    switch: u32,
    bgp_speaker_ip: Option<u32>,
    ports: Vec<PortOut>,
    program_text: String,
    tables: Vec<TableOut>,
    registers: Vec<RegOut>,
    counters: Vec<CounterOut>,
}

#[derive(serde::Serialize)]
struct PortOut {
    port: u16,
    link: u32,
    peer_kind: u8,    // 0 = app, 1 = switch
    peer_id: u32,
    peer_port: u16,
    peer_ip: Option<u32>,   // app's ip, or peer-switch's BGP speaker IP
}

#[derive(serde::Serialize)]
struct TableOut {
    table_id: u32,
    kind: String, // "Exact" | "Lpm"
    max_entries: u32,
    entries: Vec<TableEntryOut>,
}

#[derive(serde::Serialize)]
struct TableEntryOut {
    id: u64,
    key: u64,
    prefix_len: u8,
    priority: i32,
    action: String,
    /// Set when the action is `SetEgress`, so the inspector can resolve the
    /// port to its peer instead of printing a Debug string. `action` is kept
    /// for everything else: SetMeta, SetQueue, Drop, Punt.
    egress_port: Option<u16>,
}

#[derive(serde::Serialize)]
struct RegOut {
    array_id: u32,
    size: u32,
}

#[derive(serde::Serialize)]
struct CounterOut {
    array_id: u32,
    size: u32,
}

// ------------------------------------------------ forwarding semantics
//
// The simulator's data plane is the authority on all of this; everything
// below mirrors `MatchActionTable` in `src/tinyvm.rs`. Two places where the
// mirror is deliberately not literal are called out at `lookup_entry` and
// `forwarding_view`.

/// How a path walk ended. The same numbers appear as `PATH_*` in main.js.
const PATH_OK: u8 = 0;
const PATH_LOOP: u8 = 1;
const PATH_BLACKHOLE: u8 = 2;
const PATH_LINK_DOWN: u8 = 3;
const PATH_SWITCH_DOWN: u8 = 4;
const PATH_NO_PROGRAM: u8 = 5;
const PATH_TOO_LONG: u8 = 6;

/// A walk longer than this is a broken table, not a path. The visited set
/// catches every real loop, so this only bounds the pathological case of a
/// world larger than any we run.
const MAX_PATH_HOPS: u32 = 64;

/// The mask `prefix_len` selects, measured from the MSB of the low 32 bits:
/// 0 matches everything, >= 32 is an exact 32-bit match.
fn lpm_mask(prefix_len: u8) -> u64 {
    match prefix_len {
        0 => 0,
        n if n >= 32 => 0xFFFF_FFFF,
        n => ((!0u32) << (32 - n as u32)) as u64,
    }
}

/// The entry `key` matches, or `None`.
///
/// The simulator sorts its entries by `prefix_len desc, priority desc` when
/// installing and then returns the *first* hit. Our fold appends and
/// replaces in log arrival order, so reaching the same answer here means
/// scanning for the longest match rather than the first one.
fn lookup_entry<'a>(t: &'a sim_log::TableSnapshotW, key: u64) -> Option<&'a wire::TableEntryW> {
    let mut best: Option<&'a wire::TableEntryW> = None;
    for e in &t.entries {
        let hit = match t.kind {
            wire::MatchKindW::Exact => e.key == key,
            wire::MatchKindW::Lpm => {
                let m = lpm_mask(e.prefix_len);
                (key & m) == (e.key & m)
            }
        };
        if !hit {
            continue;
        }
        let better = match best {
            None => true,
            // An exact table has no prefix to be longer, so priority alone
            // orders it, exactly as the simulator's sort does.
            Some(b) => match t.kind {
                wire::MatchKindW::Exact => e.priority > b.priority,
                wire::MatchKindW::Lpm => {
                    (e.prefix_len, e.priority) > (b.prefix_len, b.priority)
                }
            },
        };
        if better {
            best = Some(e);
        }
    }
    best
}

/// The port an entry sends a packet out of, if that is what it does at all.
fn entry_egress_port(e: &wire::TableEntryW) -> Option<u16> {
    match e.action {
        wire::TableActionW::SetEgress { port } => Some(port.0),
        _ => None,
    }
}

/// The table a program looks up with the destination IP.
///
/// Table ids are the program's to choose, so this is found rather than
/// assumed: track which registers hold `ip_dst`, and name the first table
/// looked up with one of them. `our_switch` matches protocol in table 1 and
/// destination in table 2, and only the second is a forwarding table.
///
/// The fallback is the first LPM table, which is the right guess for a
/// program this does not recognise — an exact-match table keyed on
/// something other than the destination is never a route table.
fn route_table_id(
    program: &wire::TinyProgramW,
    tables: &[sim_log::TableSnapshotW],
) -> Option<u32> {
    for stage in &program.stages {
        // Registers do not carry across stages in the TinyVM, so the set of
        // registers known to hold ip_dst restarts with each one.
        let mut holds_dst: Vec<u8> = Vec::new();
        for instr in &stage.instrs {
            match instr {
                wire::InstrW::LoadField { dst, field } => {
                    holds_dst.retain(|r| *r != dst.0);
                    if matches!(field, wire::PacketFieldW::IpDst) {
                        holds_dst.push(dst.0);
                    }
                }
                wire::InstrW::TableLookup { table_id, key_reg, .. } => {
                    if holds_dst.contains(&key_reg.0) {
                        return Some(table_id.0);
                    }
                }
                // Anything else that writes a register invalidates whatever
                // ip_dst was in it.
                other => {
                    if let Some(d) = instr_dst_reg(other) {
                        holds_dst.retain(|r| *r != d);
                    }
                }
            }
        }
    }
    tables
        .iter()
        .find(|t| matches!(t.kind, wire::MatchKindW::Lpm))
        .map(|t| t.table_id)
}

/// The register an instruction writes, for invalidating stale `ip_dst`
/// tracking in `route_table_id`. Instructions that write no register, or
/// write somewhere other than a register, return `None`.
fn instr_dst_reg(instr: &wire::InstrW) -> Option<u8> {
    use wire::InstrW as I;
    match instr {
        I::LoadField { dst, .. }
        | I::LoadMeta { dst, .. }
        | I::Const { dst, .. }
        | I::Add { dst, .. }
        | I::Sub { dst, .. }
        | I::And { dst, .. }
        | I::Or { dst, .. }
        | I::Xor { dst, .. }
        | I::Eq { dst, .. }
        | I::Lt { dst, .. }
        | I::RegisterRead { dst, .. } => Some(dst.0),
        _ => None,
    }
}

// ---- Internal state ----

#[derive(Clone, Default)]
struct SwitchState {
    program: Option<switch_program_types::TinyProgramW>,
    tables: Vec<sim_log::TableSnapshotW>,
    registers: Vec<sim_log::RegSnapshotW>,
    counters: Vec<sim_log::CounterSnapshotW>,
    failed: bool,
    cpu_failed: bool,
    /// The table this program looks up with the destination IP, resolved
    /// once per `ProgramInstalled` by `route_table_id`. Cached because the
    /// forwarding overlay asks for it on every repaint and the answer
    /// cannot change without a new program.
    route_table: Option<u32>,
    /// When this switch last installed or deleted a table entry. Drives the
    /// change flash. `None` under `Default`, which is what a backward
    /// `seek` resets every switch to before replaying, so it needs no
    /// unwinding of its own.
    last_table_change_ns: Option<u64>,
}

#[derive(Clone, Copy)]
struct InFlight {
    link: u32,
    forward: bool,
    start_ns: u64,
    arrive_ns: u64,
    packet_id: u64,
    size_bytes: u64,
    kind: u8,
}

#[wasm_bindgen]
pub struct LogPlayer {
    frames: Vec<LogFrame>,
    apps: Vec<AppNode>,
    switches: Vec<SwitchNode>,
    links: Vec<LinkEdge>,
    /// Map from switch_id -> reconstructed state at `cursor`.
    switch_states: HashMap<u32, SwitchState>,
    /// Map from link_id -> failed flag at `cursor`.
    link_failed: HashMap<u32, bool>,
    /// Cursor: the index of the next frame to apply when stepping forward.
    cursor: usize,
    cursor_ns: u64,
    duration_ns: u64,
}

#[wasm_bindgen]
impl LogPlayer {
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8]) -> Result<LogPlayer, JsValue> {
        let frames = sim_log::writer::decode_all(bytes)
            .map_err(|e| JsValue::from_str(&format!("decode: {:?}", e)))?;
        let mut apps = Vec::new();
        let mut switches = Vec::new();
        let mut links = Vec::new();
        let mut duration_ns = 0u64;
        for f in &frames {
            duration_ns = duration_ns.max(f.at_ns);
            match &f.event {
                LogEvent::AppAdded { id, ip, dst_ip } => {
                    apps.push(AppNode { id: *id, ip: *ip, dst_ip: *dst_ip });
                }
                LogEvent::SwitchAdded { id, owner, .. } => {
                    switches.push(SwitchNode {
                        id: *id,
                        owner: *owner,
                        bgp_speaker_ip: None,
                    });
                }
                LogEvent::BgpConfigured { ases } => {
                    for info in ases {
                        if let Some(s) = switches.iter_mut().find(|s| s.id == info.border_switch) {
                            s.bgp_speaker_ip = Some(info.bgp_speaker_ip);
                        }
                    }
                }
                LogEvent::LinkAdded { id, a, a_port, b, b_port, config } => {
                    let (a_kind, a_id) = node_ref_to_kind_id(a);
                    let (b_kind, b_id) = node_ref_to_kind_id(b);
                    links.push(LinkEdge {
                        id: *id,
                        a_kind, a_id, a_port: *a_port,
                        b_kind, b_id, b_port: *b_port,
                        bandwidth_bps: config.bandwidth_bps,
                        latency_ns: config.latency_ns,
                    });
                }
                _ => {}
            }
        }
        let mut switch_states = HashMap::new();
        for s in &switches {
            switch_states.insert(s.id, SwitchState::default());
        }
        Ok(LogPlayer {
            frames,
            apps,
            switches,
            links,
            switch_states,
            link_failed: HashMap::new(),
            cursor: 0,
            cursor_ns: 0,
            duration_ns,
        })
    }

    #[wasm_bindgen(getter)]
    pub fn duration_ns(&self) -> u64 {
        self.duration_ns
    }

    pub fn topology(&self) -> JsValue {
        let t = TopologyOut {
            apps: self.apps.clone(),
            switches: self.switches.clone(),
            links: self.links.clone(),
            duration_ns: self.duration_ns,
        };
        to_js(&t)
    }

    /// Timestamp of the first event strictly after `at_ns`, or
    /// `duration_ns` if none.
    pub fn next_event_ns(&self, at_ns: u64) -> u64 {
        for f in &self.frames {
            if f.at_ns > at_ns {
                return f.at_ns;
            }
        }
        self.duration_ns
    }

    /// Timestamp of the last event strictly before `at_ns`, or 0.
    pub fn prev_event_ns(&self, at_ns: u64) -> u64 {
        let mut best = 0u64;
        for f in &self.frames {
            if f.at_ns >= at_ns {
                break;
            }
            best = f.at_ns;
        }
        best
    }

    /// Move the cursor to `at_ns`. Forward seeks step events; backward
    /// seeks rebuild from scratch.
    pub fn seek(&mut self, at_ns: u64) {
        if at_ns < self.cursor_ns {
            // Reset.
            for s in self.switch_states.values_mut() {
                *s = SwitchState::default();
            }
            self.link_failed.clear();
            self.cursor = 0;
            self.cursor_ns = 0;
        }
        while self.cursor < self.frames.len() && self.frames[self.cursor].at_ns <= at_ns {
            let frame = self.frames[self.cursor].clone();
            self.apply(&frame);
            self.cursor += 1;
            self.cursor_ns = frame.at_ns;
        }
        self.cursor_ns = at_ns;
    }

    /// Compute what's animating in the half-open interval (now-dt, now].
    /// `summary_threshold` is the per-link packet count above which we
    /// emit a `LinkSummary` instead of individual moving packets.
    pub fn frame(
        &self,
        now_ns: u64,
        dt_ns: u64,
        summary_threshold: u32,
        min_visible_ns: u64,
    ) -> JsValue {
        // Visibility window. Real link traversal is often microseconds,
        // way below an animation frame's `dt_ns`, so without padding the
        // dots blink in and out faster than the user can click. We
        // stretch each packet's lifetime to at least `min_visible_ns` of
        // simulated time and add one `dt_ns` of slack so a fast packet
        // is visible for at least one or two wall-clock frames.
        let from_ns = now_ns.saturating_sub(dt_ns);

        // Walk all PacketEgress events. For each one, check whether
        // (now_ns) is within its visibility window.
        let mut per_link: HashMap<u32, Vec<InFlight>> = HashMap::new();
        let mut byte_rate: HashMap<u32, u64> = HashMap::new();
        for f in &self.frames {
            if f.at_ns > now_ns { break; }
            if let LogEvent::PacketEgress { link, packet_id, size_bytes, arrive_at_ns, switch, .. } = f.event {
                let stretched_arrive = arrive_at_ns
                    .max(f.at_ns.saturating_add(min_visible_ns));
                let visible_until = stretched_arrive.saturating_add(dt_ns);
                if visible_until < now_ns {
                    if arrive_at_ns >= from_ns {
                        *byte_rate.entry(link).or_insert(0) += size_bytes;
                    }
                    continue;
                }
                let forward = self.link_endpoint_is_a(link, switch);
                let inflight = InFlight {
                    link,
                    forward,
                    start_ns: f.at_ns,
                    arrive_ns: stretched_arrive,
                    packet_id,
                    size_bytes,
                    kind: 0,
                };
                per_link.entry(link).or_default().push(inflight);
            }
        }

        let mut packets: Vec<MovingPacket> = Vec::new();
        let mut summaries: Vec<LinkSummary> = Vec::new();
        for (link_id, items) in &per_link {
            if items.len() as u32 > summary_threshold {
                let bytes = byte_rate.get(link_id).copied().unwrap_or(0)
                    + items.iter().map(|p| p.size_bytes).sum::<u64>();
                let dt_s = (dt_ns.max(1)) as f64 / 1e9;
                summaries.push(LinkSummary {
                    link: *link_id,
                    packets_per_sec: items.len() as f64 / dt_s,
                    bytes_per_sec: bytes as f64 / dt_s,
                });
            } else {
                for p in items {
                    let span = p.arrive_ns.saturating_sub(p.start_ns).max(1) as f64;
                    let elapsed = now_ns.saturating_sub(p.start_ns) as f64;
                    let mut progress = elapsed / span;
                    if progress < 0.0 { progress = 0.0; }
                    if progress > 1.0 { progress = 1.0; }
                    packets.push(MovingPacket {
                        link: p.link,
                        forward: p.forward,
                        progress,
                        packet_id: p.packet_id,
                        size_bytes: p.size_bytes,
                        kind: p.kind,
                    });
                }
            }
        }

        let link_failed: Vec<u32> = self
            .link_failed
            .iter()
            .filter(|(_, v)| **v)
            .map(|(k, _)| *k)
            .collect();
        let switch_failed: Vec<u32> = self
            .switch_states
            .iter()
            .filter(|(_, s)| s.failed)
            .map(|(k, _)| *k)
            .collect();
        let cpu_failed: Vec<u32> = self
            .switch_states
            .iter()
            .filter(|(_, s)| s.cpu_failed)
            .map(|(k, _)| *k)
            .collect();

        let out = FrameOut { summaries, packets, link_failed, switch_failed, cpu_failed };
        to_js(&out)
    }

    /// Every packet that egressed `link_id` between `from_ns` and
    /// `to_ns` (inclusive). Used when the user clicks a high-density
    /// link summary to drill in. Returns a JS array of
    /// `{ packet_id, size_bytes, at_ns, arrive_at_ns }` objects.
    pub fn inspect_link(&self, link_id: u32, from_ns: u64, to_ns: u64) -> JsValue {
        #[derive(serde::Serialize)]
        struct LinkPacketOut {
            packet_id: u64,
            size_bytes: u64,
            at_ns: u64,
            arrive_at_ns: u64,
        }
        let mut out: Vec<LinkPacketOut> = Vec::new();
        for f in &self.frames {
            if f.at_ns > to_ns { break; }
            if f.at_ns < from_ns { continue; }
            if let LogEvent::PacketEgress { link, packet_id, size_bytes, arrive_at_ns, .. } = f.event {
                if link == link_id {
                    out.push(LinkPacketOut {
                        packet_id,
                        size_bytes,
                        at_ns: f.at_ns,
                        arrive_at_ns,
                    });
                }
            }
        }
        to_js(&out)
    }

    /// Find the most recent `PacketIngress` for `packet_id` at or before
    /// `at_ns`. Used by the JS layer when the user clicks an in-flight
    /// packet dot. Returns `JsValue::NULL` if not found.
    pub fn inspect_packet(&self, packet_id: u64, at_ns: u64) -> JsValue {
        let mut latest: Option<&sim_log::PacketSnapshotW> = None;
        let mut hops: Vec<ObsHop> = Vec::new();
        let mut outcome = 0u8;
        let mut outcome_node = None;
        let mut outcome_kind = None;
        let mut outcome_at_ns = None;
        let mut drop_reason = None;
        for f in &self.frames {
            if f.at_ns > at_ns {
                break;
            }
            match &f.event {
                LogEvent::PacketIngress { switch, port, packet } if packet.id == packet_id => {
                    latest = Some(packet);
                    // The ingress port is what makes the route drawable. A
                    // packet's first hop has no `PacketEgress` of its own
                    // (the simulator skips it for app-originated traffic),
                    // but the first switch's ingress port sits on that very
                    // cable.
                    hops.push(ObsHop {
                        switch: *switch,
                        ingress_port: *port,
                        ingress_link: self.peer_of(*switch, *port).map(|(l, _, _)| l),
                        at_ns: f.at_ns,
                    });
                }
                LogEvent::PacketDelivered { app, packet_id: pid } if *pid == packet_id => {
                    outcome = 1;
                    outcome_node = Some(*app);
                    outcome_kind = Some(0);
                    outcome_at_ns = Some(f.at_ns);
                }
                LogEvent::PacketDropped { at, reason, packet_id: pid } if *pid == packet_id => {
                    let (kind, id) = node_ref_to_kind_id(at);
                    outcome = 2;
                    outcome_node = Some(id);
                    outcome_kind = Some(kind);
                    outcome_at_ns = Some(f.at_ns);
                    drop_reason = Some(format!("{:?}", reason));
                }
                _ => {}
            }
        }
        let p = match latest {
            Some(p) => p,
            None => return JsValue::NULL,
        };
        // The last leg, from the final switch to the app that took it. There
        // is no ingress frame for it, so it has to be looked up by endpoint.
        let outcome_link = match (outcome, outcome_node, hops.last()) {
            (1, Some(app), Some(last)) => self.links.iter().find(|l| {
                (l.a_kind == 1 && l.a_id == last.switch && l.b_kind == 0 && l.b_id == app)
                    || (l.b_kind == 1 && l.b_id == last.switch && l.a_kind == 0 && l.a_id == app)
            }).map(|l| l.id),
            _ => None,
        };
        let out = PacketInspectOut {
            packet_id: p.id,
            kind: p.kind,
            size_bytes: p.size_bytes,
            ip_src: p.ip_src,
            ip_dst: p.ip_dst,
            ip_proto: p.ip_proto,
            ip_ttl: p.ip_ttl,
            label_top: p.label_top,
            label_depth: p.label_depth,
            hops,
            outcome,
            outcome_node,
            outcome_kind,
            outcome_at_ns,
            outcome_link,
            drop_reason,
        };
        to_js(&out)
    }

    /// Return the live state of a switch at the cursor, for the
    /// inspector pane (only called while playback is paused).
    pub fn inspect_switch(&self, switch_id: u32) -> JsValue {
        let st = match self.switch_states.get(&switch_id) {
            Some(s) => s,
            None => return JsValue::NULL,
        };
        let bgp_speaker_ip = self
            .switches
            .iter()
            .find(|s| s.id == switch_id)
            .and_then(|s| s.bgp_speaker_ip);
        // Build a ports list: every link with this switch as one endpoint.
        let mut ports: Vec<PortOut> = Vec::new();
        for l in &self.links {
            let (mine, peer_kind, peer_id, peer_port_raw) =
                if l.a_kind == 1 && l.a_id == switch_id {
                    (l.a_port, l.b_kind, l.b_id, l.b_port)
                } else if l.b_kind == 1 && l.b_id == switch_id {
                    (l.b_port, l.a_kind, l.a_id, l.a_port)
                } else {
                    continue;
                };
            let peer_ip = if peer_kind == 0 {
                self.apps.iter().find(|a| a.id == peer_id).map(|a| a.ip)
            } else {
                self.switches.iter().find(|s| s.id == peer_id).and_then(|s| s.bgp_speaker_ip)
            };
            ports.push(PortOut {
                port: mine,
                link: l.id,
                peer_kind,
                peer_id,
                peer_port: peer_port_raw,
                peer_ip,
            });
        }
        ports.sort_by_key(|p| p.port);
        let program_text = st.program.as_ref()
            .map(format_program)
            .unwrap_or_else(|| "(no program installed)".to_string());
        let tables = st.tables.iter().map(|t| TableOut {
            table_id: t.table_id,
            kind: format!("{:?}", t.kind),
            max_entries: t.max_entries,
            entries: t.entries.iter().map(|e| TableEntryOut {
                id: e.id.0,
                key: e.key,
                prefix_len: e.prefix_len,
                priority: e.priority,
                action: format!("{:?}", e.action),
                egress_port: entry_egress_port(e),
            }).collect(),
        }).collect();
        let registers = st.registers.iter().map(|r| RegOut {
            array_id: r.array_id, size: r.size,
        }).collect();
        let counters = st.counters.iter().map(|c| CounterOut {
            array_id: c.array_id, size: c.size,
        }).collect();
        let out = InspectOut {
            switch: switch_id,
            bgp_speaker_ip,
            ports,
            program_text,
            tables,
            registers,
            counters,
        };
        to_js(&out)
    }

    /// Every switch's forwarding decision for `dst_ip` at the cursor, plus
    /// how the path leaving each one ends.
    ///
    /// Taken together the arrows are the sink tree for `dst_ip`, so this one
    /// call is both "show me the forwarding tables" and "show me every route
    /// to this destination". It reads only folded state — no frame scan — so
    /// it is cheap enough for every repaint, unlike `frame` or
    /// `inspect_packet`.
    ///
    /// One caveat it cannot fix: `apply` replaces a table entry whose id is
    /// reinstalled, while the simulator appends a second copy of it, and the
    /// log records installs that the switch actually rejected as table-full.
    /// For a program that reinstalls an id without deleting it first, what
    /// this returns is what the log says rather than what the data plane
    /// held. `our_switch` deletes first, so it is unaffected.
    pub fn forwarding_view(&self, dst_ip: u32) -> JsValue {
        let key = dst_ip as u64;

        // Pass 1: each switch's own decision, independent of the others.
        let mut hops: HashMap<u32, Hop> = HashMap::new();
        for (sid, st) in &self.switch_states {
            hops.insert(*sid, self.decide(*sid, st, key));
        }

        // Pass 2: classify where each switch's path ends, memoised. Walks
        // share suffixes, so the whole tree costs O(switches) amortised.
        let mut memo: HashMap<u32, (u8, Option<u32>)> = HashMap::new();
        for sid in self.switch_states.keys() {
            self.classify_from(*sid, &hops, &mut memo);
        }

        let mut out: Vec<SwitchFwdOut> = Vec::new();
        for (sid, st) in &self.switch_states {
            let h = &hops[sid];
            let (path_status, hops_to_dst) =
                memo.get(sid).copied().unwrap_or((PATH_TOO_LONG, None));
            out.push(SwitchFwdOut {
                switch: *sid,
                egress_port: h.egress_port,
                link: h.link,
                peer_kind: h.peer_kind,
                peer_id: h.peer_id,
                prefix: h.prefix,
                prefix_len: h.prefix_len,
                entry_id: h.entry_id,
                status: h.local_status.unwrap_or(PATH_OK),
                path_status,
                hops_to_dst,
                changed_ago_ns: st
                    .last_table_change_ns
                    .map(|t| self.cursor_ns.saturating_sub(t)),
            });
        }
        out.sort_by_key(|s| s.switch);
        to_js(&out)
    }
}

impl LogPlayer {
    fn apply(&mut self, frame: &LogFrame) {
        match &frame.event {
            LogEvent::LinkFailed { id } => { self.link_failed.insert(*id, true); }
            LogEvent::LinkRestored { id } => { self.link_failed.insert(*id, false); }
            LogEvent::SwitchFailed { id } => {
                if let Some(s) = self.switch_states.get_mut(id) { s.failed = true; }
            }
            LogEvent::CpuFailed { id } => {
                if let Some(s) = self.switch_states.get_mut(id) { s.cpu_failed = true; }
            }
            LogEvent::ProgramInstalled { switch, program, tables, registers, counters } => {
                let s = self.switch_states.entry(*switch).or_default();
                s.program = Some(program.clone());
                s.tables = tables.clone();
                s.registers = registers.clone();
                s.counters = counters.clone();
                s.cpu_failed = false; // install_program resets cpu state
                // Resolved here, once, because it cannot change without a
                // new program and the forwarding overlay asks every repaint.
                s.route_table = route_table_id(program, tables);
                // Deliberately not a table change: loading a program is not
                // a convergence event, and flashing every switch at t=0
                // would drown out the floods that follow.
            }
            LogEvent::TableEntryInstalled { switch, table, entry } => {
                if let Some(s) = self.switch_states.get_mut(switch) {
                    if let Some(t) = s.tables.iter_mut().find(|t| t.table_id == *table) {
                        // Replace if id already present; otherwise append.
                        if let Some(idx) = t.entries.iter().position(|e| e.id.0 == entry.id.0) {
                            t.entries[idx] = entry.clone();
                        } else {
                            t.entries.push(entry.clone());
                        }
                        s.last_table_change_ns = Some(frame.at_ns);
                    }
                }
            }
            LogEvent::TableEntryDeleted { switch, table, entry_id } => {
                if let Some(s) = self.switch_states.get_mut(switch) {
                    if let Some(t) = s.tables.iter_mut().find(|t| t.table_id == *table) {
                        t.entries.retain(|e| e.id.0 != *entry_id);
                        s.last_table_change_ns = Some(frame.at_ns);
                    }
                }
            }
            _ => {}
        }
    }

    /// The cable on `(switch, port)`, and what is on the far end.
    fn peer_of(&self, switch_id: u32, port: u16) -> Option<(u32, u8, u32)> {
        for l in &self.links {
            if l.a_kind == 1 && l.a_id == switch_id && l.a_port == port {
                return Some((l.id, l.b_kind, l.b_id));
            }
            if l.b_kind == 1 && l.b_id == switch_id && l.b_port == port {
                return Some((l.id, l.a_kind, l.a_id));
            }
        }
        None
    }

    /// What one switch does with a packet for `key`, looking no further than
    /// its own cable. `local_status` is set only for a fault this switch is
    /// itself responsible for.
    fn decide(&self, switch_id: u32, st: &SwitchState, key: u64) -> Hop {
        let blank = |status: u8| Hop {
            egress_port: None,
            link: None,
            peer_kind: None,
            peer_id: None,
            prefix: None,
            prefix_len: None,
            entry_id: None,
            local_status: Some(status),
        };

        // A failed switch forwards nothing, and its stale tables would only
        // draw a route that cannot carry a packet.
        if st.failed {
            return blank(PATH_SWITCH_DOWN);
        }
        let table_id = match st.route_table {
            Some(t) => t,
            None => return blank(PATH_NO_PROGRAM),
        };
        let table = match st.tables.iter().find(|t| t.table_id == table_id) {
            Some(t) => t,
            None => return blank(PATH_NO_PROGRAM),
        };
        // No matching entry, or one that punts or drops rather than
        // forwarding: either way the packet goes no further.
        let entry = match lookup_entry(table, key) {
            Some(e) => e,
            None => return blank(PATH_BLACKHOLE),
        };
        let port = match entry_egress_port(entry) {
            Some(p) => p,
            None => return blank(PATH_BLACKHOLE),
        };

        let mut hop = Hop {
            egress_port: Some(port),
            link: None,
            peer_kind: None,
            peer_id: None,
            prefix: Some(entry.key as u32),
            prefix_len: Some(entry.prefix_len),
            entry_id: Some(entry.id.0),
            local_status: None,
        };
        match self.peer_of(switch_id, port) {
            // An egress port with no cable behind it drops just as surely as
            // no entry at all.
            None => hop.local_status = Some(PATH_BLACKHOLE),
            Some((link, peer_kind, peer_id)) => {
                hop.link = Some(link);
                hop.peer_kind = Some(peer_kind);
                hop.peer_id = Some(peer_id);
                // A route still pointing into a cut cable is the signature
                // of the window before reconvergence.
                if self.link_failed.get(&link).copied().unwrap_or(false) {
                    hop.local_status = Some(PATH_LINK_DOWN);
                } else if peer_kind == 1
                    && self.switch_states.get(&peer_id).is_some_and(|s| s.failed)
                {
                    // Forwarding into a switch that is down is the same kind
                    // of fault as forwarding into a cut cable, and this is
                    // the last switch with any say in it. Judging it here
                    // keeps every verdict about one switch's own egress in
                    // one place.
                    hop.local_status = Some(PATH_SWITCH_DOWN);
                }
            }
        }
        hop
    }

    /// Resolve where the path out of `start` ends, filling `memo` for every
    /// switch walked on the way. Later calls stop early on a memo hit, so
    /// classifying the whole network costs O(switches) amortised.
    fn classify_from(
        &self,
        start: u32,
        hops: &HashMap<u32, Hop>,
        memo: &mut HashMap<u32, (u8, Option<u32>)>,
    ) {
        if memo.contains_key(&start) {
            return;
        }
        // Only switches that hand the packet on to *another switch* go in
        // `chain`; anything that settles the outcome itself is recorded in
        // `memo` and ends the walk.
        let mut chain: Vec<u32> = Vec::new();
        let mut cur = start;
        let resolved: Option<(u8, Option<u32>)> = loop {
            if let Some(&r) = memo.get(&cur) {
                break Some(r);
            }
            if chain.contains(&cur) {
                // A cycle. Every switch walked to get here feeds it, so none
                // of them delivers — the ones before the cycle included.
                for w in &chain {
                    memo.insert(*w, (PATH_LOOP, None));
                }
                break None;
            }
            if chain.len() as u32 >= MAX_PATH_HOPS {
                for w in &chain {
                    memo.insert(*w, (PATH_TOO_LONG, None));
                }
                break None;
            }
            let h = match hops.get(&cur) {
                Some(h) => h,
                None => break Some((PATH_NO_PROGRAM, None)),
            };
            if let Some(st) = h.local_status {
                memo.insert(cur, (st, None));
                break Some((st, None));
            }
            match h.peer_kind {
                // The cable ends at the destination's own app: arrived, one
                // link away.
                Some(0) => {
                    let r = (PATH_OK, Some(1));
                    memo.insert(cur, r);
                    break Some(r);
                }
                // On to the next switch. `decide` has already ruled out a
                // cut cable and a dead neighbour, so this hop is carriable.
                Some(1) => {
                    let peer = match h.peer_id {
                        Some(p) => p,
                        None => break Some((PATH_BLACKHOLE, None)),
                    };
                    chain.push(cur);
                    cur = peer;
                }
                _ => break Some((PATH_BLACKHOLE, None)),
            }
        };

        // Walk back up the chain, one more link to the destination at each
        // step. A non-OK terminal has no hop count, and every switch feeding
        // into it inherits the fault — which is what makes the whole broken
        // subtree visible at once.
        if let Some((status, hops_at_cur)) = resolved {
            let mut h = hops_at_cur;
            for w in chain.iter().rev() {
                h = h.map(|n| n + 1);
                memo.insert(*w, (status, h));
            }
        }
    }

    fn link_endpoint_is_a(&self, link_id: u32, switch_id: u32) -> bool {
        if let Some(l) = self.links.iter().find(|l| l.id == link_id) {
            l.a_kind == 1 && l.a_id == switch_id
        } else {
            true
        }
    }
}

fn node_ref_to_kind_id(n: &NodeRefW) -> (u8, u32) {
    match n {
        NodeRefW::App(id) => (0, *id),
        NodeRefW::Switch(id) => (1, *id),
    }
}

// Pretty-printer for TinyVM programs. Mirrors the text format the
// simulator already uses, so the inspector is readable.
fn format_program(p: &switch_program_types::TinyProgramW) -> String {
    use switch_program_types::InstrW as I;
    let mut s = String::new();
    for stage in &p.stages {
        s.push_str(&format!(
            "stage alu={} mem={}\n",
            stage.max_alu_ops, stage.max_memory_accesses
        ));
        for instr in &stage.instrs {
            s.push_str("    ");
            match instr {
                I::LoadField { dst, field } => {
                    s.push_str(&format!("load    r{}, {:?}\n", dst.0, field));
                }
                I::StoreField { field, src } => {
                    s.push_str(&format!("store   {:?}, r{}\n", field, src.0));
                }
                I::LoadMeta { dst, key } => {
                    s.push_str(&format!("loadm   r{}, m{}\n", dst.0, key.0));
                }
                I::StoreMeta { key, src } => {
                    s.push_str(&format!("storem  m{}, r{}\n", key.0, src.0));
                }
                I::Const { dst, value } => {
                    s.push_str(&format!("const   r{}, {}\n", dst.0, value));
                }
                I::Add { dst, a, b } => s.push_str(&format!("add     r{}, r{}, r{}\n", dst.0, a.0, b.0)),
                I::Sub { dst, a, b } => s.push_str(&format!("sub     r{}, r{}, r{}\n", dst.0, a.0, b.0)),
                I::And { dst, a, b } => s.push_str(&format!("and     r{}, r{}, r{}\n", dst.0, a.0, b.0)),
                I::Or  { dst, a, b } => s.push_str(&format!("or      r{}, r{}, r{}\n", dst.0, a.0, b.0)),
                I::Xor { dst, a, b } => s.push_str(&format!("xor     r{}, r{}, r{}\n", dst.0, a.0, b.0)),
                I::Eq  { dst, a, b } => s.push_str(&format!("eq      r{}, r{}, r{}\n", dst.0, a.0, b.0)),
                I::Lt  { dst, a, b } => s.push_str(&format!("lt      r{}, r{}, r{}\n", dst.0, a.0, b.0)),
                I::TableLookup { table_id, key_reg, result_meta } => {
                    s.push_str(&format!("table   t{}, r{} -> m{}\n", table_id.0, key_reg.0, result_meta.0));
                }
                I::RegisterRead { array, index, dst } => {
                    s.push_str(&format!("rread   a{}[r{}] -> r{}\n", array.0, index.0, dst.0));
                }
                I::RegisterWrite { array, index, src } => {
                    s.push_str(&format!("rwrite  a{}[r{}], r{}\n", array.0, index.0, src.0));
                }
                I::CounterAdd { counter, index, value } => {
                    s.push_str(&format!("counter c{}[r{}], r{}\n", counter.0, index.0, value.0));
                }
                I::BranchIf { cond, target } => s.push_str(&format!("bif     r{} -> {}\n", cond.0, target)),
                I::Drop => s.push_str("drop\n"),
                I::Punt { reason } => s.push_str(&format!("punt    {:?}\n", reason)),
                I::SetEgress { port } => s.push_str(&format!("egress  {}\n", port.0)),
                I::SetQueue { queue } => s.push_str(&format!("queue   {}\n", queue.0)),
                I::Recirculate => s.push_str("recirc\n"),
                I::Noop => s.push_str("noop\n"),
                I::PushLabel { label } => s.push_str(&format!("push_label {}\n", label)),
                I::PopLabel => s.push_str("pop_label\n"),
                I::SwapLabel { label } => s.push_str(&format!("swap_label {}\n", label)),
                I::MarkTrace => s.push_str("mark_trace\n"),
            }
        }
    }
    s
}

// --------------------------------------------------------------- tests
//
// `viewer/` is its own workspace, so these do not run under a plain
// `cargo test` at the repo root:
//
//     cargo test --manifest-path viewer/Cargo.toml
//
// They drive the plain-Rust helpers rather than the `#[wasm_bindgen]`
// methods, which need a JS context to serialize into.

#[cfg(test)]
mod tests {
    use super::*;

    fn egress_entry(id: u64, key: u32, prefix_len: u8, port: u16) -> wire::TableEntryW {
        wire::TableEntryW {
            id: wire::EntryIdW(id),
            key: key as u64,
            prefix_len,
            priority: 0,
            action: wire::TableActionW::SetEgress {
                port: wire::PortIdW(port),
            },
        }
    }

    fn lpm_table(table_id: u32, entries: Vec<wire::TableEntryW>) -> sim_log::TableSnapshotW {
        sim_log::TableSnapshotW {
            table_id,
            kind: wire::MatchKindW::Lpm,
            max_entries: 1024,
            entries,
        }
    }

    const IP: u32 = 0x0a00_0201; // 10.0.2.1

    #[test]
    fn longest_prefix_wins_over_arrival_order() {
        // The simulator sorts on install and takes the first hit; our fold
        // keeps log order, so a /8 that arrived first must still lose to a
        // /24 that arrived later.
        let t = lpm_table(
            2,
            vec![
                egress_entry(1, 0x0a00_0000, 8, 9),
                egress_entry(2, 0x0a00_0200, 24, 3),
                egress_entry(3, 0x0a00_0000, 16, 7),
            ],
        );
        let hit = lookup_entry(&t, IP as u64).expect("should match");
        assert_eq!(hit.prefix_len, 24);
        assert_eq!(entry_egress_port(hit), Some(3));
    }

    #[test]
    fn priority_breaks_a_prefix_length_tie() {
        let mut a = egress_entry(1, 0x0a00_0200, 24, 3);
        let mut b = egress_entry(2, 0x0a00_0200, 24, 4);
        a.priority = 1;
        b.priority = 5;
        let t = lpm_table(2, vec![a, b]);
        assert_eq!(entry_egress_port(lookup_entry(&t, IP as u64).unwrap()), Some(4));
    }

    #[test]
    fn prefix_len_zero_matches_everything_and_32_is_exact() {
        let t = lpm_table(2, vec![egress_entry(1, 0, 0, 1)]);
        assert!(lookup_entry(&t, 0xdead_beef).is_some());

        let t = lpm_table(2, vec![egress_entry(1, IP, 32, 1)]);
        assert!(lookup_entry(&t, IP as u64).is_some());
        assert!(lookup_entry(&t, IP as u64 + 1).is_none());

        // >= 32 is clamped to an exact 32-bit match, not a wider mask.
        let t = lpm_table(2, vec![egress_entry(1, IP, 40, 1)]);
        assert!(lookup_entry(&t, IP as u64).is_some());
        assert!(lookup_entry(&t, IP as u64 + 1).is_none());
    }

    #[test]
    fn non_egress_actions_do_not_forward() {
        let punt = wire::TableEntryW {
            id: wire::EntryIdW(1),
            key: 0,
            prefix_len: 0,
            priority: 0,
            action: wire::TableActionW::Punt {
                reason: wire::PuntReasonW::NoRoute,
            },
        };
        assert_eq!(entry_egress_port(&punt), None);
    }

    /// A two-stage program shaped like `our_switch`: protocol in an exact
    /// table, destination in an LPM table. Only the second forwards.
    fn two_stage_program() -> wire::TinyProgramW {
        wire::TinyProgramW {
            stages: vec![
                wire::StageProgramW {
                    instrs: vec![
                        wire::InstrW::LoadField {
                            dst: wire::RegW(0),
                            field: wire::PacketFieldW::IpProto,
                        },
                        wire::InstrW::TableLookup {
                            table_id: wire::TableIdW(1),
                            key_reg: wire::RegW(0),
                            result_meta: wire::MetaKeyW(0),
                        },
                    ],
                    max_alu_ops: 4,
                    max_memory_accesses: 1,
                },
                wire::StageProgramW {
                    instrs: vec![
                        wire::InstrW::LoadField {
                            dst: wire::RegW(1),
                            field: wire::PacketFieldW::IpDst,
                        },
                        wire::InstrW::TableLookup {
                            table_id: wire::TableIdW(2),
                            key_reg: wire::RegW(1),
                            result_meta: wire::MetaKeyW(1),
                        },
                    ],
                    max_alu_ops: 4,
                    max_memory_accesses: 1,
                },
            ],
        }
    }

    #[test]
    fn route_table_is_the_one_keyed_on_ip_dst() {
        let tables = vec![
            sim_log::TableSnapshotW {
                table_id: 1,
                kind: wire::MatchKindW::Exact,
                max_entries: 8,
                entries: vec![],
            },
            lpm_table(2, vec![]),
        ];
        assert_eq!(route_table_id(&two_stage_program(), &tables), Some(2));
    }

    #[test]
    fn route_table_ignores_a_register_ip_dst_was_overwritten_in() {
        // r0 holds ip_dst, then gets clobbered by a constant before the
        // lookup. That lookup is not a forwarding decision.
        let p = wire::TinyProgramW {
            stages: vec![wire::StageProgramW {
                instrs: vec![
                    wire::InstrW::LoadField {
                        dst: wire::RegW(0),
                        field: wire::PacketFieldW::IpDst,
                    },
                    wire::InstrW::Const {
                        dst: wire::RegW(0),
                        value: 89,
                    },
                    wire::InstrW::TableLookup {
                        table_id: wire::TableIdW(1),
                        key_reg: wire::RegW(0),
                        result_meta: wire::MetaKeyW(0),
                    },
                ],
                max_alu_ops: 4,
                max_memory_accesses: 1,
            }],
        };
        // Falls back to the first LPM table rather than trusting table 1.
        let tables = vec![
            sim_log::TableSnapshotW {
                table_id: 1,
                kind: wire::MatchKindW::Exact,
                max_entries: 8,
                entries: vec![],
            },
            lpm_table(7, vec![]),
        ];
        assert_eq!(route_table_id(&p, &tables), Some(7));
    }

    // ---- path walk ----

    /// A line of switches, each linked to the next, with app 0 hanging off
    /// the last one. Port `n` on a switch faces switch `n`; port 100 faces
    /// the app. Entries are supplied per switch as `(prefix_len, port)`.
    fn line_player(n: u32, routes: &[(u32, Option<(u8, u16)>)]) -> LogPlayer {
        let mut links = Vec::new();
        for i in 0..n.saturating_sub(1) {
            links.push(LinkEdge {
                id: i,
                a_kind: 1,
                a_id: i,
                a_port: (i + 1) as u16,
                b_kind: 1,
                b_id: i + 1,
                b_port: i as u16,
                bandwidth_bps: 1_000_000,
                latency_ns: 1_000,
            });
        }
        // The app sits on the last switch, port 100.
        links.push(LinkEdge {
            id: 1000,
            a_kind: 1,
            a_id: n - 1,
            a_port: 100,
            b_kind: 0,
            b_id: 0,
            b_port: 0,
            bandwidth_bps: 1_000_000,
            latency_ns: 1_000,
        });

        let mut switch_states = HashMap::new();
        for i in 0..n {
            let entries = routes
                .iter()
                .find(|(s, _)| *s == i)
                .and_then(|(_, r)| *r)
                .map(|(plen, port)| vec![egress_entry(1, IP & !0xff, plen, port)])
                .unwrap_or_default();
            switch_states.insert(
                i,
                SwitchState {
                    program: Some(two_stage_program()),
                    tables: vec![lpm_table(2, entries)],
                    route_table: Some(2),
                    ..Default::default()
                },
            );
        }

        LogPlayer {
            frames: Vec::new(),
            apps: vec![AppNode { id: 0, ip: IP, dst_ip: 0 }],
            switches: (0..n)
                .map(|id| SwitchNode { id, owner: None, bgp_speaker_ip: None })
                .collect(),
            links,
            switch_states,
            link_failed: HashMap::new(),
            cursor: 0,
            cursor_ns: 0,
            duration_ns: 0,
        }
    }

    /// Run both passes of `forwarding_view` without the JS serialization.
    fn walk(p: &LogPlayer) -> (HashMap<u32, Hop>, HashMap<u32, (u8, Option<u32>)>) {
        let mut hops = HashMap::new();
        for (sid, st) in &p.switch_states {
            hops.insert(*sid, p.decide(*sid, st, IP as u64));
        }
        let mut memo = HashMap::new();
        for sid in p.switch_states.keys() {
            p.classify_from(*sid, &hops, &mut memo);
        }
        (hops, memo)
    }

    #[test]
    fn a_converged_line_delivers_and_counts_hops_down() {
        // S0 -> S1 -> S2 -> app. Hop counts are links to the destination.
        let p = line_player(3, &[
            (0, Some((24, 1))),
            (1, Some((24, 2))),
            (2, Some((24, 100))),
        ]);
        let (_, memo) = walk(&p);
        assert_eq!(memo[&2], (PATH_OK, Some(1)));
        assert_eq!(memo[&1], (PATH_OK, Some(2)));
        assert_eq!(memo[&0], (PATH_OK, Some(3)));
    }

    #[test]
    fn a_blackhole_is_local_to_the_switch_that_has_no_entry() {
        // S2 has no route. S0 and S1 are locally fine but lead nowhere.
        let p = line_player(3, &[(0, Some((24, 1))), (1, Some((24, 2))), (2, None)]);
        let (hops, memo) = walk(&p);
        assert_eq!(memo[&2].0, PATH_BLACKHOLE);
        assert_eq!(memo[&1].0, PATH_BLACKHOLE);
        assert_eq!(memo[&0].0, PATH_BLACKHOLE);
        // ... and the culprit is distinguishable: only S2 is at fault.
        assert_eq!(hops[&2].local_status, Some(PATH_BLACKHOLE));
        assert_eq!(hops[&1].local_status, None);
        assert_eq!(hops[&0].local_status, None);
        // A path that does not arrive has no hop count.
        assert_eq!(memo[&0].1, None);
    }

    #[test]
    fn a_two_switch_loop_marks_both_and_everything_feeding_it() {
        // S1 -> S2 -> S1. S0 feeds the loop.
        let p = line_player(3, &[
            (0, Some((24, 1))),
            (1, Some((24, 2))),
            (2, Some((24, 1))),
        ]);
        let (_, memo) = walk(&p);
        assert_eq!(memo[&1].0, PATH_LOOP);
        assert_eq!(memo[&2].0, PATH_LOOP);
        assert_eq!(memo[&0].0, PATH_LOOP, "a switch feeding a loop never delivers");
    }

    #[test]
    fn a_route_into_a_cut_cable_is_link_down() {
        let mut p = line_player(3, &[
            (0, Some((24, 1))),
            (1, Some((24, 2))),
            (2, Some((24, 100))),
        ]);
        p.link_failed.insert(1, true); // the S1<->S2 cable
        let (hops, memo) = walk(&p);
        assert_eq!(hops[&1].local_status, Some(PATH_LINK_DOWN));
        assert_eq!(memo[&1].0, PATH_LINK_DOWN);
        assert_eq!(memo[&0].0, PATH_LINK_DOWN);
        // S2 still routes to its own app and is unaffected.
        assert_eq!(memo[&2], (PATH_OK, Some(1)));
    }

    #[test]
    fn a_dead_next_hop_is_switch_down() {
        let mut p = line_player(3, &[
            (0, Some((24, 1))),
            (1, Some((24, 2))),
            (2, Some((24, 100))),
        ]);
        p.switch_states.get_mut(&2).unwrap().failed = true;
        let (hops, memo) = walk(&p);
        assert_eq!(hops[&1].local_status, Some(PATH_SWITCH_DOWN));
        assert_eq!(memo[&0].0, PATH_SWITCH_DOWN);
        // The dead switch reports itself down rather than its stale table.
        assert_eq!(memo[&2].0, PATH_SWITCH_DOWN);
    }

    #[test]
    fn an_egress_port_with_no_cable_is_a_blackhole() {
        let p = line_player(2, &[(0, Some((24, 77))), (1, Some((24, 100)))]);
        let (hops, memo) = walk(&p);
        assert_eq!(hops[&0].local_status, Some(PATH_BLACKHOLE));
        assert_eq!(hops[&0].link, None);
        assert_eq!(memo[&0].0, PATH_BLACKHOLE);
    }

    #[test]
    fn a_switch_with_no_program_reports_no_program() {
        let mut p = line_player(2, &[(0, Some((24, 1))), (1, Some((24, 100)))]);
        let s = p.switch_states.get_mut(&1).unwrap();
        s.program = None;
        s.route_table = None;
        let (_, memo) = walk(&p);
        assert_eq!(memo[&1].0, PATH_NO_PROGRAM);
        assert_eq!(memo[&0].0, PATH_NO_PROGRAM);
    }
}
