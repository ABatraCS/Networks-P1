//! Link declarations, driven by greetings and their absence.

use super::{bare, data, declarations, greeting};
use crate::control::{DEAD_AFTER_TICKS, TICK_NS};

/// A port that greeted and went quiet is declared down once; a port that
/// never greeted (a customer's) is never declared at all. The first greeting
/// declares up once, a repeat says nothing, and a greeting after a reap
/// declares up again.
#[test]
fn link_declarations_follow_greetings() {
    let mut me = bare(0, vec![1, 2]);

    let mut out = Vec::new();
    me.on_greeting(&greeting(1, 7, 0), &mut out);
    assert_eq!(declarations(&out), vec![(1, true)]);

    let mut out = Vec::new();
    me.on_greeting(&greeting(1, 7, TICK_NS), &mut out);
    assert!(declarations(&out).is_empty());

    // Port 2 carries customer traffic and never greets.
    me.on_data(&data(2, 0x0a00_0901));

    // Still within the deadline: nothing.
    let mut out = Vec::new();
    assert!(!me.reap_dead_ports(TICK_NS * DEAD_AFTER_TICKS, &mut out));
    assert!(declarations(&out).is_empty());

    // Past it: port 1 only, and only once.
    let late = TICK_NS * (DEAD_AFTER_TICKS + 2);
    let mut out = Vec::new();
    assert!(me.reap_dead_ports(late, &mut out));
    assert_eq!(declarations(&out), vec![(1, false)]);
    let mut out = Vec::new();
    assert!(!me.reap_dead_ports(late + TICK_NS, &mut out));
    assert!(declarations(&out).is_empty());

    // Back: declared up again.
    let mut out = Vec::new();
    me.on_greeting(&greeting(1, 7, late + 2 * TICK_NS), &mut out);
    assert_eq!(declarations(&out), vec![(1, true)]);
}

/// A greeting on a port first taken for a customer's means it is a switch:
/// the prefix claimed from that port is given back.
#[test]
fn a_late_greeting_takes_back_a_wrongly_claimed_prefix() {
    let mut me = bare(0, vec![1]);
    me.on_data(&data(1, 0x0a00_0901));
    assert_eq!(me.my_prefixes.len(), 1);

    me.on_greeting(&greeting(1, 7, 0), &mut Vec::new());
    assert!(me.my_prefixes.is_empty());
    assert_eq!(me.live_neighbours(), vec![7]);
}
