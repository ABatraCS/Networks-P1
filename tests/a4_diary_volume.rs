//! How many diary bytes our switches write in a practice run with failures.
//! The simulator drops `log_write` outside harness worlds, so each of our
//! controllers is wrapped to keep its writes before they are dispatched.
//! Run with --nocapture for the per-switch table; set A4_DIARY_TEXT=<path>
//! to also save the writes as the website's log text for a4_diary. The
//! website's escaping and 65,536-byte raw cap are modelled in common/.
#![cfg(feature = "wasm")]

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    path::PathBuf,
    process::Command,
    rc::Rc,
    time::Duration,
};

use competitive_net_sim::{
    a4::{
        self, Agreement,
        meter::Reading,
        policy::{Policy, WasmPolicy},
    },
    controller::{ControllerAction, LinkEvent, NoopController, PortDrops, PuntEvent, SwitchController},
    sim::Simulator,
    types::{OwnerId, SimTime, SwitchId},
    wasm::WasmLimits,
    world::World,
};

#[path = "common/website_log.rs"]
mod website_log;

const OUR_AS: u32 = 1;
const RUN_S: u64 = 30;
/// A practice run on the website lasts 10 s; the switch writes every 500 ms (`PERIOD_NS`).
const PRACTICE_S: u64 = 10;
/// Snapshots a switch must have written by then (0.5 s to 9.5 s; the one due at 10 s is too late to count).
const SNAPSHOTS_BY_PRACTICE_END: usize = 19;
const WINDOW_MS: u64 = 250;
/// Each failure lasts this long, one every FAIL_EVERY_S from 2 s on.
const FAIL_FOR_S: u64 = 2;
const FAIL_EVERY_S: u64 = 5;

fn build(crate_dir: &str, name: &str) -> Vec<u8> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(crate_dir);
    let mut cmd = Command::new(env!("CARGO"));
    // Cargo's enclosing test environment must not redirect a standalone crate.
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") {
            cmd.env_remove(key);
        }
    }
    let status = cmd
        .args(["build", "--offline", "--locked", "--release", "--target", "wasm32-unknown-unknown"])
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(dir.join("target"))
        .status()
        .expect("build WASM fixture");
    assert!(status.success(), "could not build {crate_dir}");
    std::fs::read(dir.join(format!("target/wasm32-unknown-unknown/release/{name}.wasm"))).unwrap()
}

/// Every write in call order: (t_ms, switch, bytes).
type Writes = Rc<RefCell<Vec<(u64, u32, Vec<u8>)>>>;

/// Trace-reply bytes punted to each switch.
type ReplyBytes = Rc<RefCell<BTreeMap<u32, u64>>>;

/// What the simulator knows and the switches do not.
struct Truth {
    readings: BTreeMap<(u32, u32, u32, u8), Reading>,
    /// Bytes every AS 1 egress port started sending.
    link_bytes: u64,
    reply_bytes: u64,
}

/// Passes every call through, keeping a copy of each `log_write`.
struct Tally {
    switch: u32,
    replies: ReplyBytes,
    inner: Box<dyn SwitchController>,
    writes: Writes,
    /// Link events carry no time; they reuse the last callback's.
    now: Cell<SimTime>,
}

impl Tally {
    fn keep(&self, now: Option<SimTime>, actions: Vec<ControllerAction>) -> Vec<ControllerAction> {
        if let Some(now) = now {
            self.now.set(now);
        }
        let t_ms = self.now.get().as_millis() as u64;
        for a in &actions {
            if let ControllerAction::LogWrite { bytes } = a {
                self.writes.borrow_mut().push((t_ms, self.switch, bytes.clone()));
            }
        }
        actions
    }
}

impl SwitchController for Tally {
    fn on_punt(&mut self, event: PuntEvent) -> Vec<ControllerAction> {
        let now = event.now;
        if event.reason == competitive_net_sim::packet::PuntReason::Custom(0xffff_fffe) && event.packet.ip_proto == 254 {
            *self.replies.borrow_mut().entry(self.switch).or_default() += event.packet.size_bytes;
        }
        let out = self.inner.on_punt(event);
        self.keep(Some(now), out)
    }
    fn on_timer(&mut self, now: SimTime) -> Vec<ControllerAction> {
        let out = self.inner.on_timer(now);
        self.keep(Some(now), out)
    }
    fn on_link_event(&mut self, event: LinkEvent) -> Vec<ControllerAction> {
        let out = self.inner.on_link_event(event);
        self.keep(None, out)
    }
    fn on_timer_with_drops(&mut self, now: SimTime, drops: Vec<PortDrops>) -> Vec<ControllerAction> {
        let out = self.inner.on_timer_with_drops(now, drops);
        self.keep(Some(now), out)
    }
    fn on_timer_observed(
        &mut self,
        now: SimTime,
        drops: Vec<PortDrops>,
        counters: Vec<switch_program_types::CounterSnapshotW>,
    ) -> Vec<ControllerAction> {
        let out = self.inner.on_timer_observed(now, drops, counters);
        self.keep(Some(now), out)
    }
    fn failure(&self) -> Option<String> {
        self.inner.failure()
    }
}

/// Every AS runs our program, peering with AS 1's neighbours so borders
/// are probed and statuses flood.
fn run_practice(candidate: &[u8]) -> (World, Writes, Truth) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("worlds/practice/practice.toml");
    let mut world = World::load(&path).unwrap();
    let owner: BTreeMap<u32, u32> = world.switches.iter().map(|s| (s.id, s.as_id)).collect();
    // Meter epochs as long as the sample windows, so the meter can be cut to the windows a class was sampled in.
    world.a4.as_mut().unwrap().epoch_ms = WINDOW_MS;
    let spec = world.a4.as_ref().unwrap().clone();
    let neighbours: std::collections::BTreeSet<u32> = world
        .links
        .iter()
        .filter_map(|l| match (owner.get(&l.a), owner.get(&l.b)) {
            (Some(&OUR_AS), Some(&o)) | (Some(&o), Some(&OUR_AS)) if o != OUR_AS && o != spec.tier1_as => Some(o),
            _ => None,
        })
        .collect();
    for &peer in &neighbours {
        world.a4.as_mut().unwrap().agreements.push(Agreement {
            kind: "peer".into(),
            a: OUR_AS,
            b: peer,
            program: String::new(),
            terms: BTreeMap::new(),
            max: 1000.0,
            ..Default::default()
        });
    }
    let tier1 = build("examples/a4_tier1", "a4_tier1");
    let mut sim = Simulator::new();
    let handles = world.build_with_load(&mut sim, 1.0).unwrap();
    let policy = WasmPolicy::new(candidate).unwrap().unwrap();
    let mut policies: BTreeMap<u32, Box<dyn Policy>> = spec
        .ases
        .iter()
        .map(|a| (a.id, Box::new(policy.clone()) as Box<dyn Policy>))
        .collect();
    let routing = a4::prepare(&world, &handles, &mut sim, &mut policies).unwrap();
    assert!(routing.settled && routing.failed.is_empty(), "routing: {:?}", routing.failed);
    let limits = WasmLimits {
        fuel_per_call: 400_000_000,
        max_output_bytes: 1 << 20,
        max_table_entries: 1 << 16,
        ..Default::default()
    };
    for a in &spec.ases {
        let mut limits = limits.clone();
        if let Some(n) = a.memory_bytes {
            limits.max_memory_bytes = n;
        }
        sim.install_program(OwnerId::new(a.id), candidate, limits).unwrap();
    }
    sim.install_program(OwnerId::new(spec.tier1_as), &tier1, limits).unwrap();
    let writes: Writes = Rc::default();
    let replies: ReplyBytes = Rc::default();
    for s in world.switches.iter().filter(|s| s.as_id != spec.tier1_as) {
        let switch = sim.switches.get_mut(&SwitchId::new(s.id)).unwrap();
        let inner = std::mem::replace(&mut switch.controller, Box::new(NoopController));
        switch.controller = Box::new(Tally {
            switch: s.id,
            replies: replies.clone(),
            inner,
            writes: writes.clone(),
            now: Cell::new(Duration::ZERO),
        });
    }
    let mut ids: Vec<_> = world.switches.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    for id in ids {
        sim.schedule_controller_timer(SwitchId::new(id), Duration::ZERO);
    }
    // AS 1's internal and border links (not Tier-1), alternating so both
    // kinds fail within a short practice run.
    let (internal, border): (Vec<_>, Vec<_>) = world
        .links
        .iter()
        .filter(|l| {
            let ours = [l.a, l.b].iter().any(|s| owner.get(s) == Some(&OUR_AS));
            let tier1 = [l.a, l.b].iter().any(|s| owner.get(s) == Some(&spec.tier1_as));
            ours && !tier1 && owner.contains_key(&l.a) && owner.contains_key(&l.b)
        })
        .map(|l| (owner[&l.a] == owner[&l.b], handles.links[&(l.a, l.b)]))
        .partition(|(is_internal, _)| *is_internal);
    let targets: Vec<_> = (0..internal.len().max(border.len()))
        .flat_map(|i| [internal.get(i), border.get(i)])
        .flatten()
        .map(|(_, link)| *link)
        .collect();
    let mut t = 2;
    for link in targets.iter().cycle().take(((RUN_S - 2) / FAIL_EVERY_S) as usize) {
        sim.run_until(Duration::from_secs(t));
        sim.fail_link(*link);
        sim.run_until(Duration::from_secs(t + FAIL_FOR_S));
        sim.restore_link(*link);
        t += FAIL_EVERY_S;
    }
    sim.run_until(Duration::from_secs(RUN_S));
    for (id, switch) in &sim.switches {
        assert!(switch.controller.failure().is_none(), "switch {id:?}: {:?}", switch.controller.failure());
    }
    let link_bytes = sim
        .switches
        .iter()
        .filter(|(id, _)| owner.get(&id.raw()) == Some(&OUR_AS))
        .flat_map(|(_, switch)| switch.egress.iter().map(|e| e.bytes_sent))
        .sum();
    let reply_bytes = replies.borrow().iter().filter(|(s, _)| owner.get(s) == Some(&OUR_AS)).map(|(_, n)| n).sum();
    let readings = sim.a4_meter.as_ref().expect("the A4 world has a meter").readings.clone();
    (world, writes, Truth { readings, link_bytes, reply_bytes })
}

#[test]
fn diaries_reserve_routes_and_decode_as_format_7_through_repeated_failures() {
    let candidate = std::env::var_os("A4_TEST_PROGRAM")
        .map(|path| std::fs::read(path).expect("read A4_TEST_PROGRAM"))
        .unwrap_or_else(|| build("examples/a4_switch", "a4_switch"));
    let (world, writes, _) = run_practice(&candidate);
    let writes = writes.borrow();
    let ours: Vec<u32> = world.switches.iter().filter(|s| s.as_id == OUR_AS).map(|s| s.id).collect();
    let mut website = website_log::Website::new(website_log::CAP_BYTES);
    writes.iter().filter(|(_, s, _)| ours.contains(s)).for_each(|(t, s, b)| website.write(*t, *s, b));
    eprintln!("AS raw bytes kept: {} of {}", website.raw_bytes(), website_log::CAP_BYTES);
    let website_text = website.finish();
    assert!(!website_text.ends_with(b"later writes dropped\n"), "the AS hit the website's cap");
    let text_path = std::env::var_os("A4_DIARY_TEXT").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a4_diary_volume.log")
    });
    std::fs::write(&text_path, website_text).expect("write the website log text");
    let headers = decode_headers(&text_path);
    assert_eq!(headers.len(), ours.len(), "one decoded header per switch: {headers:?}");
    assert!(headers.iter().all(|h| h.contains("version=7")), "format 7: {headers:?}");
    assert!(headers.iter().all(|h| h.contains("every=1/1/1/1")), "packets per sample for web, video, calls, trading: {headers:?}");
    let snapshot_bytes: usize = writes.iter()
        .filter(|(_, s, b)| ours.contains(s) && [14, 15, 22].contains(&b[0]))
        .map(|(_, _, b)| b.len()).sum();
    let share = (website_log::CAP_BYTES - snapshot_bytes) / ours.len();
    eprintln!("switch writes raw   esc    B/s   header link border period routes offer selfck cover full  (share {share} B, {RUN_S} s)");
    for &id in &ours {
        let w: Vec<_> = writes.iter().filter(|(_, s, _)| *s == id).collect();
        let kinds = |ks: &[u8]| w.iter().filter(|(_, _, b)| ks.contains(&b[0])).count();
        let bytes: usize = w.iter().map(|(_, _, b)| b.len()).sum();
        let escaped: usize = w.iter().map(|(_, _, b)| website_log::escape(b).len()).sum();
        eprintln!(
            "{id:>6} {:>6} {bytes:>6} {escaped:>5} {:>5.1} {:>6} {:>4} {:>6} {:>6} {:>5} {:>6} {:>6} {:>6} {:>4}",
            w.len(),
            bytes as f64 / RUN_S as f64,
            kinds(&[0]),
            kinds(&[1]),
            kinds(&[2]),
            kinds(&[3, 5, 6, 18, 19]),
            kinds(&[7]),
            kinds(&[14, 15]),
            kinds(&[12]),
            kinds(&[20]),
            kinds(&[4])
        );
        assert_eq!(kinds(&[0]), 1, "switch {id} writes one header");
        let marker = |scope: u8| w.iter().filter(|(_, _, b)| b[0] == 4 && b[1] == scope).count();
        assert_eq!(marker(1), 0, "switch {id} spent its whole share");
        assert!(marker(0) <= 1, "switch {id} stops its periodic records once");
        let stopped_s = w.iter().find(|(_, _, b)| b[0] == 4 && b[1] == 0).map(|(t, _, _)| *t as f64 / 1000.0);
        eprintln!("switch {id} periodic records stopped at {stopped_s:?} s");
        assert!(kinds(&[12]) >= 1 && kinds(&[20]) >= 1, "switch {id} writes its selfcheck and coverage");
        let offered = if Some(&id) == ours.iter().min() { 2 } else { 0 };
        assert_eq!(kinds(&[14, 15]), offered, "only the lowest switch offers its routes and ports, once");
        assert_eq!(kinds(&[22]), if offered == 2 { 1 } else { 0 }, "one snapshot manifest");
        let share = share + if offered == 2 { snapshot_bytes } else { 0 };
        assert!(bytes <= share, "switch {id} stored {bytes} of {share} raw B");
        // A short practice run on the website lasts 5 s (8 s with a landslide).
        let upto = |end_s: u64| -> (usize, usize) {
            let part: Vec<_> = w.iter().filter(|(t, _, _)| *t <= end_s * 1000).collect();
            let times: std::collections::BTreeSet<u64> =
                part.iter().filter(|(_, _, b)| [3, 5, 6, 16, 17, 18, 19].contains(&b[0])).map(|(t, _, _)| *t).collect();
            (part.iter().map(|(_, _, b)| b.len()).sum(), times.len())
        };
        let mut by_kind: BTreeMap<u8, (usize, usize)> = BTreeMap::new();
        for (_, _, b) in w.iter() {
            let e = by_kind.entry(b[0]).or_default();
            e.0 += 1;
            e.1 += b.len();
        }
        eprintln!("switch {id} raw bytes by kind (writes, bytes): {by_kind:?}");
        let (b5, n5) = upto(5);
        let (b10, n10) = upto(PRACTICE_S);
        let (b30, n30) = upto(RUN_S);
        eprintln!("switch {id} raw bytes / snapshots: after 5 s {b5} / {n5}, after 10 s {b10} / {n10}, after 30 s {b30} / {n30}");
        assert!(stopped_s.is_none_or(|t| t >= PRACTICE_S as f64), "switch {id} stopped its periodic records inside a practice run");
        let omitted_by_practice_end = w.iter().any(|(t, _, b)| b[0] == 20 && b[1] > 0 && *t <= PRACTICE_S * 1000);
        assert!(!omitted_by_practice_end, "switch {id} omitted records inside a practice run");
        assert!(n10 >= SNAPSHOTS_BY_PRACTICE_END - 1, "switch {id}: {n10} snapshots in a practice run");
    }
    let of_kind = |k: u8| writes.iter().filter(|(_, s, b)| ours.contains(s) && b[0] == k).count();
    assert!(of_kind(1) > 0, "failures must leave link records");
    assert!(of_kind(7) > 0, "failures must leave route changes");
}

/// Exercise reservation and manifest in the real VM, including AS paths with
/// multi-byte varints. Long paths force truncation without huge FIBs.
#[test]
fn selected_route_snapshots_survive_actual_wasm_startup_with_full_and_oversized_tables() {
    use competitive_net_sim::wasm::load_program_observed;
    use switch_program_types::{A4BorderW, A4InfoW, A4RouteW, A4_PEER};
    let candidate = std::env::var_os("A4_TEST_PROGRAM")
        .map(|path| std::fs::read(path).expect("read A4_TEST_PROGRAM"))
        .unwrap_or_else(|| build("examples/a4_switch", "a4_switch"));
    for path_len in [2, 32] {
        let info = A4InfoW {
            as_id: 1, switches: vec![11, 12, 13], queue_bytes: 125_000,
            borders: vec![A4BorderW { switch: 11, port: 0, peer_as: 2, rel: A4_PEER }],
            routes: (0..2000).map(|i| A4RouteW {
                addr: i << 8, len: 24, switch: 11, port: 0, rel: A4_PEER, med: 1,
                as_path: (128..128 + path_len).collect(),
            }).collect(),
            ..Default::default()
        };
        let mut loaded = load_program_observed(&candidate, 11, vec![0], vec![1_000_000_000], vec![],
            None, None, Some(info), WasmLimits {
                fuel_per_call: 400_000_000, max_output_bytes: 1 << 20,
                max_table_entries: 1 << 16, ..Default::default()
            }).expect("startup within WASM fuel/memory limits");
        let actions = loaded.controller.on_timer(Duration::ZERO);
        assert!(loaded.controller.failure().is_none(), "{:?}", loaded.controller.failure());
        let logs: Vec<_> = actions.iter().filter_map(|a| match a {
            ControllerAction::LogWrite { bytes } => Some(bytes), _ => None,
        }).collect();
        let status = logs.iter().find(|b| b[0] == 22).expect("snapshot manifest");
        let status = varints(&status[1..]);
        assert_eq!(status[0], 2000);
        let routes = logs.iter().find(|b| b[0] == 14).expect("selected routes");
        let routes = varints(&routes[1..]);
        assert_eq!(routes[0], status[1]);
        assert!(status[1] > 0);
        for (i, row) in routes[1..].chunks(7 + path_len as usize).enumerate() {
            assert_eq!(&row[..7], &[i as u64 * 256, 24, 11, 0, A4_PEER as u64, 1, path_len as u64]);
            assert_eq!(row[7..], (128..128 + path_len as u64).collect::<Vec<_>>());
        }
        if path_len == 2 {
            assert_eq!(status, [2000, 2000, 1, 1]);
        } else {
            assert!(status[1] < 2000, "oversized table must report a cut");
            let coverage = logs.iter().find(|b| b[0] == 20).expect("startup coverage");
            let fields = varints(&coverage[1..]);
            assert!(fields[1..].chunks(2).any(|r| r == [14, 2000 - status[1]]));
        }
        assert!(logs.iter().map(|b| b.len()).sum::<usize>() < website_log::CAP_BYTES);
    }
}

/// The header rows a4_diary decodes from the log text; its exit status must be 0.
fn decode_headers(log: &std::path::Path) -> Vec<String> {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a4_diary_volume_csv");
    let _ = std::fs::remove_dir_all(&out);
    let mut cmd = Command::new(env!("CARGO"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") {
            cmd.env_remove(key);
        }
    }
    let result = cmd
        .args(["run", "--offline", "--locked", "--release", "--bin", "a4_diary", "--manifest-path"])
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/a4_replay/Cargo.toml"))
        .arg("--")
        .arg("--log")
        .arg(log)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("run a4_diary");
    assert!(result.status.success(), "a4_diary: {}", String::from_utf8_lossy(&result.stderr));
    let snapshot = std::fs::read_to_string(out.join("route_snapshot.csv")).expect("route_snapshot.csv");
    assert_eq!(snapshot.lines().count(), 2, "one AS snapshot: {snapshot}");
    assert!(snapshot.lines().nth(1).unwrap().ends_with(",complete"), "{snapshot}");
    assert_eq!(std::fs::read(out.join("selected_routes.csv")).unwrap(),
               std::fs::read(out.join("routes_offered.csv")).unwrap());
    let csv = std::fs::read_to_string(out.join("diary.csv")).expect("diary.csv");
    csv.lines().filter(|l| l.contains(",header,")).map(str::to_owned).collect()
}

fn varints(bytes: &[u8]) -> Vec<u64> {
    let mut out = Vec::new();
    let mut n = 0u64;
    let mut shift = 0;
    for &b in bytes {
        n |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            out.push(n);
            (n, shift) = (0, 0);
        } else {
            shift += 7;
        }
    }
    out
}

/// One delivery key's cumulative counts: class, dir, port, remote switch,
/// samples, on_time, late, dropped.
type Delivery = [u64; 8];

/// A switch's latest cumulative delivery per key, the packets per sample from its header
/// and its border ports' peers.
fn latest_snapshot(writes: &[(u64, u32, Vec<u8>)], switch: u32) -> (Vec<Delivery>, [u64; 4], BTreeMap<u16, u32>) {
    let of = |kind: u8| writes.iter().filter(move |(_, s, b)| *s == switch && b[0] == kind);
    let header = varints(&of(0).next().expect("header").2[2..]);
    let every = [header[2], header[3], header[4], header[5]];
    // Snapshots hold only the keys that changed, each with its cumulative counts.
    let mut latest: BTreeMap<[u64; 4], Delivery> = BTreeMap::new();
    for w in of(16) {
        let v = varints(&w.2[1..]);
        v[1..].chunks(12).for_each(|c| {
            latest.insert(c[..4].try_into().unwrap(), c[..8].try_into().unwrap());
        });
    }
    let rows = latest.into_values().collect();
    let peers = of(15)
        .next()
        .map(|w| {
            let v = varints(&w.2[1..]);
            v[2..].chunks(4).map(|b| (b[1] as u16, b[2] as u32)).collect()
        })
        .unwrap_or_default();
    (rows, every, peers)
}

#[test]
fn sampled_delivery_and_volume_agree_with_the_simulators_meter() {
    let candidate = std::env::var_os("A4_TEST_PROGRAM")
        .map(|path| std::fs::read(path).expect("read A4_TEST_PROGRAM"))
        .unwrap_or_else(|| build("examples/a4_switch", "a4_switch"));
    let (world, writes, truth) = run_practice(&candidate);
    let writes = writes.borrow();
    let ours: Vec<u32> = world.switches.iter().filter(|s| s.as_id == OUR_AS).map(|s| s.id).collect();
    let owner: BTreeMap<u32, u32> = world.switches.iter().map(|s| (s.id, s.as_id)).collect();
    // Peers come from the lowest switch's ports record; every switch is told the same list.
    let lowest = *ours.iter().min().unwrap();
    let (_, _, peers) = latest_snapshot(&writes, lowest);
    let border_peer = |switch: u32, port: u16| -> Option<u32> {
        // Ports record entries are keyed by (switch, port).
        let of = writes.iter().find(|(_, s, b)| *s == lowest && b[0] == 15).map(|w| varints(&w.2[1..]));
        of.and_then(|v| v[2..].chunks(4).find(|b| b[0] as u32 == switch && b[1] as u16 == port).map(|b| b[2] as u32))
    };
    assert!(!peers.is_empty(), "the ports record lists the border ports");
    let classes = [switch_program_types::A4_WEB, switch_program_types::A4_VIDEO, switch_program_types::A4_CALLS, switch_program_types::A4_TRADING];
    let names = ["web", "video", "calls", "trading"];
    // [class][dir]: samples; and by class: (on_time, total) of outbound samples.
    let mut count = [[0u64; 3]; 4];
    let mut outbound_fraction = [(0u64, 0u64); 4];
    let mut outbound_split = [[0u64; 3]; 4];
    let mut out_volume: BTreeMap<u32, f64> = BTreeMap::new();
    let mut in_volume: BTreeMap<u32, f64> = BTreeMap::new();
    let mut in_samples: BTreeMap<u32, u64> = BTreeMap::new();
    let mut out_samples: BTreeMap<u32, u64> = BTreeMap::new();
    for &switch in &ours {
        let (rows, every, _) = latest_snapshot(&writes, switch);
        for r in rows {
            let [class, dir, port, remote, samples, on_time, late, dropped] = r;
            count[class as usize][dir as usize] += samples;
            // The meter below is cut to each class's own windows, so only the 10 ms the control delay discards is scaled back.
            let bytes = (samples * every[class as usize] * 1000) as f64 / 0.96;
            if dir == 0 && remote != 0 {
                outbound_split[class as usize].iter_mut().zip([on_time, late, dropped]).for_each(|(a, b)| *a += b);
                outbound_fraction[class as usize].0 += on_time;
                outbound_fraction[class as usize].1 += on_time + late + dropped;
            }
            if dir != 1 {
                // Transit crosses out of our AS as well. Remote 0: dropped before leaving our AS; the meter sees no crossing.
                *out_volume.entry(owner.get(&(remote as u32)).copied().unwrap_or(0)).or_default() += bytes;
                *out_samples.entry(owner.get(&(remote as u32)).copied().unwrap_or(0)).or_default() += samples;
            } else if dir == 1 {
                if let Some(peer) = border_peer(switch, port as u16) {
                    *in_volume.entry(peer).or_default() += bytes;
                    *in_samples.entry(peer).or_default() += samples;
                }
            }
        }
    }
    for &switch in &ours {
        let mut latest: BTreeMap<[u64; 3], u64> = BTreeMap::new();
        for w in writes.iter().filter(|(_, s, b)| *s == switch && b[0] == 17) {
            varints(&w.2[1..])[1..].chunks(4).for_each(|c| {
                latest.insert(c[..3].try_into().unwrap(), c[3]);
            });
        }
        eprintln!("switch {switch} drop causes (class, dropping switch, reason) -> count: {latest:?}");
    }
    for &switch in &ours {
        let raw = |kinds: &[u8]| -> Vec<usize> {
            writes.iter().filter(|(_, s, b)| *s == switch && kinds.contains(&b[0])).map(|w| w.2.len()).collect()
        };
        let line = |name: &str, sizes: Vec<usize>| {
            format!("{name} {}x total {} max {}", sizes.len(), sizes.iter().sum::<usize>(), sizes.iter().max().unwrap_or(&0))
        };
        let parts = [("delivery", vec![16]), ("drop causes", vec![17]), ("period write", vec![3, 5, 6, 18, 19])];
        let all: usize = raw(&(0..=255).collect::<Vec<u8>>()).iter().sum();
        eprintln!(
            "switch {switch} raw bytes per snapshot: {}; whole diary {all} B",
            parts.iter().map(|(name, kinds)| line(name, raw(kinds))).collect::<Vec<_>>().join("; ")
        );
    }
    eprintln!("samples by class [out, in, transit]: {:?}", names.iter().zip(count).collect::<Vec<_>>());
    // Outbound packets are marked before any drop, so every class has
    // outbound samples (the Tier-1 drop's included).
    for (class, name) in names.iter().enumerate() {
        assert!(count[class][0] > 0, "{name} needs outbound samples: {:?}", count[class]);
    }
    let truth_class = |from: Option<u32>, to: Option<u32>, class: u8| {
        // Only the epochs in which this class was the sampled one.
        let window = classes.iter().position(|&c| c == class).unwrap() as u32;
        truth.readings.iter().filter(|((f, t, e, c), _)| {
            *c == class && e % 4 == window && from.is_none_or(|x| *f == x) && to.is_none_or(|x| *t == x) && (*f == OUR_AS || *t == OUR_AS)
        }).fold(Reading::default(), |mut a, (_, r)| {
            a.bytes += r.bytes;
            a.on_time += r.on_time;
            a.late += r.late;
            a.lost += r.lost;
            a
        })
    };
    // Inbound samples wherever the meter saw the class arrive in volume.
    // Every AS here runs our program, which keeps its traffic off the
    // Tier-1, so Trading (from Jane Street sites outside the sector) now
    // arrives only from peers, a few dozen packets a run: too few to be
    // sure of a sample.
    for (class, name) in names.iter().enumerate() {
        if truth_class(None, Some(OUR_AS), classes[class]).bytes >= 100_000 {
            assert!(count[class][1] > 0, "{name} arrived but has no inbound samples: {:?}", count[class]);
        }
    }
    for (i, name) in names.iter().enumerate() {
        eprintln!(
            "{name:>8} meter bytes out {:.0} in {:.0}",
            truth_class(Some(OUR_AS), None, classes[i]).bytes,
            truth_class(None, Some(OUR_AS), classes[i]).bytes
        );
        let real = truth_class(Some(OUR_AS), None, classes[i]);
        eprintln!(
            "{name:>8} split [on_time, late, dropped]: sampled {:?} vs meter fractions [{:.3}, {:.3}, {:.3}]",
            outbound_split[i],
            real.on_time as f64 / real.bytes as f64,
            real.late as f64 / real.bytes as f64,
            real.lost as f64 / real.bytes as f64
        );
        let (on_time, total) = outbound_fraction[i];
        let sampled = on_time as f64 / total as f64;
        let real = truth_class(Some(OUR_AS), None, classes[i]);
        let actual = real.on_time as f64 / real.bytes as f64;
        let sigma = (sampled * (1.0 - sampled) / total as f64).sqrt();
        eprintln!("{name:>8} outbound on time: sampled {sampled:.3} (n={total}) vs meter {actual:.3}, 3 sigma {:.3}", 3.0 * sigma);
        if total < 100 {
            continue;
        }
        // Replies for dropped packets cross the same congested links and are lost
        // more often, so the sampled on-time fraction runs high (measured up to +0.15).
        assert!((sampled - actual).abs() <= 3.0 * sigma + 0.20, "{name}: sampled {sampled:.3} vs meter {actual:.3}");
    }
    let meter_bytes = |from: Option<u32>, to: Option<u32>| -> f64 {
        classes.iter().map(|&c| truth_class(from, to, c).bytes).sum::<u64>() as f64
    };
    let mut estimated_total = 0.0;
    let mut meter_total = 0.0;
    for (remote, volume) in out_volume.iter().filter(|(remote, _)| **remote != 0) {
        let real = meter_bytes(Some(OUR_AS), Some(*remote));
        eprintln!("outbound to AS {remote}: estimated {volume:.0} B (n={}) vs meter {real:.0} B, ratio {:.2}", out_samples[remote], volume / real);
        if real > 0.0 {
            estimated_total += volume;
            meter_total += real;
        }
    }
    // Per-AS counts are 20 to 106 samples (10 to 22% sampling error) and replies lost on
    // congested mark links bias every estimate low, so only the total is bounded.
    let total_ratio = estimated_total / meter_total;
    eprintln!("outbound volume, all remote ASes: estimated {estimated_total:.0} B vs meter {meter_total:.0} B, ratio {total_ratio:.2}");
    // Switches stop their periodic records at 10 to 26 s, the meter runs 30 s: a low bound of 0.5.
    assert!((0.5..=1.25).contains(&total_ratio), "outbound volume ratio {total_ratio:.2}");
    for (peer, volume) in &in_volume {
        let real = meter_bytes(Some(*peer), Some(OUR_AS));
        eprintln!("inbound from AS {peer}: estimated {volume:.0} B (n={}) vs meter {real:.0} B, ratio {:.2} (first-marker bias)", in_samples[peer], volume / real);
    }
    let touching_us = truth.readings.iter().filter(|((from, to, _, _), _)| *from == OUR_AS || *to == OUR_AS);
    let (delivered, carried) = touching_us.fold((0u64, 0u64), |(on_time, bytes), (_, r)| (on_time + r.on_time, bytes + r.bytes));
    eprintln!("all epochs, every class: {delivered} of {carried} metered bytes on time at AS {OUR_AS}'s borders");
    eprintln!(
        "trace-reply bytes {} of {} link bytes on AS {OUR_AS}: {:.3}%",
        truth.reply_bytes,
        truth.link_bytes,
        100.0 * truth.reply_bytes as f64 / truth.link_bytes as f64
    );
}

/// A switch's link_delay snapshots: (t_ms, [(port, hellos, sum_us, max_us)]).
type DelaySnapshots = Vec<(u64, Vec<[u64; 4]>)>;

/// Reads varints and one-byte fields from a write.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn byte(&mut self) -> u8 {
        self.at += 1;
        self.bytes[self.at - 1]
    }

    fn varint(&mut self) -> u64 {
        let (mut n, mut shift) = (0u64, 0);
        loop {
            let b = self.byte();
            n |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return n;
            }
            shift += 7;
        }
    }

    fn skip_varints(&mut self, count: u64) {
        (0..count).for_each(|_| {
            self.varint();
        });
    }
}

/// The records of `kind` in a period write, which holds counts (3), drops (5),
/// link_delay (18), border_rtt (19) and inject (6), in that order.
fn period_records(write: &[u8], kind: u8) -> Vec<Vec<u64>> {
    let mut cursor = Cursor { bytes: write, at: 0 };
    let mut found = Vec::new();
    while cursor.at < write.len() {
        let start = cursor.at;
        let this = cursor.byte();
        match this {
            3 => (0..cursor.varint()).for_each(|_| {
                cursor.byte();
                cursor.varint();
            }),
            5 => (0..cursor.varint()).for_each(|_| {
                cursor.skip_varints(3);
                let queues = cursor.varint();
                cursor.skip_varints(queues);
            }),
            18 => {
                let n = cursor.varint();
                cursor.skip_varints(4 * n);
            }
            19 => {
                let n = cursor.varint();
                cursor.skip_varints(6 * n);
            }
            6 => {
                (0..cursor.varint()).for_each(|_| {
                    cursor.byte();
                    cursor.varint();
                });
            }
            _ => return found,
        }
        if this == kind {
            found.push(varints(&write[start + 1..cursor.at]));
        }
    }
    found
}

fn link_delay_snapshots(writes: &[(u64, u32, Vec<u8>)], switch: u32) -> DelaySnapshots {
    writes
        .iter()
        .filter(|(_, s, _)| *s == switch)
        .flat_map(|(t, _, b)| period_records(b, 18).into_iter().map(move |v| (*t, v)))
        .map(|(t, v)| (t, v[1..].chunks(4).map(|c| c.try_into().unwrap()).collect()))
        .collect()
}

/// One internal port's change between its written snapshots, which are
/// the ones with a new hello (the first starts at 0 ms): (hellos per second,
/// mean us, max us).
fn port_windows(snapshots: &DelaySnapshots, port: u64) -> Vec<(f64, f64, u64)> {
    let series = snapshots.iter().filter_map(|(t, ports)| ports.iter().find(|p| p[0] == port).map(|p| (*t, *p)));
    let mut was = (0, 0, 0);
    series
        .map(|(t, [_, hellos, sum_us, max_us])| {
            let (d_ms, d_hellos, d_sum) = ((t - was.0).max(1), hellos - was.1, sum_us - was.2);
            was = (t, hellos, sum_us);
            (1000.0 * d_hellos as f64 / d_ms as f64, d_sum as f64 / d_hellos.max(1) as f64, max_us)
        })
        .collect()
}

/// Hellos run at the control queue's priority, so congestion adds at most a
/// packet's serialization time; a failed link carries no hellos, so the failure
/// shows as a longer gap between written snapshots (a snapshot is written only
/// for a port that heard a hello), not a longer delay.
#[test]
fn link_delay_shows_failures_as_missing_hellos_and_stays_near_the_links_latency() {
    let candidate = std::env::var_os("A4_TEST_PROGRAM")
        .map(|path| std::fs::read(path).expect("read A4_TEST_PROGRAM"))
        .unwrap_or_else(|| build("examples/a4_switch", "a4_switch"));
    let (world, writes, _) = run_practice(&candidate);
    let writes = writes.borrow();
    let mut deficits = 0;
    for s in world.switches.iter().filter(|s| s.as_id == OUR_AS) {
        let snapshots = link_delay_snapshots(&writes, s.id);
        assert!(snapshots.len() >= SNAPSHOTS_BY_PRACTICE_END - 1, "switch {}: {} link_delay snapshots", s.id, snapshots.len());
        let ports: std::collections::BTreeSet<u64> = snapshots.iter().flat_map(|(_, p)| p.iter().map(|p| p[0])).collect();
        assert!(!ports.is_empty(), "switch {} hears hellos on its internal ports", s.id);
        for port in ports {
            let windows = port_windows(&snapshots, port);
            let steady = windows.iter().map(|w| w.0).fold(0.0, f64::max);
            let baseline = windows.iter().filter(|w| w.0 >= 0.9 * steady).map(|w| w.1).fold(f64::MAX, f64::min);
            let line = windows.iter().map(|w| format!("{:.0}/s/{:.0}us/max{}", w.0, w.1, w.2)).collect::<Vec<_>>().join(" ");
            eprintln!("switch {} port {port}: {line}", s.id);
            for &(hellos, mean_us, _) in &windows {
                assert!(mean_us <= baseline + 2_000.0, "switch {} port {port}: mean {mean_us:.0} us over baseline {baseline:.0}", s.id);
                deficits += (hellos < 0.9 * steady) as u32;
            }
        }
    }
    assert!(deficits >= 2, "two internal links failed for 2 s; {deficits} windows lost hellos");
}

/// One border port: probes sent per helper, as (t_ms, cumulative), and
/// (t_ms, [replies, sum us, max us]) at the border switch. A snapshot holds
/// only the ports whose counts changed.
struct BorderSeries {
    sent: BTreeMap<u32, Vec<(u64, u64)>>,
    replies: Vec<(u64, [u64; 3])>,
}

fn border_series(writes: &[(u64, u32, Vec<u8>)], our: &[u32]) -> BTreeMap<(u32, u64), BorderSeries> {
    let mut series: BTreeMap<(u32, u64), BorderSeries> = BTreeMap::new();
    for (t, logger, bytes) in writes.iter().filter(|w| our.contains(&w.1)) {
        for record in period_records(bytes, 19) {
            for c in record[1..].chunks(6) {
                let entry = series.entry((c[0] as u32, c[1])).or_insert(BorderSeries { sent: BTreeMap::new(), replies: vec![] });
                if *logger == c[0] as u32 {
                    entry.replies.push((*t, [c[3], c[4], c[5]]));
                } else {
                    entry.sent.entry(*logger).or_default().push((*t, c[2]));
                }
            }
        }
    }
    series
}

/// Helpers count probes sent, the border switch counts replies. A reply
/// cannot outnumber its probes, the round trip stays near the border link's
/// latency, and a failed border shows as a window with fewer replies than probes.
#[test]
fn border_rtt_counts_probes_and_replies_and_times_the_round_trip() {
    let candidate = std::env::var_os("A4_TEST_PROGRAM")
        .map(|path| std::fs::read(path).expect("read A4_TEST_PROGRAM"))
        .unwrap_or_else(|| build("examples/a4_switch", "a4_switch"));
    let (world, writes, _) = run_practice(&candidate);
    let writes = writes.borrow();
    let our: Vec<u32> = world.switches.iter().filter(|s| s.as_id == OUR_AS).map(|s| s.id).collect();
    // A switch that stops its periodic records freezes its counts while the others go on,
    // so only the time before the first stop compares probes with replies.
    let first_stop_ms = writes.iter().filter(|(_, s, b)| our.contains(s) && b[0] == 4).map(|(t, _, _)| *t).min().unwrap_or(u64::MAX);
    let before_any_stop: Vec<_> = writes.iter().filter(|(t, _, _)| *t < first_stop_ms).cloned().collect();
    eprintln!("probes and replies compared up to the first periodic stop at {first_stop_ms} ms");
    let series = border_series(&before_any_stop, &our);
    assert!(!series.is_empty(), "some border port is probed");
    let mut deficit_windows = 0;
    for (key, s) in &series {
        let [replies, sum_us, _] = s.replies.last().unwrap_or_else(|| panic!("border {key:?} logs no replies")).1;
        let sent: u64 = s.sent.values().map(|v| v.last().unwrap().1).sum();
        let max_us = s.replies.iter().map(|r| r.1[2]).max().unwrap();
        eprintln!("border {key:?}: sent {sent} replied {replies} mean {} us max {max_us} us", sum_us / replies.max(1));
        assert!(replies > 0 && replies <= sent, "border {key:?}: {replies} replies to {sent} probes");
        assert!((500..10_000).contains(&(sum_us / replies)), "border {key:?}: mean {} us", sum_us / replies);
        // Probes sent by the time of a snapshot: each helper's latest count at or before it.
        let sent_at = |t: u64| {
            s.sent.values().map(|v| v.iter().rev().find(|(at, _)| *at <= t).map_or(0, |p| p.1)).sum::<u64>()
        };
        for pair in s.replies.windows(2) {
            let (d_replied, d_sent) = (pair[1].1[0] - pair[0].1[0], sent_at(pair[1].0) - sent_at(pair[0].0));
            deficit_windows += ((d_replied as f64) < 0.8 * d_sent as f64) as u32;
        }
    }
    assert!(deficit_windows >= 1, "a border link failed for 2 s; no window lost replies");
}
