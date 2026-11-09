.PHONY: build check
build:
	cargo build --offline --release --lib --target wasm32-unknown-unknown --target-dir target/switch
	cargo build --offline --release --lib --no-default-features --target wasm32-unknown-unknown --target-dir target/detect
	cargo build --offline --release --features audit --bins
check: build
	cargo test --offline --lib
	cargo test --offline --release --no-default-features --lib
	python3 ../../scripts/check-steam-headroom.py --audit
