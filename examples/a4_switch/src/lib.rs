//! A4 starting point: agreement-selected routes plus A2-style class queues
//! and hello/sequence-numbered link-state failover inside our own AS.
mod beliefs;
mod border;
mod border_rtt;
#[cfg(test)]
mod border_tests;
mod budget;
#[cfg(test)]
mod cache_access;
mod cache_gate;
#[cfg(test)]
mod cache_gate_tests;
mod diary;
#[cfg(test)]
mod diary_tests;
mod control;
#[cfg(feature = "source-fairness")]
mod fairness;
mod link_delay;
mod microwave;
#[cfg(test)]
mod microwave_tests;
mod lsa;
mod offered;
mod policy;
mod policy_rules;
mod queues;
mod router;
mod sample;
mod sample_log;
mod snapshot;
mod sampler;
mod selfcheck;
#[cfg(test)]
mod signed_list;
#[cfg(test)]
mod signed_tests;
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
    /// W1 microwave queueing on this switch (`microwave.rs`), if any.
    microwave: Option<microwave::Plan>,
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
        let (routes, paid) = router::table_with_paid_routes(&self.info, self.me, &down, exit_rank);
        let mw = self.microwave.as_ref().map(|p| p.port);
        let mut out = router::reinstall_costed(&mut self.installed, &routes, &mut self.next_id, &self.tier1, &paid, mw);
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
        before.record(&after, &mut self.diary)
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
        let (routes, paid) = router::table_with_paid_routes(&info, input.switch_id, &BTreeSet::new(), exit_rank);
        let tier1 = tier1::prefixes(&info);
        let gate = cache_gate::entries(cache_gate::BLOCKED, info.as_id);
        // The fairness build keeps its own seven-queue layout everywhere.
        let microwave = if cfg!(feature = "source-fairness") {
            None
        } else {
            microwave::plan(microwave::MODE, &info, input.switch_id)
        };
        let mw = microwave.as_ref().map(|p| p.port);
        let buyer_drops = router::buyer_drop_entries(&info, input.switch_id);
        let mut setup = router::setup_costed(&routes, &tier1, &paid, gate, buyer_drops, microwave.as_ref());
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
            .map(|(i, &(a, l, p))| (router::costed_route_id(1000 + i as u64, &tier1, &paid, a, l, p, mw), a, l, p))
            .collect();
        let next_id = 1000 + routes.len() as u64;
        #[cfg(not(feature = "source-fairness"))]
        let sizers = input
            .local_ports
            .iter()
            .filter(|&&port| Some(port) != mw)
            .map(|&port| (port, queues::QueueSizer::new(info.queue_bytes)))
            .collect();
        let control = control::Control::new(&info, input.switch_id);
        let border = border::Border::new(&info, input.switch_id);
        let diary = diary::Diary::new(&info, input.switch_id);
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
                budget: budget::Budget::new(),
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
                microwave,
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
                if let Some(plan) = self.microwave.as_ref().filter(|p| p.port == port) {
                    out.push(actions::set_queues(port, plan.discipline(), plan.specs(self.info.queue_bytes)));
                    continue;
                }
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
            out.extend(self.diary.cache_gate(&cache_gate::blocked_for(cache_gate::BLOCKED, self.info.as_id)));
            out.extend(self.diary.offered(&self.info));
            if diary::PROBE && self.info.switches.iter().max() == Some(&self.me) {
                out.extend(diary::probes());
            }
            self.configured = true;
        } else {
            out.extend(self.size_queues(&ev.port_drops));
        }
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
        out.extend(self.log_period(ev.now_ns));
        out.push(actions::schedule_timer(control::TICK_NS));
        self.budget.admit(ev.now_ns, out)
    }

    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        self.observed.on_punt(&ev);
        let sampler = &self.sampler;
        if self.samples.on_punt(&self.info, self.me, &ev, |marked| sampler.class_at(marked)) {
            return vec![];
        }
        let before = self.beliefs();
        let (mut out, changed) = self.control.receive(&self.info, self.me, &ev);
        let (actions, border_changed) = self.border.receive(&self.info, self.me, &ev);
        out.extend(actions);
        if changed || border_changed {
            out.extend(self.reconcile());
        }
        out.extend(self.log_changes(before));
        self.budget.admit(ev.now_ns, out)
    }
}

switch_program!(A4Switch);
switch_program_sdk::policy_program!(policy::rank, policy::announce);
