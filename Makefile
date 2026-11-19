.PHONY: site test-site program program-probe test practice practice-programs test-realistic queue-bench program-fairness test-fairness test-replay rule-audit renewals settle-check round-diff cache-ixp value-agreement

program:
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_switch/Cargo.toml
	mkdir -p submission
	cp examples/a4_switch/target/wasm32-unknown-unknown/release/a4_switch.wasm submission/switch.wasm

test:
	cargo test --locked --manifest-path examples/a4_switch/Cargo.toml

practice-programs: program
	cargo build --locked --release --bin competitive_net_sim
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_starter/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_tier1/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/peering/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/backup/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/transit/Cargo.toml

practice: practice-programs
	python3 examples/a4_switch/practice.py

test-realistic: practice-programs
	A4_TEST_PROGRAM=$(CURDIR)/submission/switch.wasm cargo test --locked --release --test a4_policy_exports --test a4_transit_realistic --test a4_failures_realistic --test a4_probe_guard --test a4_border_stress --test a4_hardware --test a4_settle
	A4_TEST_PROGRAM=$(CURDIR)/submission/switch.wasm A4_SWITCH_WASM=$(CURDIR)/submission/switch.wasm cargo test --locked --release --test a4_sample_pipeline --test a4_diary_volume

queue-bench: practice-programs
	python3 examples/a4_switch/queue_bench.py $(QUEUE_BENCH_ARGS)

# Website dry run only: escape probe and log fill (see a4-notes/log-design.md).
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

site:
	cargo build --locked --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary --bin a4_traffic
	cargo build --locked --release --no-default-features --bin a4_export_audit
	-python3 tools/money/fetch.py --out runs  # harness reads NA4_KEY from the environment or ignored .env
	python3 tools/site/server.py --port 8356 --roots runs --replay-roots runs

rule-audit:
	cargo build --locked --release --no-default-features --bin a4_export_audit
	python3 -m tools.site.rule_audit

renewals:
	cargo build --locked --release --no-default-features --bin a4_export_audit
	python3 -m tools.site.renewals

settle-check:
	cargo build --locked --release --bin a4_settle_check
	target/release/a4_settle_check --wasm $(WASM) $(if $(W),--world $(W)) --rounds $(R) $(ARGS)

test-site:
	cargo build --locked --release --no-default-features --bin a4_export_audit
	cargo test --locked --release --no-default-features --test a4_export_audit_rules
	python3 -m unittest discover -s tools/site -t .
	python3 -m unittest discover -s tools/traffic -t .
	python3 -m unittest discover -s tools/network -t .

round-diff:
	python3 -m tools.money.round_diff --round $(R)

cache-ixp:
	python3 -m tools.valuation.cache_ixp $(ARGS)

value-agreement:
	cargo build --locked --release --bin competitive_net_sim
	cargo build --locked --release --bin a4_settle_check
	python3 -m tools.valuation.sweep $(ARGS)
