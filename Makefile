# NetworkArena build and run.
#
# BUILD
#   make              simulator + our switch program + the viewer
#   make sim          the simulator binary
#   make program      our switch program, as wasm32-unknown-unknown
#   make viewer       the browser replay bundle (viewer/web/pkg/)
#   make setup        install the wasm target (run once)
#   make clean        drop every target/ dir and the viewer bundle
#
# RUN
#   make run          one Part 1 world (no failures)
#   make run-part2    one Part 2 world, with a failure schedule
#   make sweep        every Part 1 world
#   make sweep-part2  every Part 2 world, against all three of its schedules
#   make test         the workspace unit tests
#   make serve        serve the viewer at http://localhost:8080
#
# Both run targets write $(LOG). Run one, then `make serve`, to get a replay to drag
# onto the viewer page. Override any of these on the command line, e.g.
#   make run WORLD=worlds/practice/practice-grid-003.toml
#   make run-part2 PART2_WORLD=... FAILURES=...
#   make program PROGRAM_DIR=examples/learning_switch
#   make serve PORT=9000

WASM_TARGET := wasm32-unknown-unknown
PROGRAM_DIR := examples/our_switch
SIM         := target/release/competitive_net_sim

# The crate in PROGRAM_DIR names the .wasm file, and that name need not match
# the directory (our_switch is a copy of hello_switch and still says so). Read
# it out of the manifest so this keeps working either way.
PROGRAM_NAME := $(shell sed -n 's/^name *= *"\(.*\)"/\1/p' $(PROGRAM_DIR)/Cargo.toml | head -1)
PROGRAM_WASM := $(PROGRAM_DIR)/target/$(WASM_TARGET)/release/$(PROGRAM_NAME).wasm

ALL_PROGRAMS := $(wildcard examples/*/Cargo.toml)

WORLD       := worlds/practice/practice-ring-002.toml
PART2_WORLD := worlds/practice/part2-ring-002.toml
FAILURES    := worlds/practice/failures/part2-ring-002-f001.toml
LOG         := run.simlog
PORT        := 8080

.PHONY: all sim program viewer setup test clean run run-part2 sweep sweep-part2 serve

all: sim program viewer

setup:
	rustup target add $(WASM_TARGET)

sim:
	cargo build --release

# Each example is its own workspace, so build it by manifest path.
program:
	cargo build --manifest-path $(PROGRAM_DIR)/Cargo.toml --release --target $(WASM_TARGET)
	@echo "==> $(PROGRAM_WASM)"

viewer:
	@command -v wasm-pack >/dev/null 2>&1 || { \
		echo "wasm-pack not found. Install it:"; \
		echo "  cargo install wasm-pack"; \
		exit 1; }
	./viewer/build.sh

run: sim program
	$(SIM) run-world $(WORLD) \
		--program $(PROGRAM_WASM) \
		--log $(LOG) \
		--score

run-part2: sim program
	$(SIM) run-world $(PART2_WORLD) \
		--failures $(FAILURES) \
		--program $(PROGRAM_WASM) \
		--log $(LOG) \
		--score

# The sweeps run every world even after one fails, then exit non-zero if any
# did. Stopping at the first failure would hide the rest of the picture.
sweep: sim program
	@failed=""; \
	for w in worlds/practice/practice-*.toml; do \
		echo "======== $$w"; \
		$(SIM) run-world "$$w" --program $(PROGRAM_WASM) --score \
			|| failed="$$failed $$(basename $$w .toml)"; \
	done; \
	if [ -n "$$failed" ]; then echo; echo "FAILED:$$failed"; exit 1; fi; \
	echo; echo "All Part 1 worlds passed."

sweep-part2: sim program
	@failed=""; \
	for w in worlds/practice/part2-*.toml; do \
		b=$$(basename "$$w" .toml); \
		for f in worlds/practice/failures/$$b-f*.toml; do \
			echo "======== $$b / $$(basename $$f .toml)"; \
			$(SIM) run-world "$$w" --failures "$$f" --program $(PROGRAM_WASM) --score \
				|| failed="$$failed $$(basename $$f .toml)"; \
		done; \
	done; \
	if [ -n "$$failed" ]; then echo; echo "FAILED:$$failed"; exit 1; fi; \
	echo; echo "All Part 2 runs passed."

test:
	cargo test --release

# Opening viewer/web/index.html straight off disk will not work: it loads wasm
# as a module, so it has to come over HTTP.
serve:
	@test -d viewer/web/pkg || { echo "viewer not built yet -- run: make viewer"; exit 1; }
	@echo "Serving http://localhost:$(PORT) -- drag $(LOG) onto the page."
	python3 -m http.server -d viewer/web $(PORT)

clean:
	cargo clean
	cargo clean --manifest-path viewer/Cargo.toml
	@for m in $(ALL_PROGRAMS); do cargo clean --manifest-path $$m; done
	rm -rf viewer/web/pkg
