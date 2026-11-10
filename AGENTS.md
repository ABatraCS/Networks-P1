# Required A4 / P4 context

At the start of every session, before planning or changing this project, read all
of these files in full:

1. `CS356-A4-Handout-2026-11-07.pdf` — assignment, grading, schedule, and the
   complete rule book in Section 12 (R1–R34).
2. `CS356-A4-Hardware-Handout-2026-11-07.pdf` — hardware, auctions, credits,
   installation, joint bids, and trading; supplements the rule book.
3. `a4-website-guide.pdf` — submissions, agreements, website workflow, and
   failure handling.
4. `rules.json` — numerical parameters and schedules. Check its provisional
   status; do not assume this local copy reflects later course updates.
5. `docs/a4-api-guide.md` — switch and routing-policy interfaces, settlements,
   practice worlds, and hardware configuration.
6. `README.md` — repository layout, build instructions, and simulation commands.

Use the complete handouts as standing context, not just a summary. Extract PDFs
with `pdftotext -layout <file.pdf> -`; read in page ranges if output is truncated,
and inspect rendered pages when diagrams or tables need visual clarification.

Follow the rule book and hardware handout throughout the work. In particular,
R34 permits AI assistance with programs and strategy but prohibits scripting the
game website, including an agent driving a browser: a person makes every click.
Do not share switch programs with other teams or access game servers or another
team's AS except through the game.

Read the other guides under `docs/` as needed for the specific implementation.

Our default submission lives in `examples/a4_switch/`; read its `README.md`
before changing it. `make program` builds `submission/switch.wasm`, `make test`
runs the switch tests, and `make practice` compares it with the supplied
starter. `examples/our_switch/` is the A2 reference from PR #12;
`examples/a4_starter/` is the supplied A4 baseline.
