.PHONY: program test practice practice-programs

program:
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_switch/Cargo.toml
	mkdir -p submission
	cp examples/a4_switch/target/wasm32-unknown-unknown/release/a4_switch.wasm submission/switch.wasm

test:
	cargo test --locked --manifest-path examples/a4_switch/Cargo.toml
	cargo test --locked --manifest-path examples/our_switch/Cargo.toml

practice-programs: program
	cargo build --locked --release --bin competitive_net_sim
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_starter/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/a4_tier1/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/settlements/peering/Cargo.toml
	cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/settlements/backup/Cargo.toml

practice: practice-programs
	python3 examples/a4_switch/practice.py
