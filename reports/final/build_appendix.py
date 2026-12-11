"""Write appendix-commits.tex: every non-merge commit on HEAD during A4, grouped by round.

A commit belongs to the first round whose cutoff comes after it, so each group is
the work done toward that round. Run from anywhere: python3 build_appendix.py
"""
import subprocess
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path

REPORT_DIR = Path(__file__).resolve().parent
OUTPUT_PATH = REPORT_DIR / "appendix-commits.tex"
SEASON_START = "2026-11-09T06:00:00Z"  # Nov 9 00:00 CT, the day the game opened
CENTRAL_TIME = timezone(timedelta(hours=-6))  # CST; the season had no DST change

# Round cutoffs in UTC, from the website's race-control log (runs/state-*.json).
ROUND_CUTOFFS = [
    ("Round 1 (Tue Nov 10, 20:00 CT)", "2026-11-11T02:00:00Z"),
    ("Round 2 (Thu Nov 12, 10:00 CT)", "2026-11-12T16:00:00Z"),
    ("Round 3 (Tue Nov 17, 22:00 CT)", "2026-11-18T04:00:00Z"),
    ("Round 4 (Thu Nov 19, 22:00 CT)", "2026-11-20T04:00:00Z"),
    ("Round 5 (Mon Nov 30, 22:00 CT)", "2026-12-01T04:00:00Z"),
    ("Round 6 (Wed Dec 2, 22:00 CT)", "2026-12-03T04:00:00Z"),
    ("Round 7 (Fri Dec 4, 22:00 CT)", "2026-12-05T04:00:00Z"),
    ("Round 8 (Mon Dec 7, 22:00 CT)", "2026-12-08T04:00:00Z"),
    ("Round 9 (Wed Dec 9, 22:00 CT)", "2026-12-10T04:00:00Z"),
    ("After the last round", "2100-01-01T00:00:00Z"),
]

LATEX_SPECIALS = {
    "\\": r"\textbackslash{}", "&": r"\&", "%": r"\%", "$": r"\$", "#": r"\#",
    "_": r"\_", "{": r"\{", "}": r"\}", "~": r"\textasciitilde{}", "^": r"\textasciicircum{}",
}


def parse_utc(timestamp):
    return datetime.fromisoformat(timestamp.replace("Z", "+00:00")).astimezone(timezone.utc)


def escape_latex(text):
    return "".join(LATEX_SPECIALS.get(char, char) for char in text)


def read_commits():
    git_command = ["git", "-C", str(REPORT_DIR), "log", "--no-merges", "--reverse",
                   f"--since={SEASON_START}", "--format=%h%x1f%aI%x1f%an%x1f%s"]
    result = subprocess.run(git_command, capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"git log failed: {result.stderr.strip()}")
    rows = [line.split("\x1f") for line in result.stdout.splitlines() if line]
    malformed = [row for row in rows if len(row) != 4]
    if malformed:
        sys.exit(f"unexpected git log line: {malformed[0]}")
    return [{"sha": sha, "at": parse_utc(date), "author": author, "subject": subject}
            for sha, date, author, subject in rows]


def round_label_for(commit_time):
    return next(label for label, cutoff in ROUND_CUTOFFS if commit_time < parse_utc(cutoff))


def short_author(name):
    return "Karmanyaah" if name.startswith("Karmanyaah") else name if name == "Claude" else "Arnav"


def commit_row(commit):
    central_date = commit["at"].astimezone(CENTRAL_TIME).strftime("%m-%d")
    return (f"\\texttt{{{commit['sha']}}} & {central_date} & {short_author(commit['author'])} & "
            f"{escape_latex(commit['subject'])} \\\\")


def round_section(label, commits):
    header = (f"\\subsection*{{{escape_latex(label)}: {len(commits)} commits}}\n"
              "\\begin{longtable}{@{}l l l p{0.70\\linewidth}@{}}\n"
              "\\toprule Commit & Date & Author & Summary \\\\ \\midrule\\endhead\n")
    return header + "\n".join(commit_row(commit) for commit in commits) + "\n\\bottomrule\n\\end{longtable}\n"


def main():
    commits = read_commits()
    if not commits:
        sys.exit("no commits found since the season start")
    labels_in_order = [label for label, _ in ROUND_CUTOFFS]
    grouped = {label: [c for c in commits if round_label_for(c["at"]) == label] for label in labels_in_order}
    sections = [round_section(label, grouped[label]) for label in labels_in_order if grouped[label]]
    OUTPUT_PATH.write_text("\n".join(sections))
    print(f"wrote {len(commits)} commits in {len(sections)} groups to {OUTPUT_PATH}")


if __name__ == "__main__":
    main()
