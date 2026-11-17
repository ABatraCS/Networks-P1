# A2 switch reference

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

Imported from [PR #12](https://github.com/ABatraCS/Networks-P1/pull/12),
commit `dfb4fc951ecd5b676a431463bc8d4a63b9ea3628`.

This is our A2 link-state switch with five fixed DRR class queues,
per-customer/per-port fair-rate policing, and a green marker that protects
traffic below each customer's guaranteed share. The original source, tests,
design notes, and byte-report tools are included.

## Build and test

Run from the repository root:

```sh
cargo test --manifest-path obsolete/examples/our_switch/Cargo.toml
cargo build --release --target wasm32-unknown-unknown --manifest-path obsolete/examples/our_switch/Cargo.toml
```

The output is `obsolete/examples/our_switch/target/wasm32-unknown-unknown/release/our_switch.wasm`.

## Compatibility with this kit

The package was renamed from `hello_switch` to `our_switch`. Initializers and
test fixtures include the current SDK's observation, harness, A4, and event
fields. The newer `Fixed` and `Withheld` sender laws use the RM queues and
marker bit; the original AIMD and rate-matching behavior is unchanged.

This is an A2 reference, not an A4-ready submission. It discovers topology and
customer prefixes through its own link-state protocol and does not use
`input.a4` or A4's agreement-selected routes. The integrated A4 submission is
`examples/a4_switch`; make further A4 changes there.

The imported design documents retain their historical paths and measurements.
PR #12 notes that some design documentation predates its class-queue changes;
consult the source and tests for the implementation at this revision. The old
A2 world files and root-level Makefile are not included here.
