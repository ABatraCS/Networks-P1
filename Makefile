# NetworkArena A3: build, run and read our_logger.
#
# BUILD
#   make              the simulator, our_logger's switch.wasm and its print tool
#   make sim          the simulator and simlog_dump
#   make logger       examples/our_logger as wasm32-unknown-unknown
#   make print-tool   examples/our_logger's print tool (native)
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
# SERVER
#   make print-server TEAM=run.team NAMES=customers.txt
#                     print a truth log the server sent back
#
# OTHER
#   make test         our_logger's unit tests
#   make clean        drop $(RUNDIR) and our_logger's target/

LOGGER_DIR := examples/our_logger
WASM       := $(LOGGER_DIR)/target/wasm32-unknown-unknown/release/our_logger.wasm
PRINT      := $(LOGGER_DIR)/target/release/print
SIM        := target/release/competitive_net_sim
DUMP       := target/release/simlog_dump
RUNDIR     := runs
RUN        := a

LOAD_a := 1.0
LOAD_b := 1.25
LOAD_c := 1.5

.PHONY: all sim logger print-tool setup truth truth-a truth-b truth-c print print-server test clean

all: sim logger print-tool

sim:
	cargo build --release --bin competitive_net_sim --bin simlog_dump

logger:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib

print-tool:
	cd $(LOGGER_DIR) && cargo build --release --bin print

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

test:
	cd $(LOGGER_DIR) && cargo test

clean:
	rm -rf $(RUNDIR) $(LOGGER_DIR)/target
