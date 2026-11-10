.PHONY: build check
build:
	cargo build --offline --release --lib --target wasm32-unknown-unknown --target-dir target/switch
	cargo build --offline --release --lib --no-default-features --target wasm32-unknown-unknown --target-dir target/detect
check: build
	cargo test --offline --lib
	python3 ../../scripts/check-dropbox-no-backoff.py
