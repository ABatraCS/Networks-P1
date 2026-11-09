//! The tiny program. Stage 1 punts keepalives and marks data packets
//! whose harness egress hits table 1 (S6's port toward S7, + 1). Stage 2
//! counts marked packets per source ip in a 4-way probed hash of 64 x 4
//! slots.

use std::collections::HashMap;
use switch_program_sdk::*;

pub const SLOTS: u32 = 256;
pub const TABLE: u32 = 1;
/// Per slot: the source ip + 1, written once.
pub const KEYS: u32 = 1;
/// Per slot: packets since the start.
pub const PACKETS: u32 = 2;
/// One slot: packets that found no free slot.
pub const COLLISIONS: u32 = 3;
pub const PUNT_KEEPALIVE: u32 = 1;

/// One stage; `-> @label` jumps resolve to the instruction after `label:`.
fn stage(body: &str) -> String {
    let lines: Vec<&str> = body.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
    let labels: HashMap<&str, usize> = lines
        .iter()
        .scan(0, |at, line| match line.strip_suffix(':') {
            Some(label) => Some(Some((label, *at))),
            None => {
                *at += 1;
                Some(None)
            }
        })
        .flatten()
        .collect();
    let code: Vec<String> = lines
        .iter()
        .filter(|s| !s.ends_with(':'))
        .map(|s| match s.split_once("-> @") {
            Some((jump, label)) => format!("{jump}-> {}", labels[label]),
            None => s.to_string(),
        })
        .collect();
    format!("stage alu=64 mem=8\n{}\n", code.join("\n"))
}

pub fn setup() -> ProgramSetup {
    let mut setup = ProgramSetup::new();
    setup.declare_table(TABLE, MatchKind::Exact, 1);
    setup.declare_register_array(1, SLOTS);
    setup.declare_counter_array(KEYS, SLOTS);
    setup.declare_counter_array(PACKETS, SLOTS);
    setup.declare_counter_array(COLLISIONS, 1);
    let mut code = stage(&format!(
        "
        const r0, 1
        load r1, kind
        const r2, {KIND_KEEPALIVE}
        eq r3, r1, r2
        bif r3 -> @keep
        const r2, 0
        eq r3, r1, r2
        bif r3 -> @data
        bif r0 -> @end
        keep:
        punt {PUNT_KEEPALIVE}
        bif r0 -> @end
        data:
        load r1, harness_egress
        table t{TABLE}, r1 -> m0
        end:
        noop
        "
    ));
    let probe = "
        add r6, r6, r9
        rread a1[r6] -> r7
        eq r8, r7, r1
        bif r8 -> @new
        eq r8, r7, r3
        bif r8 -> @count
    ";
    code += &stage(&format!(
        "
        loadm r0, m1
        const r1, 0
        eq r2, r0, r1
        bif r2 -> @end
        load r3, ip_src
        const r4, 1
        add r3, r3, r4
        const r5, 63
        and r6, r3, r5
        const r9, 0
        {probe}
        const r9, 64
        {probe}
        {probe}
        {probe}
        counter c{COLLISIONS}[r1], r4
        bif r4 -> @end
        new:
        rwrite a1[r6], r3
        counter c{KEYS}[r6], r3
        count:
        counter c{PACKETS}[r6], r4
        end:
        noop
        "
    ));
    match text::parse_tiny_program(&code) {
        Ok(program) => {
            setup.set_program(program);
        }
        Err(e) => panic!("the tiny program does not parse: {e:?}"),
    }
    setup
}
