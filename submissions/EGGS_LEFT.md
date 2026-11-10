# Eggs left, by difficulty

Handout: 20 hidden eggs. easy 4 (4 pts), medium 9 (8 pts), hard 7 (16 pts).
Updated Nov 8, 2026 against full feedback through claim 25 (11:24pm).
Claims used: **25 of 30; 5 remaining**. Score: **164 of 200**.

| Level | Total | Won | Left | Won eggs |
|---|---|---|---|---|
| easy | 4 | 3 | **1** | 1, 7, 17 |
| medium | 9 | 7 | **2** | 8, 9, 10, 11, 14, 18, 19 |
| hard | 7 | 6 | **1** | 6, 12, 13, 15, 16, 20 |
| all | 20 | 16 | **4** | 164 of 200 points |

Remaining egg IDs: **2, 3, 4, 5**. Their individual levels are unknown.

## Active work

| Egg lead | Category | Owner | Status |
|---|---|---|---|
| Netflix live | Customer traffic | Arnav | User confirmed on Nov 8, 2026 that this is an egg; Arnav is working on it. Egg ID and difficulty unassigned; not yet won. |

## How the levels were found

The reply never states a level. Each won egg's level is the points it
added, from `RESULT.txt` in each `runs/submit/claim-*/`:

| Egg | Claim | Points added | Level |
|---|---|---|---|
| 20 | C1 | 0 -> 16 | hard |
| 14 | C2 | 16 -> 24 | medium |
| 19 | C4 | 24 -> 32 | medium |
| 15 | C5 | 32 -> 48 | hard |
| 18 | C6 | 48 -> 56 | medium |
| 10 | C8 | 56 -> 64 | medium |
| 17 | C9 | 64 -> 68 | easy |
| 7 | C10 | 68 -> 72 | easy |
| 16 | C13 | 72 -> 88 | hard |
| 1 | C14 | 88 -> 92 | easy |
| 12 | C16 | 92 -> 108 | hard |
| 11 | C17 | 108 -> 116 | medium |
| 8 | C18 | 116 -> 124 | medium |
| 13 | C22 | 124 -> 140 | hard |
| 6 | C24 | 140 -> 156 | hard |
| 9 | C25 | 156 -> 164 | medium |

Claims 15, 19–21 and 23 won no egg; all still consume a claim.
Claims 17–22 are preserved in the corresponding feedback-only RESULT.txt
folders, with C18 in `runs/submit/claim-echo-feedback/`.
The supplied history through C22 is `submissions/feedback-2026-11-08.txt`.
Detector/archive attribution for C17–C22 is recorded in the merged claim
packages and `SUBMITTED.md`; the screenshots themselves do not show hashes.

Claim 23's screenshot is transcribed in `runs/submit/claim-sync-late-start/RESULT.txt`.
It adds zero points; the difficulty counts are unchanged. Its Sync version 4
artifact attribution comes from the immediately preceding Downloads handoff,
not from filenames or hashes displayed in the screenshot.

Claim 24 won **Egg 6 · Customer · Steam polite downloader**. The screenshot
is transcribed in `runs/submit/claim-steam-headroom/RESULT.txt`; +16 points
establishes hard difficulty. Artifact attribution follows the Steam Downloads
handoff, whose bytes match the preserved preparation.

Claim 25 won **Egg 9 · Traffic · The microburst** with the camera-drops pair.
The Nov 8, 11:24pm screenshot is transcribed in
`runs/submit/claim-camera-drops/RESULT.txt`; +8 points establishes medium.
The verified Downloads pair is preserved without rebuilding.

Check: **3 x 4 + 7 x 8 + 6 x 16 = 164**; 16 won + 4 left = 20.
