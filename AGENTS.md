# Notes for agents

For traffic investigations and detector claims, start with the
[egg-hunting playbook](docs/egg-hunting-playbook.md). It covers evidence,
independent worlds, validation, artifact provenance, and claim bookkeeping.

## After every claim run

When a claim reply comes back (a new `runs/submit/claim-*/RESULT.txt`),
update `submissions/EGGS_LEFT.md` in the same change as
`submissions/SUBMITTED.md`:

1. Find the level of any newly won egg: the points it added (4 easy,
   8 medium, 16 hard), as the reply's total minus the previous total.
2. Move it from Left to Won in the table, update "Left" and the
   "Claims used" line, and add a row to "How the levels were found".
3. If no egg was won, still update "Claims used".
4. Check the total: 4 x easy + 8 x medium + 16 x hard won = points.
