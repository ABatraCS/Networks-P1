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

/// Passes every call through, keeping a copy of each `log_write`.
struct Tally {
    switch: u32,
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
fn run_practice(candidate: &[u8]) -> (World, Writes) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("worlds/practice/practice.toml");
    let mut world = World::load(&path).unwrap();
    let owner: BTreeMap<u32, u32> = world.switches.iter().map(|s| (s.id, s.as_id)).collect();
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
    for s in world.switches.iter().filter(|s| s.as_id != spec.tier1_as) {
        let switch = sim.switches.get_mut(&SwitchId::new(s.id)).unwrap();
        let inner = std::mem::replace(&mut switch.controller, Box::new(NoopController));
        switch.controller = Box::new(Tally {
            switch: s.id,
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
    // Cycle through AS 1's internal and border links (not Tier-1).
    let targets: Vec<_> = world
        .links
        .iter()
        .filter(|l| {
            let ours = [l.a, l.b].iter().any(|s| owner.get(s) == Some(&OUR_AS));
            let tier1 = [l.a, l.b].iter().any(|s| owner.get(s) == Some(&spec.tier1_as));
            ours && !tier1 && owner.contains_key(&l.a) && owner.contains_key(&l.b)
        })
        .map(|l| handles.links[&(l.a, l.b)])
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
    (world, writes)
}

#[test]
fn diaries_stay_small_seven_bit_and_unspent_through_repeated_failures() {
    let candidate = std::env::var_os("A4_TEST_PROGRAM")
        .map(|path| std::fs::read(path).expect("read A4_TEST_PROGRAM"))
        .unwrap_or_else(|| build("examples/a4_switch", "a4_switch"));
    let (world, writes) = run_practice(&candidate);
    let writes = writes.borrow();
    let ours: Vec<u32> = world.switches.iter().filter(|s| s.as_id == OUR_AS).map(|s| s.id).collect();
    let mut website = website_log::Website::new(website_log::CAP_RAW_BYTES);
    writes.iter().filter(|(_, s, _)| ours.contains(s)).for_each(|(t, s, b)| website.write(*t, *s, b));
    eprintln!("AS raw bytes kept: {} of {}", website.raw_bytes(), website_log::CAP_RAW_BYTES);
    let website_text = website.finish();
    assert!(!website_text.ends_with(b"later writes dropped\n"), "the AS hit the website's cap");
    if let Some(path) = std::env::var_os("A4_DIARY_TEXT") {
        std::fs::write(&path, website_text).expect("write A4_DIARY_TEXT");
    }
    let share = website_log::CAP_RAW_BYTES / ours.len();
    eprintln!("switch writes raw    B/s   header link border period routes offer selfck cover full  (share {share} B, {RUN_S} s)");
    for &id in &ours {
        let w: Vec<_> = writes.iter().filter(|(_, s, _)| *s == id).collect();
        let kinds = |ks: &[u8]| w.iter().filter(|(_, _, b)| ks.contains(&b[0])).count();
        let bytes: usize = w.iter().map(|(_, _, b)| b.len()).sum();
        eprintln!(
            "{id:>6} {:>6} {bytes:>6} {:>5.1} {:>6} {:>4} {:>6} {:>6} {:>5} {:>6} {:>6} {:>6} {:>4}",
            w.len(),
            bytes as f64 / RUN_S as f64,
            kinds(&[0]),
            kinds(&[1]),
            kinds(&[2]),
            kinds(&[3, 5, 6]),
            kinds(&[7]),
            kinds(&[14, 15]),
            kinds(&[12]),
            kinds(&[20]),
            kinds(&[4])
        );
        assert_eq!(kinds(&[0]), 1, "switch {id} writes one header");
        assert_eq!(kinds(&[4]), 0, "switch {id} spent its share");
        assert!(kinds(&[12]) >= 1 && kinds(&[20]) >= 1, "switch {id} writes its selfcheck and coverage");
        let offered = if Some(&id) == ours.iter().min() { 2 } else { 0 };
        assert_eq!(kinds(&[14, 15]), offered, "only the lowest switch offers its routes and ports, once");
        assert!(bytes <= share);
        assert!(kinds(&[3, 5, 6]) >= (RUN_S / 5 - 1) as usize, "switch {id} writes a period every 5 s");
        assert!(w.iter().all(|(_, _, b)| b.iter().all(|&x| x < 0x80)), "switch {id} keeps bytes 7-bit");
    }
    let of_kind = |k: u8| writes.iter().filter(|(_, s, b)| ours.contains(s) && b[0] == k).count();
    assert!(of_kind(1) > 0, "failures must leave link records");
    assert!(of_kind(7) > 0, "failures must leave route changes");
}
