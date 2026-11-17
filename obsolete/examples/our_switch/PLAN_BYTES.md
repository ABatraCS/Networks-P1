# Bytes per customer prefix, from the data plane to the controller

Plan disposition: [consolidated retired plans](../../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

## Context

For A3 the controller has no contract rates and no link sizes, and the only
load signal it gets today is per-queue drop deltas on the timer. Nothing in
the environment reads a register or counter back to the controller: no
`ActionW` reads one, `TimerEventW` carries only `port_drops`, `PuntEventW`
carries only header fields and payload. The one path out is a register
value `store`d into a punted packet's header. This plan adds a byte count
per customer (slot = T_CUST entry id) in one register array, and rides it to
the controller on the greetings we already send every tick. Customer packets
pay one extra stage (4 total, which docs/LIMITS.md:90 says costs the same
latency as 3) and 9 instructions.

## Decisions (all [claude], per "whatever's more convenient"; one-line alternative each)

| # | Decision | Alternative not taken |
|---|---|---|
| B1 | Readout rides on **greetings** (punt path). There is no timer path: `TimerEventW` has no counter field. | — |
| B2 | Count in a **4th stage** after T_CUST, in register array `a0`, indexed by the T_CUST entry id (`m2`). Stays at 4 stages = free latency. | A stage before T_PROTO would make 5 stages and cost every packet. |
| B3 | **T_CUST entry id becomes `i + 1`** (customer index, nonzero). Slot 0 collects every T_CUST miss (acks, unknown sources). | Keep id = prefix_addr and index by it: 4096-slot array can't hold a /24 address. |
| B4 | **Greeting entry in T_PROTO switches from `Punt` to `SetMeta`** so greetings reach stage 4; stage 4 ends them with `punt 89` (same `Custom(89)` reason, so `on_punt` dispatch and the test helpers are unchanged). LSA entry stays `Punt`: LSAs never reach stage 4 and carry nothing. | Branch on LSA in stage 4 too: more instructions, nothing gained. |
| B5 | **No cursor in the data plane.** The sender's `greet()` puts the slot to read in the greeting's `ip_dst` (currently `CTRL_IP`, which nothing reads). The receiver's stage 4 reads `a0[ip_dst]` and `store`s it into `ip_src` (which `on_greeting` ignores today). Rotates `0..=customers.len()` one slot per tick. | Cursor slot + wrap in registers: 4 memory accesses and a mask instead of 1 access. |
| B6 | Value is a **running total truncated to u32** (`write_field` does `value as u32`, src/packet.rs:208). Controller keeps the latest (now_ns, value) per slot; deltas use `wrapping_sub`. Wraps after 4 GB, longer than any run. | Split across ip_src + ip_dst for 64 bits: costs the slot field. |
| B7 | Contract is simulator-wide (src/sim.rs:54), so the sender's rotation range equals the receiver's slot count. | Rotate over `CUST_TABLE_MAX` if that ever changes. |

## Steps

### 1. `obsolete/examples/our_switch/src/dataplane.rs`

- Constants: `pub(crate) const A_BYTES: u32 = 0;` (register array id). Doc: slot `i+1` = customer `i` in contract order, slot 0 = T_CUST miss.
- `setup()`: `setup.declare_register_array(A_BYTES, CUST_TABLE_MAX as u32 + 1);` (SDK: switch_program_sdk/src/lib.rs:96).
- T_PROTO loop: greeting entry action → `TableAction::SetMeta { key: wire::MetaKeyW(0), value: ENTRY_GREETING }` (redundant with `result_meta`, but the table needs a non-terminating action); LSA entry unchanged. Split the loop into two `add_entry` calls or map the action per id.
- T_CUST loop: `entry(i as u64 + 1, c.prefix_addr as u64, ...)`; rewrite the comment at lines 97–98 (id is the slot now).
- `pipeline_text()`: append the stage to `lookups`. Budgets are counted statically over every instruction (src/tinyvm.rs:416-419), so sum both paths:

```
stage alu=4 mem=3
    loadm   r0, m0            # T_PROTO hit id; 0 = customer packet
    const   r1, 0
    eq      r2, r0, r1
    bif     r2 -> 8           # customer: count
    load    r3, ip_dst        # greeting: the slot the sender asked about
    rread   a0[r3] -> r4
    store   ip_src, r4        # truncated to u32
    punt    89
    loadm   r5, m2            # T_CUST hit id = slot; 0 = miss bucket
    load    r6, size
    rread   a0[r5] -> r7
    add     r7, r7, r6
    rwrite  a0[r5], r7
```
  Check the `loadm` operand order against switch_program_types/src/text.rs:272 (header grammar at the top of that file) before writing it; the `store ip_src, rN` form matches the existing clamp stage.
- Module doc (lines 5–10): add step 4.
- `Load`: add `pub(crate) bytes: BTreeMap<u32, (u64, u32)>` (slot → (now_ns of the reading, running total)), plus `fn record_bytes(&mut self, slot: u32, now_ns: u64, total: u32)`. Slot `k ≥ 1` ↔ `customers[k-1]`.

### 2. `obsolete/examples/our_switch/src/control.rs`

- `greet()`: replace `CTRL_IP` with the slot: `let slot = self.tick % (self.customers.len() as u32 + 1);` and pass it as `ip_dst`. Drop `CTRL_IP` (tests/mod.rs:16,33 import it; see step 3) or keep it as the doc-only constant; dropping is less code.
- `on_greeting()`: first thing, `if (ev.ip_dst as usize) <= self.customers.len() { self.load.record_bytes(ev.ip_dst, ev.now_ns, ev.ip_src); }`. The bounds check is what keeps the old test helper's `ip_dst = CTRL_IP` harmless.

### 3. Tests `obsolete/examples/our_switch/src/tests/`

- `queues.rs:36`: expected id becomes `i as u64 + 1`.
- `mod.rs:33`: greeting helper `ip_dst` → `0` (or take a slot parameter).
- New test in `queues.rs`: feed `on_punt` a greeting with `ip_dst: 2, ip_src: 5000` and assert `load.bytes[&2] == (now, 5000)`; a greeting with an out-of-range `ip_dst` records nothing.

### 4. `obsolete/examples/our_switch/DESIGN.md`

Append B1–B7 to the decision log tagged **[claude]**, with the "why" from the table, plus the user's request tagged **[user]**: bytes per prefix to the controller, punt or timer, least LOC, environment primitives, customer-packet latency first. Open questions: a switch whose neighbours are all dead or CPU-failed gets no readout (only incoming greetings trigger it); per-customer totals are per switch, not per egress port.

## Verification

```sh
cargo test --manifest-path obsolete/examples/our_switch/Cargo.toml   # id assertion + new readout test
make program                                                 # parser + validator accept the 4-stage program
make run WORLD=worlds/practice/a2p1-ring-020.toml            # card unchanged: link_up only, floors as before
cargo run -- simulate ... --log /tmp/bytes.simlog            # or ROUTING_SIMLOG on the relevant test
```
In the simlog, `PacketPunted` frames for proto 89 must show `ip_src` growing over time for `ip_dst` = 1..N on a loaded switch, and 0 for a slot whose customer sends nothing. That proves the data plane wrote the values without any wasm-side logging. Then `make sweep` at the five loads to confirm the extra stage changed nothing measurable.
