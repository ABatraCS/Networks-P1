# NetworkArena (Assignment 2) build and run.
#
# BUILD
#   make              simulator + our switch program + the viewer
#   make sim          the simulator binary
#   make program      our switch program, as wasm32-unknown-unknown
#   make viewer       the browser replay bundle (viewer/web/pkg/)
#   make card         the one-page design card, as PDF (needs pdflatex)
#   make setup        install the wasm target (run once)
#   make clean        drop every target/ dir, the viewer bundle and the card
#
# RUN
#   make run          one world, scored, logged to $(LOG)
#   make sweep        every practice world, at each load in $(SWEEP_LOADS)
#   make curve        one world at rising load, one JSON card per load
#   make bytes        our switch's per-customer byte totals, read out of $(LOG)
#   make test         the workspace unit tests
#   make serve        build the viewer if needed, then serve it at http://localhost:8080
#
# Run anything, then `make serve`, to get a replay to drag onto the viewer page.
# The viewer draws packets, drops and installs, not queues or link load; for
# those, read the card, or its JSON (`make run JSON=card.json`).
#
# Override any of these on the command line, e.g.
#   make run WORLD=worlds/practice/a2p2-grid-006.toml
#   make run LOAD=1.5                          # every customer asks for 1.5x
#   make run LOG=logs/ring.simlog JSON=logs/ring.json
#   make program PROGRAM_DIR=examples/load_report
#   make sweep SWEEP_LOADS=1                   # just the 1x half of grading
#   make sweep LOGS=                           # skip the logs, just score
#   make curve CURVE_LOADS="0.5 1 2"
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

WORLD       := worlds/practice/a2p1-ring-020.toml
LOAD        := 1
LOG         := run.simlog
JSON        :=
PORT        := 8080

# Every world is graded at --load-scale 1 and 1.5, so the sweep runs both.
# It logs one simlog per run under $(LOGDIR), named after the world and load;
# pass LOGS= to skip them.
SWEEP_LOADS := 1 1.5
LOGS        := 1
LOGDIR      := logs

# The load-goodput curve: $(WORLD) at each of these, one card per load in
# $(CURVE_DIR). customers[].goodput_mbps in each file is the y axis.
CURVE_LOADS := 0.5 0.75 1 1.25 1.5 2
CURVE_DIR   := logs/curve

.PHONY: all sim program viewer card setup test clean run sweep curve serve bytes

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

# The design card lives next to DESIGN.md. pdflatex writes its scratch files
# beside the source, so build in that directory and sweep them up after.
CARD_TEX := $(PROGRAM_DIR)/DESIGN_CARD.tex
CARD_PDF := $(CARD_TEX:.tex=.pdf)

card: $(CARD_PDF)

$(CARD_PDF): $(CARD_TEX)
	@command -v pdflatex >/dev/null 2>&1 || { echo "pdflatex not found"; exit 1; }
	cd $(dir $<) && pdflatex -interaction=nonstopmode -halt-on-error $(notdir $<) >/dev/null
	@rm -f $(basename $<).aux $(basename $<).log $(basename $<).out
	@echo "==> $@"

run: sim program
	@mkdir -p $(dir $(LOG))
	$(SIM) run-world $(WORLD) \
		--program $(PROGRAM_WASM) \
		--load-scale $(LOAD) \
		--log $(LOG) \
		$(if $(JSON),--json $(JSON)) \
		--score

# The sweep runs every world even after one fails, then exits non-zero if any
# did. Stopping at the first failure would hide the rest of the picture.
sweep: sim program
	@failed=""; \
	logs="$(LOGS)"; \
	if [ -n "$$logs" ]; then mkdir -p $(LOGDIR); fi; \
	for w in worlds/practice/a2p*.toml; do \
		b=$$(basename "$$w" .toml); \
		for x in $(SWEEP_LOADS); do \
			echo "======== $$b @ load $$x"; \
			$(SIM) run-world "$$w" --program $(PROGRAM_WASM) --score --load-scale $$x \
				$${logs:+--log $(LOGDIR)/$$b-x$$x.simlog} \
				|| failed="$$failed $$b@$$x"; \
		done; \
	done; \
	if [ -n "$$failed" ]; then echo; echo "FAILED:$$failed"; exit 1; fi; \
	echo; echo "All worlds passed."

# Not a pass/fail target: a world is expected to fail floors at 2x. Prints the
# headline rows per load and leaves the full cards in $(CURVE_DIR).
curve: sim program
	@mkdir -p $(CURVE_DIR); \
	for x in $(CURVE_LOADS); do \
		echo "======== load $$x"; \
		$(SIM) run-world $(WORLD) --program $(PROGRAM_WASM) --score \
			--load-scale $$x --json $(CURVE_DIR)/load-x$$x.json \
			| grep -E '^ (F1|F2|F3|OVERALL)' || true; \
	done; \
	echo; echo "Cards in $(CURVE_DIR)/"

# Reads the byte reports our switch floods (protocol 91) out of a log made by
# `make run`. Does not rerun anything.
bytes:
	cargo run --manifest-path examples/our_switch/tools/bytes_report/Cargo.toml --release -- $(LOG)

test:
	cargo test --release

# Opening viewer/web/index.html straight off disk will not work: it loads wasm
# as a module, so it has to come over HTTP.
#
# The bundle is built on demand through a sub-make, not as a prerequisite:
# `viewer` is phony, so depending on it would rerun wasm-pack every time.
# The browser is opened from a background subshell because http.server
# blocks; the sleep gives it a moment to bind the port first.
serve:
	@test -d viewer/web/pkg || $(MAKE) viewer
	@echo "Serving http://localhost:$(PORT) -- drag $(LOG) onto the page."
	-@command -v xdg-open >/dev/null 2>&1 && \
		{ sleep 1; xdg-open http://localhost:$(PORT) >/dev/null 2>&1; } &
	python3 -m http.server -d viewer/web $(PORT)

clean:
	cargo clean
	cargo clean --manifest-path viewer/Cargo.toml
	@for m in $(ALL_PROGRAMS); do cargo clean --manifest-path $$m; done
	rm -rf viewer/web/pkg
	rm -f $(CARD_PDF) $(basename $(CARD_TEX)).aux $(basename $(CARD_TEX)).log $(basename $(CARD_TEX)).out
