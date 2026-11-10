//! A4 starting point: agreement-selected routes plus A2-style class queues
//! and hello/sequence-numbered link-state failover inside our own AS.
mod control;
#[path = "../../our_switch/src/lsa.rs"]
mod lsa;
#[path = "../../a4_starter/src/policy.rs"]
mod policy;
mod queues;
mod router;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use switch_program_sdk::*;

pub struct A4Switch {
    me: u32,
    info: wire::A4InfoW,
    ports: Vec<u16>,
    control: control::Control,
    installed: Vec<(u64, u32, u8, u16)>,
    next_id: u64,
    configured: bool,
}

/// Only rank exits offered by the platform. MED keeps backup sellers from
/// returning a buyer's traffic through the town it just came from.
fn exit_rank(r: &wire::A4RouteW, inside: u32) -> Option<u64> {
    Some(inside as u64 + r.med as u64)
}

impl A4Switch {
    fn reconcile(&mut self) -> Vec<Action> {
        let down = self.control.down(&self.info, self.me);
        let routes = router::table(&self.info, self.me, &down, exit_rank);
        router::reinstall(&mut self.installed, &routes, &mut self.next_id)
    }
}

impl SwitchProgram for A4Switch {
    fn init(_: u32, _: Vec<u16>) -> (Self, ProgramSetup) {
        panic!("a4_switch requires init_with and an A4 world")
    }

    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let info = input.a4.expect("a4_switch requires an A4 world");
        let routes = router::table(&info, input.switch_id, &BTreeSet::new(), exit_rank);
        let setup = router::setup(&routes);
        let installed = routes
            .iter()
            .enumerate()
            .map(|(i, &(a, l, p))| (1000 + i as u64, a, l, p))
            .collect();
        let next_id = 1000 + routes.len() as u64;
        let control = control::Control::new(&info, input.switch_id);
        (
            Self {
                me: input.switch_id,
                info,
                ports: input.local_ports,
                control,
                installed,
                next_id,
                configured: false,
            },
            setup,
        )
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = Vec::new();
        if !self.configured {
            for &port in &self.ports {
                out.push(actions::set_queues(
                    port,
                    Discipline::Drr,
                    queues::specs(self.info.queue_bytes),
                ));
            }
            self.configured = true;
        }
        let (actions, changed) = self.control.tick(&self.info, self.me, ev.now_ns);
        out.extend(actions);
        if changed {
            out.extend(self.reconcile());
        }
        out.push(actions::schedule_timer(control::TICK_NS));
        out
    }

    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let (mut out, changed) = self.control.receive(&self.info, self.me, &ev);
        if changed {
            out.extend(self.reconcile());
        }
        out
    }
}

switch_program!(A4Switch);
switch_program_sdk::policy_program!(policy::rank, policy::announce);
