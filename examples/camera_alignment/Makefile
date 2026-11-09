.PHONY: build check
build:
	cargo build --offline --release --lib --target wasm32-unknown-unknown --target-dir target/switch
	cargo build --offline --release --lib --no-default-features --target wasm32-unknown-unknown --target-dir target/detect
check: build
	cargo test --offline --lib
	cargo build --offline --release --features audit --bin alignment-audit
	python3 ../../scripts/check-camera-alignment.py
	python3 ../../scripts/check-camera-alignment-gaps.py
