"""Figure 1 of the final report: our utility against par, per world and round.

Reads runs/statement-w{1..4}-r{1..9}.json and writes fig-utility-par.png beside
this script. Run from anywhere:
    uv run --with matplotlib python reports/final/make_figure.py
"""

import json
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

REPO_ROOT = Path(__file__).resolve().parents[2]
OUTPUT_PATH = Path(__file__).resolve().parent / "fig-utility-par.png"
WORLDS = range(1, 5)
ROUNDS = range(1, 10)
UTILITY_COLOR = "#257de0"  # categorical slot 1 (dataviz reference palette)
PAR_COLOR = "#666666"
TEXT_COLOR = "#191919"
GRID_COLOR = "#e5e5e5"


def load_statement(world, round_number):
    statement_path = REPO_ROOT / "runs" / f"statement-w{world}-r{round_number}.json"
    if not statement_path.exists():
        sys.exit(f"missing statement: {statement_path}")
    return json.loads(statement_path.read_text())


def world_series(world):
    statements = [load_statement(world, round_number) for round_number in ROUNDS]
    return (
        [statement["utility"] for statement in statements],
        [statement["par"] for statement in statements],
    )


def separated_label_positions(utility_end, par_end, minimum_gap=340):
    # End labels closer than minimum_gap dollars are pushed apart around their midpoint.
    if abs(utility_end - par_end) >= minimum_gap:
        return utility_end, par_end
    midpoint = (utility_end + par_end) / 2
    utility_above = utility_end >= par_end
    half_gap = minimum_gap / 2
    return (midpoint + half_gap, midpoint - half_gap) if utility_above else (midpoint - half_gap, midpoint + half_gap)


def draw_panel(axis, world):
    utility, par = world_series(world)
    rounds = list(ROUNDS)
    axis.plot(rounds, par, color=PAR_COLOR, linewidth=1.2, linestyle=(0, (4, 2)))
    axis.plot(rounds, utility, color=UTILITY_COLOR, linewidth=1.6, marker="o",
              markersize=3.2, markeredgecolor="white", markeredgewidth=0.6)
    utility_label_y, par_label_y = separated_label_positions(utility[-1], par[-1])
    axis.text(9.25, utility_label_y, "Utility", color=TEXT_COLOR, fontsize=7.5, va="center")
    axis.text(9.25, par_label_y, "Par", color=TEXT_COLOR, fontsize=7.5, va="center")
    axis.set_title(f"W{world}", loc="left", fontsize=9, color=TEXT_COLOR, pad=3)
    axis.set_xlim(0.6, 10.6)
    axis.set_ylim(1300, 4700)
    axis.set_xticks(rounds)
    axis.set_yticks([2000, 3000, 4000])
    axis.yaxis.set_major_formatter(lambda value, _: f"${value / 1000:.0f}k")
    axis.grid(axis="y", color=GRID_COLOR, linewidth=0.6)
    axis.tick_params(labelsize=7.5, colors=TEXT_COLOR, length=0)
    for side in ("top", "right", "left"):
        axis.spines[side].set_visible(False)
    axis.spines["bottom"].set_color(GRID_COLOR)


def main():
    plt.rcParams.update({"font.family": "serif", "font.serif": ["DejaVu Serif"]})
    figure, axes = plt.subplots(2, 2, figsize=(6.6, 2.9), sharex=True, sharey=True)
    for axis, world in zip(axes.flat, WORLDS):
        draw_panel(axis, world)
    for axis in axes[1]:
        axis.set_xlabel("Round", fontsize=7.5, color=TEXT_COLOR, labelpad=2)
    figure.suptitle("Our utility and par by world and round ($, from statements)",
                    x=0.01, ha="left", fontsize=9, color=TEXT_COLOR)
    figure.tight_layout(pad=0.4, h_pad=0.6, w_pad=1.0)
    figure.savefig(OUTPUT_PATH, dpi=300)
    print(f"wrote {OUTPUT_PATH}")


if __name__ == "__main__":
    main()
