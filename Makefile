.PHONY: program program-traced program-probe test practice practice-programs test-realistic queue-bench program-fairness test-fairness test-replay

program:
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_switch/Cargo.toml
	mkdir -p submission
	cp examples/a4_switch/target/wasm32-unknown-unknown/release/a4_switch.wasm submission/switch.wasm

# Diagnostic build with in-band trace sampling; never overwrites the default submission.
program-traced:
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_switch/Cargo.toml --features trace-sampling --target-dir examples/a4_switch/target/traced
	mkdir -p submission
	cp examples/a4_switch/target/traced/wasm32-unknown-unknown/release/a4_switch.wasm submission/switch-traced.wasm

test:
	cargo test --locked --manifest-path examples/a4_switch/Cargo.toml
	cargo test --locked --manifest-path examples/a4_switch/Cargo.toml --features trace-sampling
	cargo test --locked --manifest-path examples/our_switch/Cargo.toml

practice-programs: program
	cargo build --locked --release --bin competitive_net_sim
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_starter/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_tier1/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/settlements/peering/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/settlements/backup/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/settlements/transit/Cargo.toml

practice: practice-programs
	python3 examples/a4_switch/practice.py

test-realistic: practice-programs program-traced
	A4_TEST_PROGRAM=$(CURDIR)/submission/switch.wasm cargo test --locked --release --test a4_policy_exports --test a4_transit_realistic --test a4_home_tier1 --test a4_failures_realistic --test a4_probe_guard --test a4_border_stress --test a4_hardware --test a4_settle
	# The diary's delivery records come from trace samples, so these check the traced build.
	A4_TEST_PROGRAM=$(CURDIR)/submission/switch-traced.wasm A4_SWITCH_WASM=$(CURDIR)/submission/switch-traced.wasm cargo test --locked --release --test a4_sample_pipeline --test a4_diary_volume

queue-bench: practice-programs
	python3 examples/a4_switch/queue_bench.py $(QUEUE_BENCH_ARGS)

# Website dry run only: escape probe and log fill (see a4-notes/diary-dry-run.md).
# Never overwrites the default submission.
program-probe:
	A4_PROBE=1 cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_switch/Cargo.toml --target-dir examples/a4_switch/target/probe
	mkdir -p submission
	cp examples/a4_switch/target/probe/wasm32-unknown-unknown/release/a4_switch.wasm submission/switch-probe-dry-run.wasm

# Experimental source-prefix fairness; never overwrites the default submission.
program-fairness:
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_switch/Cargo.toml --features source-fairness --target-dir examples/a4_switch/target/fairness
	mkdir -p submission
	cp examples/a4_switch/target/fairness/wasm32-unknown-unknown/release/a4_switch.wasm submission/switch-fairness-experimental.wasm

test-fairness: program-fairness
	cargo test --locked --manifest-path examples/a4_switch/Cargo.toml --features source-fairness
	cargo test --locked --release --test a4_fairness
	A4_SWITCH_WASM=$(CURDIR)/submission/switch-fairness-experimental.wasm cargo test --locked --release --test a4_probe_guard

# Replay analyzer: unit tests plus a 3 s practice replay checked against its statement.
test-replay: practice-programs
	cargo test --locked --manifest-path tools/a4_replay/Cargo.toml
