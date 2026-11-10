# NetworkArena A3: build, run and read our_logger, and score our detectors.
#
# BUILD
#   make              the simulator, our_logger's switch.wasm, its print tool
#                     and every detector
#   make sim          the simulator and simlog_dump
#   make logger       examples/our_logger as wasm32-unknown-unknown: the truth-run switch
#                     for the hidden grid (S7 logs, 64 KB limit)
#   make logger-claim the same with only the `switch` feature: no LINKS, ROUTES,
#                     egress or MINTTL, small enough for a claim log (24 KB limit)
#   make logger-delay the claim for egg 24 (S1-S2 asymmetric delay): `delay` feature,
#                     S1 logs, only S1 and S2 send LATENCY, LINKS and CAPACITY (24 KB)
#   make logger-linkfail the claim for eggs 25 and 26 (links down together; link 1-6
#                     flapping): `linkfail` feature, S1 logs, only the ends of 0-1,
#                     10-11 and 1-6 send, and only those links' SILENT/HEARD
#   make logger-portstats the claim for eggs 28 and 29 (12-13 capacity drop, 6-7 lossy hop):
#                     `portstats` feature, S12 logs, only the ends of 12-13 and 6-7 send
#                     LINKS, DROPS and LATENCY for that link's port, and CAPACITY (24 KB)
#   make logger-traffic the claim for eggs 31 (UDP flood at S2) and 32 (Login stops at
#                     S8): `traffic` feature, S3 logs, only S2 and S8 send TRAFFIC (24 KB)
#   make check-31     egg 31 on worlds/traffic (grid worlds), with logger-traffic
#   make logger-delay1314
#                     the claim for egg 27 (13-14 slow both ways): `delay1314` feature,
#                     S14 logs, only S13 and S14 send LATENCY, LINKS and CAPACITY (24 KB)
#   make logger-practice, make logger-claim-practice
#                     the two above with the `practice` feature, for the 6-switch
#                     practice network (S1 logs; a practice claim stops at 16 KB).
#                     Every practice run and check below uses these.
#   make print-tool   examples/our_logger's print tool (native)
#   make detectors    every detector in examples/our_detectors as wasm32-unknown-unknown
#   make setup        install the wasm target (run once)
#
# RUN (practice network)
#   make truth        all three practice truth runs: a at 1.0, b at 1.25, c at 1.5
#                     (logger-practice)
#   make truth-a      one of them (also truth-b, truth-c)
#   make print        print run a's team log as tables (RUN=b or RUN=c for the others)
#   make stress       a long, loaded truth run on the hidden grid, and a check that
#                     nothing overflowed: the 64 KB cap, the 4096 B timer input, the
#                     log's counter widths, lost reports. STRESS_WORLD (run-c),
#                     STRESS_LOAD (1.6) and DURATION_MS (50000) can be set; RUN=stress
#                     then prints its log
#   make truth-like   truth run 1's world (worlds/truth-like/run1.toml: its ranges,
#                     32-customer contract and plants) with logger, at each of
#                     TRUTH_LIKE_LOADS (1.0 1.25 1.5, and 2.0 3.0 as padding),
#                     checked as `stress` is; then its 1.0 traffic against run 1's
#   make truth-like-1.5  one load (any in TRUTH_LIKE_LOADS)
#
#   Each run writes $(RUNDIR)/run-X.team (our log), run-X.simlog (the full
#   trace) and names-X.txt (the trace's customer lines, standing in for the
#   server's customers.txt).
#
# CHECK (practice claim runs, scored as the server would)
#   make check        every practice egg: logger-claim-practice with that egg's detector
#   make check-21     one egg (also check-22, check-23)
#   make check-24     egg 24 on worlds/asym12 (grid worlds), with logger-delay
#   make check-30     egg 30 on worlds/traceroute (grid worlds), with logger-traceroute
#   make check-25     egg 25 on worlds/linkfail (grid worlds), with logger-linkfail
#   make check-28     egg 28 on worlds/lossy (grid worlds), with logger-portstats
#   make check-29     egg 29 on worlds/lossy (grid worlds), with logger-portstats
#   make check-26     egg 26 on worlds/linkfail (grid worlds), with logger-linkfail
#   make check-27     egg 27 on worlds/slow1314 (grid worlds), with logger-delay1314
#   make check-34     egg 34 on worlds/ladder (grid worlds), with logger-ladder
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
DELAY_WASM := $(LOGGER_DIR)/target/delay/wasm32-unknown-unknown/release/our_logger.wasm
PORTSTATS_WASM := $(LOGGER_DIR)/target/portstats/wasm32-unknown-unknown/release/our_logger.wasm
DELAY1314_WASM := $(LOGGER_DIR)/target/delay1314/wasm32-unknown-unknown/release/our_logger.wasm
PRACTICE_WASM       := $(LOGGER_DIR)/target/practice/wasm32-unknown-unknown/release/our_logger.wasm
PRACTICE_CLAIM_WASM := $(LOGGER_DIR)/target/claim-practice/wasm32-unknown-unknown/release/our_logger.wasm
LINKFAIL_WASM := $(LOGGER_DIR)/target/linkfail/wasm32-unknown-unknown/release/our_logger.wasm
PRINT      := $(LOGGER_DIR)/target/release/print
DETECT_DIR := examples/our_detectors
DETECT_OUT := $(DETECT_DIR)/target/wasm32-unknown-unknown/release
SIM        := target/release/competitive_net_sim
DUMP       := target/release/simlog_dump
RUNDIR     := runs
RUN        := a

STRESS_WORLD ?= worlds/practice/truth/run-c.toml
STRESS_LOAD  ?= 1.6
DURATION_MS  ?= 50000

TRUTH_LIKE       := worlds/truth-like/run1.toml
TRUTH_LIKE_LOADS ?= 1.0 1.25 1.5 2.0 3.0
TRUTH_LIKE_RUNS  := $(sort truth-like-1.0 $(TRUTH_LIKE_LOADS:%=truth-like-%))

# make truth-suite: build and audit all controlled truth-like cases.
# make truth-suite SUITE_CASES="baseline cam-wire-loss" SUITE_LOAD=1.5
# make truth-suite-generate: generate worlds only, without building/running.
SUITE_CASES   ?= all
SUITE_LOAD    ?= 1.0
SUITE_TIMEOUT ?= 180
SUITE_OUT     ?= $(RUNDIR)/truth-suite

LOAD_a := 1.0
LOAD_b := 1.25
LOAD_c := 1.5

DETECTOR_21 := egg21_broken_link
DETECTOR_22 := egg22_long_pause
DETECTOR_23 := egg23_scanner
DETECTOR_24 := egg24_asym_delay
DETECTOR_30 := egg30_traceroute
DETECTOR_25 := egg25_two_links_down
DETECTOR_28 := egg28_cap_12_13
DETECTOR_29 := egg29_lossy_6_7
DETECTOR_26 := egg26_flap_1_6

.PHONY: all sim logger logger-claim logger-practice logger-claim-practice logger-delay print-tool detectors setup truth truth-a truth-b truth-c stress print print-server \
        truth-like $(TRUTH_LIKE_RUNS) truth-suite truth-suite-generate \
        check check-21 check-22 check-23 check-24 check-30 practice-check test clean \
        logger-linkfail check-25 check-26 \
        logger-portstats check-28 check-29
DETECTOR_27 := egg27_slow_13_14

.PHONY: logger-delay1314 check-27

all: sim logger logger-claim logger-practice logger-claim-practice print-tool detectors

sim:
	cargo build --release --bin competitive_net_sim --bin simlog_dump

logger:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib

# Its own target dir, so the two builds never overwrite each other's wasm.
logger-claim:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch --target-dir target/claim

logger-delay:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,delay --target-dir target/delay

# The claim for egg 30 (traceroute): `traceroute` feature, S4 logs, every
# switch sends only its MINTTL rows at TTL 8 or under (24 KB).
TRACEROUTE_WASM := $(LOGGER_DIR)/target/traceroute/wasm32-unknown-unknown/release/our_logger.wasm
.PHONY: logger-traceroute
logger-traceroute:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,traceroute --target-dir target/traceroute
# The claim for egg 34 (Mapper's TTL ladder all run): `ladder` feature, S4
# logs and only S4 sends, only HOST_TTLS (24 KB).
LADDER_WASM := $(LOGGER_DIR)/target/ladder/wasm32-unknown-unknown/release/our_logger.wasm
.PHONY: logger-ladder
logger-ladder:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,ladder --target-dir target/ladder
logger-linkfail:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,linkfail --target-dir target/linkfail
logger-portstats:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,portstats --target-dir target/portstats
TRAFFIC_WASM := $(LOGGER_DIR)/target/traffic/wasm32-unknown-unknown/release/our_logger.wasm
.PHONY: logger-traffic
logger-traffic:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,traffic --target-dir target/traffic

# Egg 31 (UDP flood into S2) on worlds/traffic, with logger-traffic. Needs
# the simulator built (make sim); it is not a prerequisite here, so a
# worktree can use a symlinked one.
DETECTOR_31 := egg31_udp_flood_s2
.PHONY: check-31
check-31: logger-traffic detectors
	scripts/practice-check.py --worlds worlds/traffic --switch $(TRAFFIC_WASM) --detect $(DETECT_OUT)/$(DETECTOR_31).wasm --egg 31 --jobs 3
logger-delay1314:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,delay1314 --target-dir target/delay1314

logger-practice:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --features practice --target-dir target/practice

logger-claim-practice:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib \
	    --no-default-features --features switch,practice --target-dir target/claim-practice

print-tool:
	cd $(LOGGER_DIR) && cargo build --release --bin print

detectors:
	cd $(DETECT_DIR) && cargo build --release --target wasm32-unknown-unknown

setup:
	rustup target add wasm32-unknown-unknown

truth: truth-a truth-b truth-c

truth-a truth-b truth-c: truth-%: sim logger-practice
	@mkdir -p $(RUNDIR)
	$(SIM) run-world worlds/practice/truth/run-$*.toml --load-scale $(LOAD_$*) \
	    --program $(PRACTICE_WASM) --team-log $(RUNDIR)/run-$*.team --log $(RUNDIR)/run-$*.simlog
	$(DUMP) $(RUNDIR)/run-$*.simlog | grep ' customer ' > $(RUNDIR)/names-$*.txt

# STRESS_WORLD moved onto the 15-switch grid (LOGGER is S7), run for
# DURATION_MS at STRESS_LOAD; the simulator's output goes to stress.out.
stress: sim logger print-tool
	@mkdir -p $(RUNDIR)
	scripts/make-grid-world.py $(STRESS_WORLD) $(RUNDIR)/stress.toml
	sed -i 's/^duration_ms = .*/duration_ms = $(DURATION_MS)/' $(RUNDIR)/stress.toml
	$(SIM) run-world $(RUNDIR)/stress.toml --load-scale $(STRESS_LOAD) --program $(WASM) \
	    --team-log $(RUNDIR)/run-stress.team --log $(RUNDIR)/run-stress.simlog > $(RUNDIR)/stress.out 2>&1 \
	    || { cat $(RUNDIR)/stress.out; false; }
	$(DUMP) $(RUNDIR)/run-stress.simlog > $(RUNDIR)/stress.dump
	grep ' customer ' $(RUNDIR)/stress.dump > $(RUNDIR)/names-stress.txt
	scripts/stress-check.py --team $(RUNDIR)/run-stress.team --dump $(RUNDIR)/stress.dump \
	    --out $(RUNDIR)/stress.out --run-ms $(DURATION_MS) \
	    --cap $$(sed -n 's/^log_cap_bytes = //p' $(RUNDIR)/stress.toml)

# Plants cut S5 off from 30.95 s to 36 s, as in run 1, so its TRAFFIC for
# 30-34 can't arrive. A check's FAIL is printed but doesn't stop the rest.
truth-like: $(TRUTH_LIKE_RUNS)
	scripts/traffic-vs-run1.py submissions/run1/team.log $(RUNDIR)/truth-like/1.0.team

$(TRUTH_LIKE_RUNS): truth-like-%: sim logger
	@mkdir -p $(RUNDIR)/truth-like
	$(SIM) run-world $(TRUTH_LIKE) --load-scale $* --program $(WASM) \
	    --team-log $(RUNDIR)/truth-like/$*.team --log $(RUNDIR)/truth-like/$*.simlog \
	    > $(RUNDIR)/truth-like/$*.out 2>&1 || { cat $(RUNDIR)/truth-like/$*.out; false; }
	$(DUMP) $(RUNDIR)/truth-like/$*.simlog > $(RUNDIR)/truth-like/$*.dump
	-scripts/stress-check.py --team $(RUNDIR)/truth-like/$*.team --dump $(RUNDIR)/truth-like/$*.dump \
	    --out $(RUNDIR)/truth-like/$*.out --expect-gap 5:30-34 \
	    --run-ms $$(sed -n 's/^duration_ms = //p' $(TRUTH_LIKE))

truth-suite-generate:
	python3 scripts/truth-suite.py --output "$(SUITE_OUT)"

# Audit failures propagate after the script finishes all selected cases.
truth-suite: sim logger
	python3 scripts/truth-suite.py --output "$(SUITE_OUT)" --program "$(WASM)" \
	    --run $(SUITE_CASES) --load $(SUITE_LOAD) --timeout $(SUITE_TIMEOUT)

print: print-tool
	$(PRINT) $(RUNDIR)/run-$(RUN).team --names $(RUNDIR)/names-$(RUN).txt

print-server: print-tool
	$(PRINT) $(TEAM) $(if $(NAMES),--names $(NAMES))

check: check-21 check-22 check-23

check-24: sim logger-delay detectors
	scripts/practice-check.py --worlds worlds/asym12 --switch $(DELAY_WASM) --detect $(DETECT_OUT)/$(DETECTOR_24).wasm --egg 24

# Three jobs and TMPDIR under $(RUNDIR): each run is a 40 s grid world,
# and the team logs stay off /tmp.
check-30: sim logger-traceroute detectors
	@mkdir -p $(RUNDIR)/tmp
	TMPDIR=$(CURDIR)/$(RUNDIR)/tmp scripts/practice-check.py --jobs 3 --worlds worlds/traceroute \
	    --switch $(TRACEROUTE_WASM) --detect $(DETECT_OUT)/$(DETECTOR_30).wasm --egg 30
# Egg 34 on worlds/ladder. Like check-31, the simulator is not a
# prerequisite, so a worktree can use a symlinked one.
DETECTOR_34 := egg34_ladder
.PHONY: check-34
check-34: logger-ladder detectors
	@mkdir -p $(RUNDIR)/tmp
	TMPDIR=$(CURDIR)/$(RUNDIR)/tmp scripts/practice-check.py --jobs 3 --worlds worlds/ladder \
	    --switch $(LADDER_WASM) --detect $(DETECT_OUT)/$(DETECTOR_34).wasm --egg 34
check-25: sim logger-linkfail detectors
	scripts/practice-check.py --worlds worlds/linkfail --switch $(LINKFAIL_WASM) --detect $(DETECT_OUT)/$(DETECTOR_25).wasm --egg 25 --jobs 3
check-28: sim logger-portstats detectors
	scripts/practice-check.py --worlds worlds/lossy --switch $(PORTSTATS_WASM) --detect $(DETECT_OUT)/$(DETECTOR_28).wasm --egg 28 --jobs 3

check-29: sim logger-portstats detectors
	scripts/practice-check.py --worlds worlds/lossy --switch $(PORTSTATS_WASM) --detect $(DETECT_OUT)/$(DETECTOR_29).wasm --egg 29 --jobs 3
check-26: sim logger-linkfail detectors
	scripts/practice-check.py --worlds worlds/linkfail --switch $(LINKFAIL_WASM) --detect $(DETECT_OUT)/$(DETECTOR_26).wasm --egg 26 --jobs 3
check-27: sim logger-delay1314 detectors
	scripts/practice-check.py --worlds worlds/slow1314 --switch $(DELAY1314_WASM) --detect $(DETECT_OUT)/$(DETECTOR_27).wasm --egg 27

check-21 check-22 check-23: check-%: sim logger-claim-practice detectors
	scripts/practice-check.py --switch $(PRACTICE_CLAIM_WASM) --detect $(DETECT_OUT)/$(DETECTOR_$*).wasm --egg $*

practice-check: sim
	$(if $(and $(SWITCH),$(DETECT)),,$(error practice-check needs SWITCH=switch.wasm DETECT=detect.wasm))
	scripts/practice-check.py --switch $(SWITCH) --detect $(DETECT) $(foreach egg,$(EGG),--egg $(egg))

test:
	cd $(LOGGER_DIR) && cargo test
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,delay delay_
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,traceroute -- traceroute_ the_program_assembles
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,ladder -- ladder_ the_program_assembles every_record
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,linkfail linkfail_
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,portstats portstats_
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,traffic traffic_
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,delay1314 delay1314_
	cd $(LOGGER_DIR) && cargo test --no-default-features --features switch,login -- login_ the_program_assembles
	cd $(DETECT_DIR) && cargo test

clean:
	rm -rf $(RUNDIR) $(LOGGER_DIR)/target $(DETECT_DIR)/target

LOGIN_WASM := $(LOGGER_DIR)/target/login/wasm32-unknown-unknown/release/our_logger.wasm
.PHONY: logger-login check-32
logger-login:
	cd $(LOGGER_DIR) && cargo build --release --target wasm32-unknown-unknown --lib --no-default-features --features switch,login --target-dir target/login
check-32: logger-login detectors
	python3 scripts/check-login.py

# Per-source S6 -> S7 delivery accounting, independent versioned log.
.PHONY: logger-bottleneck detector-bottleneck check-bottleneck
logger-bottleneck:
	cd examples/bottleneck && cargo build --release --target wasm32-unknown-unknown --target-dir target/switch
detector-bottleneck:
	cd examples/bottleneck && cargo build --release --target wasm32-unknown-unknown --no-default-features --target-dir target/detect
check-bottleneck: sim logger-bottleneck detector-bottleneck
	cd examples/bottleneck && cargo test
	python3 scripts/check-bottleneck.py

# Persistent small TCP side stream alongside Netflix-like traffic at S3.
.PHONY: logger-netflix-side detector-netflix-side check-netflix-side
logger-netflix-side:
	cargo build --offline --release --manifest-path examples/netflix_side/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/netflix_side/target/switch
detector-netflix-side:
	cargo build --offline --release --manifest-path examples/netflix_side/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir examples/netflix_side/target/detect
check-netflix-side: sim logger-netflix-side detector-netflix-side
	cargo test --offline --manifest-path examples/netflix_side/Cargo.toml
	python3 scripts/check-netflix-side.py
	python3 scripts/test-netflix-log.py

.PHONY: audit-netflix-side
audit-netflix-side: sim logger-netflix-side
	cargo build --offline --release --manifest-path examples/netflix_side/Cargo.toml --no-default-features --features audit --bin audit
	python3 scripts/audit-netflix-side.py

# Focused S11-S12 loss measurements; no server claim is sent.
.PHONY: logger-wireloss detector-wireloss check-wireloss
logger-wireloss:
	cargo build --release --target wasm32-unknown-unknown --lib --manifest-path examples/wireloss/Cargo.toml --features switch --target-dir examples/wireloss/target/switch
detector-wireloss:
	cargo build --release --target wasm32-unknown-unknown --lib --manifest-path examples/wireloss/Cargo.toml --target-dir examples/wireloss/target/detect
check-wireloss: logger-wireloss detector-wireloss sim
	cargo build --release --bin check --features legacy --manifest-path examples/wireloss/Cargo.toml
	cargo test --features switch,legacy --manifest-path examples/wireloss/Cargo.toml
	python3 scripts/check-wireloss.py

# Full claim validation includes the independent packet-trace audit.
check-netflix-side: audit-netflix-side

.PHONY: logger-udp-catchup detector-udp-catchup check-udp-catchup
logger-udp-catchup:
	cargo build --offline --release --manifest-path examples/udp_catchup/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/udp_catchup/target/switch
detector-udp-catchup:
	cargo build --offline --release --manifest-path examples/udp_catchup/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir examples/udp_catchup/target/detect
check-udp-catchup: sim logger-udp-catchup detector-udp-catchup
	cargo test --offline --manifest-path examples/udp_catchup/Cargo.toml
	python3 scripts/check-udp-catchup.py

.PHONY: preflight-udp-catchup
preflight-udp-catchup: sim logger-udp-catchup detector-udp-catchup
	cargo test --offline --manifest-path examples/udp_catchup/Cargo.toml
	cargo test --offline --release --no-default-features --manifest-path examples/udp_catchup/Cargo.toml
	cargo build --offline --release --manifest-path examples/udp_catchup/Cargo.toml --features audit --bin audit
	python3 scripts/preflight-udp-catchup.py
	python3 scripts/test-udp-catchup-log.py

# Fortnite catch-up with exact 100 ms samples and split-burst recovery.
.PHONY: logger-udp-catchup-100ms detector-udp-catchup-100ms check-udp-catchup-100ms
logger-udp-catchup-100ms:
	cargo build --offline --release --lib --manifest-path examples/udp_catchup_100ms/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/udp_catchup_100ms/target/switch
detector-udp-catchup-100ms:
	cargo build --offline --release --lib --manifest-path examples/udp_catchup_100ms/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir examples/udp_catchup_100ms/target/detect
check-udp-catchup-100ms: sim logger-udp-catchup-100ms detector-udp-catchup-100ms
	cargo test --offline --manifest-path examples/udp_catchup_100ms/Cargo.toml
	cargo test --offline --release --no-default-features --manifest-path examples/udp_catchup_100ms/Cargo.toml
	cargo build --offline --release --features audit --bin audit --manifest-path examples/udp_catchup_100ms/Cargo.toml
	python3 scripts/check-udp-catchup-100ms.py --audit

# Truth-run-3 fixture regressions and explicitly modeled packet schedules.
.PHONY: check-fortnite-run3
check-fortnite-run3: sim logger-udp-catchup-100ms detector-udp-catchup-100ms
	cargo test --offline --manifest-path examples/udp_catchup_100ms/Cargo.toml --test run3_truth
	cargo test --offline --release --no-default-features --manifest-path examples/udp_catchup_100ms/Cargo.toml --test run3_truth
	cargo build --offline --release --features audit --bin audit --manifest-path examples/udp_catchup_100ms/Cargo.toml
	python3 scripts/check-fortnite-run3.py

# Amazon constant-host claim: fixed S7, source identity plus intermittent /24 peers.
.PHONY: logger-amazon-bot detector-amazon-bot check-amazon-bot
logger-amazon-bot:
	cargo build --offline --release --manifest-path examples/amazon_bot/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/amazon_bot/target/switch
detector-amazon-bot:
	cargo build --offline --release --manifest-path examples/amazon_bot/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir examples/amazon_bot/target/detect
check-amazon-bot: sim logger-amazon-bot detector-amazon-bot
	cargo test --offline --manifest-path examples/amazon_bot/Cargo.toml --lib
	cargo test --offline --manifest-path examples/amazon_bot/Cargo.toml --lib --no-default-features
	cargo build --offline --release --manifest-path examples/amazon_bot/Cargo.toml --no-default-features --features audit --bin audit
	python3 scripts/check-amazon-bot.py --audit

# Destination-keyed distributed UDP burst hypothesis at S2.
.PHONY: logger-ddos detector-ddos check-ddos
logger-ddos:
	cargo build --offline --release --manifest-path examples/ddos/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/ddos/target/switch
detector-ddos:
	cargo build --offline --release --manifest-path examples/ddos/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir examples/ddos/target/detect
check-ddos: sim logger-ddos detector-ddos
	cargo test --offline --manifest-path examples/ddos/Cargo.toml --lib
	cargo test --offline --manifest-path examples/ddos/Cargo.toml --lib --no-default-features
	cargo build --offline --release --manifest-path examples/ddos/Cargo.toml --no-default-features --features audit --bin audit
	python3 scripts/check-ddos.py


# Run-3 implementation and independent controlled stress validation.
RUN3_OUT ?= runs/run3-validation
RUN3_CASES ?= baseline heavy-mixed report-pressure delayed-control wire-loss addresses-2
RUN3_LOAD ?= 1.0
RUN3_TIMEOUT ?= 300
RUN3_TARGET ?= $(LOGGER_DIR)/target/run3
RUN3_WASM = $(abspath $(RUN3_TARGET))/wasm32-unknown-unknown/release/our_logger.wasm

.PHONY: logger-run3 run3-generate run3-unit run3-validation
logger-run3:
	cargo build --offline --release --manifest-path $(LOGGER_DIR)/Cargo.toml \
	    --target wasm32-unknown-unknown --lib --features run3 --target-dir $(RUN3_TARGET)

run3-generate:
	python3 scripts/run3-validation.py --output "$(RUN3_OUT)"

run3-unit:
	cargo test --offline --manifest-path $(LOGGER_DIR)/Cargo.toml --features run3
	python3 -m unittest discover -s scripts -p 'test_run3_*.py'

run3-validation: sim logger-run3
	python3 scripts/run3-validation.py --output "$(RUN3_OUT)" --run $(RUN3_CASES) \
	    --program "$(RUN3_WASM)" --sim "$(SIM)" --dump-tool "$(DUMP)" \
	    --load $(RUN3_LOAD) --timeout $(RUN3_TIMEOUT)

# Sync initial-silence hypothesis; local validation only, no submission.
.PHONY: logger-sync-late-start detector-sync-late-start check-sync-late-start
logger-sync-late-start:
	cargo build --offline --release --manifest-path examples/sync_late_start/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/sync_late_start/target/switch
detector-sync-late-start:
	cargo build --offline --release --no-default-features --manifest-path examples/sync_late_start/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/sync_late_start/target/detect
check-sync-late-start: sim logger-sync-late-start detector-sync-late-start
	cargo test --offline --manifest-path examples/sync_late_start/Cargo.toml --lib
	cargo test --offline --release --no-default-features --manifest-path examples/sync_late_start/Cargo.toml --lib
	cargo build --offline --release --features audit --bin audit --manifest-path examples/sync_late_start/Cargo.toml
	python3 scripts/check-sync-late-start.py --audit

.PHONY: check-sync-late-start-extended
check-sync-late-start-extended: sim logger-sync-late-start detector-sync-late-start
	cargo build --offline --release --features audit --bin audit --manifest-path examples/sync_late_start/Cargo.toml
	python3 scripts/check-sync-late-start-extended.py --audit

# Egg 11 many-to-one UDP flood at S7's host ports (examples/ddos_fanin).
FANIN_DIR = examples/ddos_fanin
FANIN_SWITCH = $(FANIN_DIR)/target/switch/wasm32-unknown-unknown/release/ddos_fanin.wasm
FANIN_DETECT = $(FANIN_DIR)/target/detect/wasm32-unknown-unknown/release/ddos_fanin.wasm

.PHONY: logger-ddos-fanin detector-ddos-fanin check-ddos-fanin
logger-ddos-fanin:
	cargo build --offline --release --manifest-path $(FANIN_DIR)/Cargo.toml --target wasm32-unknown-unknown --target-dir $(FANIN_DIR)/target/switch
detector-ddos-fanin:
	cargo build --offline --release --manifest-path $(FANIN_DIR)/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir $(FANIN_DIR)/target/detect
check-ddos-fanin: sim logger-ddos-fanin detector-ddos-fanin
	cargo test --offline --manifest-path $(FANIN_DIR)/Cargo.toml --lib
	cargo test --offline --manifest-path $(FANIN_DIR)/Cargo.toml --lib --no-default-features
	cargo build --offline --release --manifest-path $(FANIN_DIR)/Cargo.toml --no-default-features --features audit --bin audit
	for w in run01 run19; do \
	    $(SIM) run-world worlds/ddos-fanin/$$w.toml --load-scale 1.5 --program $(FANIN_SWITCH) \
	        --team-log $(FANIN_DIR)/target/$$w.log --log $(FANIN_DIR)/target/$$w.simlog >/dev/null && \
	    $(FANIN_DIR)/target/release/audit $(FANIN_DIR)/target/$$w.simlog || exit 1; \
	done
	python3 scripts/practice-check.py --worlds worlds/ddos-fanin --switch $(FANIN_SWITCH) --detect $(FANIN_DETECT) --egg 11

# The claim for local egg 35 (a customer sends every data packet twice):
# examples/echo, one crate for both builds; the audit checks every log row
# against an independent ledger from the full trace.
ECHO_DIR = examples/echo
ECHO_SWITCH = $(ECHO_DIR)/target/switch/wasm32-unknown-unknown/release/echo.wasm
ECHO_DETECT = $(ECHO_DIR)/target/detect/wasm32-unknown-unknown/release/echo.wasm

.PHONY: logger-echo detector-echo check-echo
logger-echo:
	cargo build --offline --release --manifest-path $(ECHO_DIR)/Cargo.toml --target wasm32-unknown-unknown --target-dir $(ECHO_DIR)/target/switch
detector-echo:
	cargo build --offline --release --manifest-path $(ECHO_DIR)/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir $(ECHO_DIR)/target/detect
check-echo: sim logger-echo detector-echo
	cargo test --offline --manifest-path $(ECHO_DIR)/Cargo.toml --lib
	cargo test --offline --manifest-path $(ECHO_DIR)/Cargo.toml --lib --no-default-features
	cargo build --offline --release --manifest-path $(ECHO_DIR)/Cargo.toml --no-default-features --features audit --bin audit
	for w in run07 run19; do \
	    $(SIM) run-world worlds/echo/$$w.toml --load-scale 1.5 --program $(ECHO_SWITCH) \
	        --team-log $(ECHO_DIR)/target/$$w.log --log $(ECHO_DIR)/target/$$w.simlog >/dev/null && \
	    $(ECHO_DIR)/target/release/audit $(ECHO_DIR)/target/$$w.simlog || exit 1; \
	done
	python3 scripts/practice-check.py --worlds worlds/echo --switch $(ECHO_SWITCH) --detect $(ECHO_DETECT) --egg 35

# The claim for egg 37 (a customer sends TCP in repeated ~2 s bursts):
# examples/netflix_burst; the audit checks every logged bin against an
# independent ledger from the full trace.
NFB_DIR = examples/netflix_burst
NFB_SWITCH = $(NFB_DIR)/target/switch/wasm32-unknown-unknown/release/netflix_burst.wasm
NFB_DETECT = $(NFB_DIR)/target/detect/wasm32-unknown-unknown/release/netflix_burst.wasm

.PHONY: logger-netflix-burst detector-netflix-burst check-netflix-burst
logger-netflix-burst:
	cargo build --offline --release --manifest-path $(NFB_DIR)/Cargo.toml --target wasm32-unknown-unknown --target-dir $(NFB_DIR)/target/switch
detector-netflix-burst:
	cargo build --offline --release --manifest-path $(NFB_DIR)/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir $(NFB_DIR)/target/detect
check-netflix-burst: sim logger-netflix-burst detector-netflix-burst
	cargo test --offline --manifest-path $(NFB_DIR)/Cargo.toml --lib
	cargo test --offline --manifest-path $(NFB_DIR)/Cargo.toml --lib --no-default-features
	cargo build --offline --release --manifest-path $(NFB_DIR)/Cargo.toml --no-default-features --features audit --bin audit
	for w in run01 run02; do \
	    $(SIM) run-world worlds/netflix-burst/$$w.toml --load-scale 1.5 --program $(NFB_SWITCH) \
	        --team-log $(NFB_DIR)/target/$$w.log --log $(NFB_DIR)/target/$$w.simlog >/dev/null && \
	    $(NFB_DIR)/target/release/audit $(NFB_DIR)/target/$$w.simlog || exit 1; \
	done
	python3 scripts/practice-check.py --worlds worlds/netflix-burst --switch $(NFB_SWITCH) --detect $(NFB_DETECT) --egg 37

# The claim for local egg 38 (two sources burst in step on S6 -> S7):
# examples/instep, one crate for both builds.
INSTEP_DIR = examples/instep
INSTEP_SWITCH = $(INSTEP_DIR)/target/switch/wasm32-unknown-unknown/release/instep.wasm
INSTEP_DETECT = $(INSTEP_DIR)/target/detect/wasm32-unknown-unknown/release/instep.wasm

.PHONY: logger-instep detector-instep check-instep
logger-instep:
	cargo build --offline --release --manifest-path $(INSTEP_DIR)/Cargo.toml --target wasm32-unknown-unknown --target-dir $(INSTEP_DIR)/target/switch
detector-instep:
	cargo build --offline --release --manifest-path $(INSTEP_DIR)/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir $(INSTEP_DIR)/target/detect
check-instep: sim logger-instep detector-instep
	cargo test --offline --manifest-path $(INSTEP_DIR)/Cargo.toml --lib
	cargo test --offline --manifest-path $(INSTEP_DIR)/Cargo.toml --lib --no-default-features
	python3 scripts/practice-check.py --worlds worlds/instep --switch $(INSTEP_SWITCH) --detect $(INSTEP_DETECT) --egg 38
