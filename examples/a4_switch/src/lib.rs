//! A4 starting point: agreement-selected routes plus A2-style class queues
//! and hello/sequence-numbered link-state failover inside our own AS.
mod beliefs;
mod border;
mod border_rtt;
#[cfg(test)]
mod border_tests;
mod budget;
mod control;
mod diary;
#[cfg(test)]
mod diary_tests;
#[cfg(feature = "source-fairness")]
mod fairness;
mod heartbeat;
mod link_delay;
mod lsa;
mod offered;
mod policy;
mod policy_rules;
mod queues;
mod router;
mod sample;
mod sample_log;
mod sampler;
mod selfcheck;
mod snapshot;
#[cfg(test)]
mod tests;
mod tier1;

use std::collections::{BTreeMap, BTreeSet};
use switch_program_sdk::*;

pub struct A4Switch {
    me: u32,
    info: wire::A4InfoW,
    ports: Vec<u16>,
    control: control::Control,
    border: border::Border,
    budget: budget::Budget,
    heartbeats: heartbeat::Heartbeats,
    audit_due: u64,
    audit_pending: bool,
    diary: diary::Diary,
    sampler: sampler::Sampler,
    samples: sample::Samples,
    counts_due: u64,
    drops: diary::Drops,
    observed: selfcheck::Tracker,
    #[cfg(feature = "source-fairness")]
    fairness: fairness::Fairness,
    installed: Vec<(u64, u32, u8, u16)>,
    next_id: u64,
    /// Prefixes whose route leaves through the Tier-1 (`tier1.rs`).
    tier1: BTreeSet<(u32, u8)>,
    configured: bool,
    /// Runtime queue sizing, one per port (default build only: the
    /// fairness build keeps its own static seven-queue layout).
    #[cfg(not(feature = "source-fairness"))]
    sizers: BTreeMap<u16, queues::QueueSizer>,
}

/// Only rank exits offered by the platform. Rank = internal hops + the
/// neighbour's MED, so backup sellers do not return a buyer's traffic
/// through the town it just came from. On a tie the exit with the lower MED
/// (nearer the destination) wins, not the lower switch id: blocks sit on
/// hubs, so MED is 0/1 and the two exits often tie (0+1 vs 1+0), and the
/// switch-id tie-break bounced backup traffic between the buyer's towns.
fn exit_rank(r: &wire::A4RouteW, inside: u32) -> Option<u64> {
    Some(2 * (inside as u64 + r.med as u64) + (r.med > 0) as u64)
}

impl A4Switch {
    fn admit(&mut self, now: u64, out: Vec<Action>) -> Vec<Action> {
        let mut out = self.budget.admit(now, out);
        self.heartbeats.note_admitted(&out);
        let receipts = self.border.admitted(&out, now);
        out.extend(self.budget.admit(now, receipts));
        // Snapshot after admission so this callback's attempted heartbeat cannot
        // look like a refusal merely because the budget has not run yet.
        if std::mem::take(&mut self.audit_pending) {
            out.extend(self.diary.audit(vec![
                (heartbeat::KIND, self.heartbeats.snapshot(now)),
                (23, self.border.evidence(now)),
            ]));
        }
        out
    }

    fn heartbeat_update(&mut self, now: u64) -> Vec<Action> {
        let (mut out, changed) = self.border.heartbeat_update(&self.info, self.me, now, self.heartbeats.enrolled());
        if changed {
            out.extend(self.reconcile());
        }
        out
    }

    fn request_audit(&mut self) {
        self.audit_pending = true;
    }

    /// Feed this timer's drops to each port's sizer and reconfigure the
    /// ports whose caps changed. The first timer is skipped: its drops were
    /// counted against the single FIFO queue a port has before
    /// `set_queues`, not against our five.
    #[cfg(not(feature = "source-fairness"))]
    fn size_queues(&mut self, drops: &[PortDrops]) -> Vec<Action> {
        for d in drops {
            if let Some(sizer) = self.sizers.get_mut(&d.port) {
                sizer.observe(d);
            }
        }
        self.sizers
            .iter_mut()
            .filter_map(|(&port, sizer)| {
                sizer
                    .tick()
                    .map(|caps| actions::set_queues(port, Discipline::Drr, queues::specs_for(&caps)))
            })
            .collect()
    }

    #[cfg(feature = "source-fairness")]
    fn size_queues(&mut self, _drops: &[PortDrops]) -> Vec<Action> {
        Vec::new()
    }

    fn reconcile(&mut self) -> Vec<Action> {
        let mut down = self.control.down(&self.info, self.me);
        down.extend(self.border.down(self.me));
        let routes = router::table(&self.info, self.me, &down, exit_rank);
        let mut out = router::reinstall(&mut self.installed, &routes, &mut self.next_id, &self.tier1);
        out.extend(self.log_routes(&out));
        #[cfg(feature = "source-fairness")]
        let out = {
            let mut out = out;
            out.extend(self.fairness.sync_installed(&self.installed));
            out
        };
        out
    }

    fn beliefs(&self) -> beliefs::Beliefs {
        beliefs::Beliefs::of(&self.info, self.me, &self.control, &self.border)
    }

    fn log_changes(&mut self, before: beliefs::Beliefs) -> Vec<Action> {
        let after = self.beliefs();
        let out = before.record(&after, &mut self.diary);
        if before != after {
            self.request_audit();
        }
        out
    }

    fn log_routes(&mut self, changes: &[Action]) -> Vec<Action> {
        let route = |table: &wire::TableIdW| table.0 == router::T_ROUTE;
        let (added, removed) = changes.iter().fold((0, 0), |(a, r), action| match action {
            Action::InstallTableEntry { table_id, .. } if route(table_id) => (a + 1, r),
            Action::DeleteTableEntry { table_id, .. } if route(table_id) => (a, r + 1),
            _ => (a, r),
        });
        if added + removed == 0 {
            return vec![];
        }
        let default = self.installed.iter().find(|r| r.2 == 0).map(|r| r.3);
        self.diary.routes(added, removed, default)
    }

    fn log_period(&mut self, now: u64) -> Vec<Action> {
        if now < self.counts_due {
            return vec![];
        }
        self.counts_due = diary::next_period_after(now);
        let (replies, statuses) = self.border.take_rejected();
        // Budget only ever sees our four control protocols.
        let refused: Vec<_> = self
            .budget
            .take_refused()
            .into_iter()
            .filter_map(|(proto, n)| diary::Counter::refused(proto).map(|c| (c, n)))
            .collect();
        self.observed.add_period(replies, refused.iter().map(|(_, n)| n).sum());
        let counts = refused
            .into_iter()
            .chain([
                (diary::Counter::ProbeReplyRejected, replies),
                (diary::Counter::StatusRejected, statuses),
            ])
            .collect();
        let drops = std::mem::take(&mut self.drops);
        let mut out = self.diary.selfcheck(&self.observed.snapshot());
        out.extend(self.diary.sampled(&self.samples));
        let measurements = vec![
            (link_delay::KIND_LINK_DELAY, self.control.take_link_delay()),
            (border_rtt::KIND_BORDER_RTT, self.border.take_rtt()),
        ];
        out.extend(self.diary.period(&counts, &drops, measurements));
        out.extend(self.diary.coverage());
        out
    }
}

impl SwitchProgram for A4Switch {
    fn init(_: u32, _: Vec<u16>) -> (Self, ProgramSetup) {
        panic!("a4_switch requires init_with and an A4 world")
    }

    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let info = input.a4.expect("a4_switch requires an A4 world");
        let routes = router::table(&info, input.switch_id, &BTreeSet::new(), exit_rank);
        let tier1 = tier1::prefixes(&info);
        let mut setup = router::setup(&routes, &tier1, !heartbeat::ports(&info, input.switch_id).is_empty());
        border::configure(&mut setup, &info, input.switch_id, &input.local_ports);
        let sampler = sampler::Sampler::new(&info, input.switch_id);
        if !cfg!(feature = "source-fairness") {
            sampler.initial_entries().into_iter().for_each(|entry| {
                setup.add_entry(border::T_PROBE, entry);
            });
        }
        let installed: Vec<_> = routes
            .iter()
            .enumerate()
            .map(|(i, &(a, l, p))| (tier1::route_id(1000 + i as u64, &tier1, a, l), a, l, p))
            .collect();
        let next_id = 1000 + routes.len() as u64;
        #[cfg(not(feature = "source-fairness"))]
        let sizers = input
            .local_ports
            .iter()
            .map(|&port| (port, queues::QueueSizer::new(info.queue_bytes)))
            .collect();
        let control = control::Control::new(&info, input.switch_id);
        let border = border::Border::new(&info, input.switch_id);
        let diary = diary::Diary::new(&info, input.switch_id);
        let heartbeats = heartbeat::Heartbeats::new(&info, input.switch_id);
        let mut budget = budget::Budget::new();
        budget.set_peer_ports(heartbeat::ports(&info, input.switch_id).into_keys());
        #[cfg(feature = "source-fairness")]
        let fairness = fairness::Fairness::configure(
            &mut setup,
            &info,
            &input.local_ports,
            &input.port_capacity_bps,
            &installed,
        );
        (
            Self {
                me: input.switch_id,
                info,
                ports: input.local_ports,
                control,
                border,
                budget,
                heartbeats,
                audit_due: 1_000_000_000,
                audit_pending: false,
                diary,
                sampler,
                samples: sample::Samples::default(),
                counts_due: diary::next_period_after(0),
                drops: diary::Drops::new(),
                observed: selfcheck::Tracker::default(),
                #[cfg(feature = "source-fairness")]
                fairness,
                installed,
                next_id,
                tier1,
                configured: false,
                #[cfg(not(feature = "source-fairness"))]
                sizers,
            },
            setup,
        )
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = Vec::new();
        let before = self.beliefs();
        diary::add_drops(&mut self.drops, &ev.port_drops);
        self.observed.on_timer(&ev);
        if !self.configured {
            for &port in &self.ports {
                #[cfg(not(feature = "source-fairness"))]
                let specs = queues::specs(self.info.queue_bytes);
                #[cfg(feature = "source-fairness")]
                let specs = fairness::queue_specs(self.info.queue_bytes);
                out.push(actions::set_queues(port, Discipline::Drr, specs));
            }
            // Every switch claims; harmless if the website keeps all switches' logs.
            out.push(actions::name_logging_switch());
            out.extend(self.diary.header(diary::BUILD, sampler::WINDOW_NS / 1_000_000, &sampler::EVERY));
            out.extend(self.diary.tier1_drop(tier1::DROP));
            out.extend(self.diary.offered(&self.info));
            if diary::PROBE && self.info.switches.iter().max() == Some(&self.me) {
                out.extend(diary::probes());
            }
            self.configured = true;
        } else {
            out.extend(self.size_queues(&ev.port_drops));
        }
        out.extend(self.heartbeats.tick(self.me, ev.now_ns));
        out.extend(self.heartbeat_update(ev.now_ns));
        let (actions, changed) = self.control.tick(&self.info, self.me, ev.now_ns);
        out.extend(actions);
        let previous_border_down = self.border.down(self.me);
        let (actions, border_changed) = self.border.tick(
            &self.info,
            self.me,
            ev.now_ns,
            &self.control.down(&self.info, self.me),
        );
        for &(switch, port) in self.border.down(self.me).difference(&previous_border_down) {
            if switch == self.me {
                out.push(actions::link_down(port));
            }
        }
        out.extend(actions);
        if changed || border_changed {
            out.extend(self.reconcile());
        }
        #[cfg(feature = "source-fairness")]
        out.extend(self.fairness.tick(ev.now_ns));
        if !cfg!(feature = "source-fairness") {
            out.extend(self.sampler.tick(ev.now_ns));
        }
        out.extend(self.log_changes(before));
        if ev.now_ns >= self.audit_due {
            self.request_audit();
            // Five snapshots in the ten-second game run, then one per ten seconds.
            self.audit_due = ev.now_ns + if ev.now_ns < 9_000_000_000 { 2_000_000_000 } else { 10_000_000_000 };
        }
        out.extend(self.log_period(ev.now_ns));
        out.push(actions::schedule_timer(control::TICK_NS));
        self.admit(ev.now_ns, out)
    }

    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        self.observed.on_punt(&ev);
        let sampler = &self.sampler;
        if self.samples.on_punt(&self.info, self.me, &ev, |marked| sampler.class_at(marked)) {
            return vec![];
        }
        let before = self.beliefs();
        if self.heartbeats.receive(&ev) {
            let mut out = self.heartbeat_update(ev.now_ns);
            out.extend(self.log_changes(before));
            return self.admit(ev.now_ns, out);
        }
        let (mut out, changed) = self.control.receive(&self.info, self.me, &ev);
        let (actions, border_changed) = self.border.receive(&self.info, self.me, &ev);
        out.extend(actions);
        if changed || border_changed {
            out.extend(self.reconcile());
        }
        out.extend(self.log_changes(before));
        self.admit(ev.now_ns, out)
    }
}

switch_program!(A4Switch);
switch_program_sdk::policy_program!(policy::rank, policy::announce);
