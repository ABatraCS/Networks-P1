# House rules for implementers (repo: /home/abatra/sources/class/cs356/Networks-P1)

## Hard limits (course rule R34 and AGENTS.md; no exceptions)

- Never reach the course website or its API by any means. Do not run
  `make site`, `tools/money/fetch.py`, `harness/tools/na4.py`, `pad.py init`
  or `pad.py refresh`. No curl/wget/HTTP clients. Work only from files
  already in the repo (`runs/`, `rules.json`, `worlds/`, etc.).
- Never read, print, copy or stage `.env`, and never touch `NA4_KEY`.
- Never write code that acts on the website (submit, bid, sign, offer,
  trade, chat, install, change settings) or polls it.
- Do not share switch programs outside the repo.

## Git

- Stay on the current branch `abatra/tooling-plans`. Do not create, switch,
  rebase, reset or push branches. Do not amend commits you did not create
  in this task.
- Commit only the files your task names (plus a test fixture if the task
  calls for one). Never `git add -A` or `git add .`.
- Never commit anything under `.superpowers/`.
- Conventional Commits: `type(scope): Description` (subject as given in your
  brief). Body: headings and bullets, no paragraphs; wrap every line at 72
  columns.

## Code style (from the user's CLAUDE.md)

- Minimum code that solves the task; no speculative features or config.
- Descriptive names; prefer functional patterns.
- Error handling: never fail silently; errors name the input that caused them.
- One block comment allowed at the top of a new file; otherwise only short
  comments where a detail is critical. No multi-line prose comments.
- Small files, one purpose each. Follow existing patterns in neighbouring
  files (read one or two before writing).
- TDD: write the failing tests first, run them and record the failure,
  then implement. Descriptive test names, tests beside the code they test.
- No new compiler warnings, and pristine test output.

## Context

You do not need to read the AGENTS.md session-start reading list (PDFs,
handouts); the controller has. Read only what your brief and dispatch name,
plus the code you touch and its neighbours.
