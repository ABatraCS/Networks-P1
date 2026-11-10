//! The controller's link beliefs before and after a callback, diffed into
//! diary records so each change is logged once with its cause.
use crate::border::Border;
use crate::control::Control;
use crate::diary::{Cause, Diary};
use std::collections::BTreeSet;
use switch_program_sdk::*;

pub struct Beliefs {
    hello_down: BTreeSet<u16>,
    probe_down: BTreeSet<u16>,
    status_down: BTreeSet<(u32, u16)>,
    measured: bool,
}

impl Beliefs {
    pub fn of(info: &wire::A4InfoW, me: u32, control: &Control, border: &Border) -> Self {
        let (probe, status): (BTreeSet<_>, BTreeSet<_>) =
            border.down(me).into_iter().partition(|(s, _)| *s == me);
        Self {
            hello_down: control
                .down(info, me)
                .into_iter()
                .filter(|(s, _)| *s == me)
                .map(|(_, p)| p)
                .collect(),
            probe_down: probe.into_iter().map(|(_, p)| p).collect(),
            status_down: status,
            measured: border.measured(),
        }
    }

    pub fn record(&self, after: &Self, diary: &mut Diary, now: u64) -> Vec<Action> {
        let mut out = Vec::new();
        for &port in self.hello_down.symmetric_difference(&after.hello_down) {
            let up = self.hello_down.contains(&port);
            out.extend(diary.link(now, port, up, Cause::Hello, 0));
        }
        for &port in self.probe_down.symmetric_difference(&after.probe_down) {
            let up = self.probe_down.contains(&port);
            let cause = if up { Cause::ProbeReply } else { Cause::ProbeSilence };
            out.extend(diary.link(now, port, up, cause, 0));
        }
        for &(origin, port) in self.status_down.symmetric_difference(&after.status_down) {
            let up = self.status_down.contains(&(origin, port));
            out.extend(diary.link(now, port, up, Cause::Status, origin));
        }
        if self.measured != after.measured {
            out.extend(diary.border(now, after.measured));
        }
        out
    }
}
