# NetworkArena build and run.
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
#   make run          one Part 1 world (no failures)
#   make run-part2    one Part 2 world, with a failure schedule
#   make sweep        every Part 1 world
#   make sweep-part2  every Part 2 world, against all three of its schedules
#
#   Every run logs. The single-world runs write $(LOG); the sweeps write one
#   simlog per run under $(LOGDIR). Pass LOGS= to a sweep to skip them, e.g.
#     make sweep LOGS=; make sweep-part2 LOGS=; make sweep-hard LOGS=
#
# GENERATE
#   make gen-hard     a deliberately hard world per family, 3 schedules each
#                     plus a fourth for the two families that can be split
#   make sweep-hard   generate that set, then run all of it
#
# Two of the families -- core_edge and thin_waist -- keep their bridges on
# purpose, so a schedule against them can cut a link the world cannot survive
# and leave some app pairs with no path at all. The scorer excuses traffic
# that could not have been delivered rather than charging it to the program;
# a failing card on those worlds is a real finding, not the partition.
#   make sweep-chords one ring_chords world per chord count, scored
#   make test         the workspace unit tests
#   make serve        build the viewer if needed, then serve it at http://localhost:8080
#
# Run anything, then `make serve`, to get a replay to drag onto the viewer page.
# Override any of these on the command line, e.g.
#   make run WORLD=worlds/practice/practice-grid-003.toml
#   make run LOG=logs/ring.simlog             # name this run's replay
#   make run-part2 PART2_WORLD=... FAILURES=...
#   make program PROGRAM_DIR=examples/learning_switch
#   make serve PORT=9000
#   make sweep LOGDIR=logs/run-a              # keep one sweep's logs apart
#   make sweep LOGS=                          # skip the logs, just score
#   make gen-hard HARD_FAMILIES="grid dumbbell" HARD_SEED=7
#   make sweep-hard HARD_SWITCHES=40 HARD_BUDGET_MS=150
#   make sweep-hard HARD_COUNT=10             # more events per schedule
#   make gen-hard HARD_EXTRA_LINKS=4          # 4 chords on the ring, more redundancy
#   make sweep-chords CHORD_VALUES="0 3 6"
#   make gen-hard HARD_PARTITIONS_THIN_WAIST=    # ordinary cuts on that world
#   make sweep-hard HARD_STORM_COUNT=24 HARD_STORM_BUDGET_MS=80
#   make gen-hard HARD_FAILFLAGS="--window-max-pct 150"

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

# Sweeps log like the single-world targets do: one simlog per run, named after
# the world (Part 1) or the failure schedule (Part 2, hard and chords), so every
# environment in the sweep lands in its own file under $(LOGDIR). That is a lot
# of bytes — a full sweep-hard runs to hundreds of megabytes — so pass LOGS= to
# skip them on a sweep you only want the scores from.
LOGS        := 1
LOGDIR      := logs

# The hard set. Three things make a world hard, and each is a knob here.
# Sparse topologies (--extra-links 0) have long paths, so a reroute has
# further to propagate. A tight recovery budget leaves less time to find
# it. More events per schedule means fewer chances to get lucky.
#
# These are regenerated in place, so treat $(HARD_DIR) as build output and
# keep anything hand-written somewhere else.
HARD_DIR        := worlds/generated
HARD_FAMILIES   := ring_chords grid hub_spoke dumbbell dual_hub core_edge thin_waist
HARD_SWITCHES   := 24
HARD_BUDGET_MS  := 300
HARD_COUNT      := 6
HARD_SEED       := 1

# Edges beyond each family's skeleton. For ring_chords this is the number of
# chords across the ring; for the others it is whatever redundancy that shape
# adds. Zero keeps the set at its hardest. Raising it loosens every family at
# once, so raise it when you want a gentler set, not to tune one topology.
HARD_EXTRA_LINKS := 0

# Which failure policy the partitionable families get. core_edge's uplinks
# outnumber its core links, so `allow` already produces a mix of ordinary
# reroutes and outright partitions. thin_waist has one bridge among
# twenty-five links, so uniform picking would almost never find it and it
# takes `only`. Set either to empty for an ordinary schedule on that world:
#   make gen-hard HARD_PARTITIONS_THIN_WAIST=
HARD_PARTITIONS_CORE_EDGE  := allow
HARD_PARTITIONS_THIN_WAIST := only

# A fourth schedule for those two families: many events, a tight budget and
# the minimum quiet between them, so the world spends a large share of the
# run in two pieces. Named f004 because sweep-hard globs $(HARD_DIR)/failures/
# hard-<family>-f*.toml -- anything else is generated and never run.
HARD_STORM_COUNT     := 12
HARD_STORM_BUDGET_MS := 100

# Appended to every gen-failures call, for the flags without a knob of their
# own, e.g. HARD_FAILFLAGS="--window-max-pct 150 --gap-max-pct 150"
HARD_FAILFLAGS :=

# The chord sweep. One ring_chords world per value in $(CHORD_VALUES), each
# with the same switch count, seed and schedules as the hard set, so the only
# thing that moves between runs is how much redundancy the ring has. Zero is a
# bare ring; every chord adds a shortcut and another way around a failure.
CHORD_VALUES := 0 1 2 4 8

.PHONY: all sim program viewer card setup test clean run run-part2 sweep sweep-part2 \
        gen-hard sweep-hard sweep-chords serve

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
		--log $(LOG) \
		--score

run-part2: sim program
	@mkdir -p $(dir $(LOG))
	$(SIM) run-world $(PART2_WORLD) \
		--failures $(FAILURES) \
		--program $(PROGRAM_WASM) \
		--log $(LOG) \
		--score

# The sweeps run every world even after one fails, then exit non-zero if any
# did. Stopping at the first failure would hide the rest of the picture.
sweep: sim program
	@failed=""; \
	logs="$(LOGS)"; \
	if [ -n "$$logs" ]; then mkdir -p $(LOGDIR); fi; \
	for w in worlds/practice/practice-*.toml; do \
		b=$$(basename "$$w" .toml); \
		echo "======== $$w"; \
		$(SIM) run-world "$$w" --program $(PROGRAM_WASM) --score \
			$${logs:+--log $(LOGDIR)/$$b.simlog} \
			|| failed="$$failed $$b"; \
	done; \
	if [ -n "$$failed" ]; then echo; echo "FAILED:$$failed"; exit 1; fi; \
	echo; echo "All Part 1 worlds passed."

gen-hard: sim
	@for fam in $(HARD_FAMILIES); do \
		w=$(HARD_DIR)/hard-$$fam.toml; \
		case "$$fam" in \
			core_edge)  part="$(HARD_PARTITIONS_CORE_EDGE)";; \
			thin_waist) part="$(HARD_PARTITIONS_THIN_WAIST)";; \
			*)          part="";; \
		esac; \
		$(SIM) gen-world "$$w" --family $$fam --seed $(HARD_SEED) \
			--switches $(HARD_SWITCHES) --extra-links $(HARD_EXTRA_LINKS) \
			--duration-ms 60000 --delivery-floor-pct 98.0 || exit 1; \
		for n in 1 2 3; do \
			$(SIM) gen-failures "$$w" $(HARD_DIR)/failures/hard-$$fam-f00$$n.toml \
				--seed $$n --count $(HARD_COUNT) \
				--recovery-budget-ms $(HARD_BUDGET_MS) \
				$${part:+--partitions $$part} $(HARD_FAILFLAGS) \
				>/dev/null || exit 1; \
		done; \
		if [ -n "$$part" ]; then \
			$(SIM) gen-failures "$$w" $(HARD_DIR)/failures/hard-$$fam-f004.toml \
				--seed 4 --count $(HARD_STORM_COUNT) \
				--recovery-budget-ms $(HARD_STORM_BUDGET_MS) \
				--first-event-ms 400 \
				--window-min-pct 100 --window-max-pct 150 \
				--gap-min-pct 100 --gap-max-pct 150 \
				--partitions $$part $(HARD_FAILFLAGS) \
				>/dev/null || exit 1; \
		fi; \
	done

# Same shape as sweep-part2: run everything, then report what failed.
# Expect failures here — that is the point of the set.
sweep-hard: sim program gen-hard
	@failed=""; \
	logs="$(LOGS)"; \
	if [ -n "$$logs" ]; then mkdir -p $(LOGDIR); fi; \
	for w in $(HARD_DIR)/hard-*.toml; do \
		b=$$(basename "$$w" .toml); \
		for f in $(HARD_DIR)/failures/$$b-f*.toml; do \
			fb=$$(basename "$$f" .toml); \
			echo "======== $$b / $$fb"; \
			$(SIM) run-world "$$w" --failures "$$f" --program $(PROGRAM_WASM) --score \
				$${logs:+--log $(LOGDIR)/$$fb.simlog} \
				|| failed="$$failed $$fb"; \
		done; \
	done; \
	if [ -n "$$failed" ]; then echo; echo "FAILED:$$failed"; exit 1; fi; \
	echo; echo "All hard worlds passed."

# Walk one family across chord counts to see where recovery starts to hold.
# Unlike the other sweeps this one does not fail the build: a bare ring is
# expected to lose runs, and the point is the score at each value, not a
# pass. Scores are printed per run under a header naming the chord count.
sweep-chords: sim program
	@mkdir -p $(HARD_DIR)/failures; \
	logs="$(LOGS)"; \
	if [ -n "$$logs" ]; then mkdir -p $(LOGDIR); fi; \
	for c in $(CHORD_VALUES); do \
		b=chords-$$c; \
		w=$(HARD_DIR)/$$b.toml; \
		$(SIM) gen-world "$$w" --family ring_chords --seed $(HARD_SEED) \
			--switches $(HARD_SWITCHES) --extra-links $$c \
			--duration-ms 60000 --delivery-floor-pct 98.0 || exit 1; \
		for n in 1 2 3; do \
			f=$(HARD_DIR)/failures/$$b-f00$$n.toml; \
			$(SIM) gen-failures "$$w" "$$f" --seed $$n --count $(HARD_COUNT) \
				--recovery-budget-ms $(HARD_BUDGET_MS) >/dev/null || exit 1; \
			echo "======== $$c chords / f00$$n"; \
			$(SIM) run-world "$$w" --failures "$$f" --program $(PROGRAM_WASM) --score \
				$${logs:+--log $(LOGDIR)/$$b-f00$$n.simlog} || true; \
		done; \
	done

sweep-part2: sim program
	@failed=""; \
	logs="$(LOGS)"; \
	if [ -n "$$logs" ]; then mkdir -p $(LOGDIR); fi; \
	for w in worlds/practice/part2-*.toml; do \
		b=$$(basename "$$w" .toml); \
		for f in worlds/practice/failures/$$b-f*.toml; do \
			fb=$$(basename "$$f" .toml); \
			echo "======== $$b / $$fb"; \
			$(SIM) run-world "$$w" --failures "$$f" --program $(PROGRAM_WASM) --score \
				$${logs:+--log $(LOGDIR)/$$fb.simlog} \
				|| failed="$$failed $$fb"; \
		done; \
	done; \
	if [ -n "$$failed" ]; then echo; echo "FAILED:$$failed"; exit 1; fi; \
	echo; echo "All Part 2 runs passed."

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
