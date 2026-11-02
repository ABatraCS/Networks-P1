# NetworkArena A3: build, run and read our_logger, and score our detectors.
#
# BUILD
#   make              the simulator, our_logger's switch.wasm, its print tool
#                     and every detector
#   make sim          the simulator and simlog_dump
#   make logger       examples/our_logger as wasm32-unknown-unknown: the truth-run switch
#   make logger-claim the same without LINKS records, small enough for a claim log
#   make print-tool   examples/our_logger's print tool (native)
#   make detectors    every detector in examples/our_detectors as wasm32-unknown-unknown
#   make setup        install the wasm target (run once)
#
# RUN (practice network)
#   make truth        all three practice truth runs: a at 1.0, b at 1.25, c at 1.5
#   make truth-a      one of them (also truth-b, truth-c)
#   make print        print run a's team log as tables (RUN=b or RUN=c for the others)
#
#   Each run writes $(RUNDIR)/run-X.team (our log), run-X.simlog (the full
#   trace) and names-X.txt (the trace's customer lines, standing in for the
#   server's customers.txt).
#
# CHECK (practice claim runs, scored as the server would)
#   make check        every practice egg: our_logger's claim build with that egg's detector
#   make check-21     one egg (also check-22, check-23)
#   make practice-check SWITCH=s.wasm DETECT=d.wasm [EGG="21 23"]
#                     any two programs, as in the README; every egg without EGG
#
# SERVER
#   make print-server TEAM=run.team NAMES=customers.txt
#                     print a truth log the server sent back
#
# OTHER
#   make test         unit tests of our_logger and every detector crate
#   make clean        drop $(RUNDIR) and the target/ of our_logger and our_detectors

LOGGER_DIR := examples/our_logger
WASM       := $(LOGGER_DIR)/target/wasm32-unknown-unknown/release/our_logger.wasm
CLAIM_WASM := $(LOGGER_DIR)/target/claim/wasm32-unknown-unknown/release/our_logger.wasm
PRINT      := $(LOGGER_DIR)/target/release/print
DETECT_DIR := examples/our_detectors
DETECT_OUT := $(DETECT_DIR)/target/wasm32-unknown-unknown/release
SIM        := target/release/competitive_net_sim
DUMP       := target/release/simlog_dump
RUNDIR     := runs
RUN        := a

LOAD_a := 1.0
LOAD_b := 1.25
LOAD_c := 1.5

DETECTOR_21 := egg21_broken_link
DETECTOR_22 := egg22_long_pause
DETECTOR_23 := egg23_scanner

.PHONY: all sim logger logger-claim print-tool detectors setup truth truth-a truth-b truth-c print print-server \
        check check-21 check-22 check-23 practice-check test clean

all: sim logger logger-claim print-tool detectors

sim:
	cargo build --release --bin competitive_net_sim --bin simlog_dump

logger:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib

# Its own target dir, so the two builds never overwrite each other's wasm.
logger-claim:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch --target-dir target/claim

print-tool:
	cd $(LOGGER_DIR) && cargo build --release --bin print

detectors:
	cd $(DETECT_DIR) && cargo build --release --target wasm32-unknown-unknown

setup:
	rustup target add wasm32-unknown-unknown

truth: truth-a truth-b truth-c

truth-a truth-b truth-c: truth-%: sim logger
	@mkdir -p $(RUNDIR)
	$(SIM) run-world worlds/practice/truth/run-$*.toml --load-scale $(LOAD_$*) \
	    --program $(WASM) --team-log $(RUNDIR)/run-$*.team --log $(RUNDIR)/run-$*.simlog
	$(DUMP) $(RUNDIR)/run-$*.simlog | grep ' customer ' > $(RUNDIR)/names-$*.txt

print: print-tool
	$(PRINT) $(RUNDIR)/run-$(RUN).team --names $(RUNDIR)/names-$(RUN).txt

print-server: print-tool
	$(PRINT) $(TEAM) $(if $(NAMES),--names $(NAMES))

check: check-21 check-22 check-23

check-21 check-22 check-23: check-%: sim logger-claim detectors
	scripts/practice-check.py --switch $(CLAIM_WASM) --detect $(DETECT_OUT)/$(DETECTOR_$*).wasm --egg $*

practice-check: sim
	$(if $(and $(SWITCH),$(DETECT)),,$(error practice-check needs SWITCH=switch.wasm DETECT=detect.wasm))
	scripts/practice-check.py --switch $(SWITCH) --detect $(DETECT) $(foreach egg,$(EGG),--egg $(egg))

test:
	cd $(LOGGER_DIR) && cargo test
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch
	cd $(DETECT_DIR) && cargo test

clean:
	rm -rf $(RUNDIR) $(LOGGER_DIR)/target $(DETECT_DIR)/target
