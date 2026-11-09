.PHONY: build check audit
build:
	cargo build --offline --release --lib --target wasm32-unknown-unknown --target-dir target/switch
	cargo build --offline --release --lib --no-default-features --target wasm32-unknown-unknown --target-dir target/detect
check: build
	cargo test --offline --lib
	python3 ../../scripts/check-camera-drops.py
audit:
	cargo run --offline --release --features audit --bin camera-audit --target-dir ../../target -- ../../runs/camera-drops-validation/run16.simlog ../../runs/camera-drops-validation/run16.team
