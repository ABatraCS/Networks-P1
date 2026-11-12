# The Fortnite player lags: truth-run evidence

**Hypothesis:** one of the unwon eggs is the Fortnite player lagging. An
outside hint, not verified, says it is egg 13. Nothing here has been
claimed.

**What the runs show:**
- **Every fifth second, the Fortnite player sends nothing.** The second
  after, it sends double.
- **Nothing is lost.** The stalled second's packets arrive in the next
  one: they are held for about a second, then let go together.
- **Both runs show it, at the same seconds.** No other sender does it.

**Confidence:**
- **High** that it happens.
- **Medium** that it is an egg. See "Against".

## Who it is

| | Truth run 2 (tracked) |
|---|---|
| **Fortnite player** | 10.42.152.200/32 at S2, carved out of Fortnite's 10.42.152.0/24 |
| **Sends** | numbered 200-byte UDP, about 47 pkt/s, along S2 S3 S4 to Fortnite at S4 (10.31.43.0/24) |
| **Receives** | nothing: 0 UDP packets all run |
| **Its sibling** | Fortnite 10.42.152.0/24 at S2: 273-274 pkt/s of 200 B to the same Fortnite at S4, by the same path, and 289 pkt/s back |

**Where the player's packets go:**
- **Route:** run 2's ROUTES give `Fortnite player data from S2: S2 S3
  S4 host`.
- **Delivery:** every second, what Fortnite at S4 receives is what the
  sibling sent plus what the player sent. The difference is 0 in the
  player's silent seconds, 93-95 in its double seconds, and 45-48 in the
  rest.
- So the player sends to the same /24 as its sibling.

**Run 1** tracked neither Fortnite: both are in "unknown". See "Method".

## The pattern

Seconds by their place in the 5-second cycle (0 = seconds 0, 5, 10 ...
35):

| Place in cycle | Run 2: player sent | Run 2: Fortnite at S4 received | Run 1: 200 B UDP into S2 | Run 1: UDP delivered at S4 |
|---|---|---|---|---|
| **0** (0, 5 ... 35) | **0** | 273-274 | 218-219 | 218-219 |
| **1** (1, 6 ... 36) | **93-94** | 367-368 | 293-295 | 294-295 |
| **2-4** | 46-47 | 319-321 | 255-257 | 255-257 |

**Reading run 1's columns:**
- **Fortnite's own rate is the place-0 value (219).** That is the only
  200-byte UDP at S2 while the player is silent.
- **So the player adds 0, then about 75, then about 37 a second.** Run 2
  is busier: 47 a second.
- **Same seconds, same shape** in both runs, despite a new seed and a
  heavier load.

The full per-second series are under "Reproduce".

## Why it reads as lag

- **Held, not lost:**
  - Each silent second is followed by a double second, 8 times in each
    run: seconds 0 and 1, 5 and 6, ... 35 and 36.
  - The receiver at S4 sees the same zero and the same double, at the
    same seconds. The packets arrive late, not never.
- **Not an on/off sender:** on/off senders don't make up the gap. They
  come back at their usual rate:
  - Amazon shoppers: 8 s on, 8 s off.
  - Netflix live: 2 s on, 2 s off.
  - Dropbox and Sync.
- **At the player's end, not on a link between switches:**
  - The sibling takes the same S2 S3 S4 path and is flat at 273-274
    every second.
  - The silence is already there where the player's packets enter, at
    S2's host port.
  - So whatever holds them is at the player's host or its access link.
- **Not our logger:**
  - Other S2 customers have their rows in those seconds (the sibling's
    274).
  - S4, another switch's record, shows the same pattern.
  - Run 1 used a different logger build.
- **One of a kind:** a scan of every per-customer column in run 2 finds
  nothing else with three or more cases of "a silent second, then 1.7x
  the median".
- **Nothing in the kit does it:**
  - The `fortnite` preset is constant rate (`src/world.rs`).
  - The `pause` plant drops demand to zero and keeps no backlog
    (`FlowEngine::offered` in `src/flow.rs`), so it can't produce the
    catch-up.
  - Something outside the kit's presets and plants is doing this.

## Against, and what the logs can't say

- **It may be the customer's own setup, not an egg:**
  - The hidden network's presets aren't ours to see.
  - Run 2's notes filed it as background.
- **Numbered packets:**
  - `ODDS.md` treats numbered packets as a sign of a configured app,
    so of background.
  - Egg 1 (Netflix side channel) was numbered traffic too, so this
    doesn't count against it.
- **The shape within a second is unknown:**
  - Both runs log per second.
  - Whether the held packets arrive in one burst or spread over the
    next second can't be told.
  - Every packet of a silent second arrives in the next one, so the
    hold lasts until the next second starts, and less than 2 s.
- **The egg number can't be checked from logs:**
  - Won eggs come in category blocks: 1 Customer; 7 and 10 Traffic;
    14-16 Link; 17-20 Failure.
  - If that holds, 13 is a Traffic or Link egg, not a Customer one.
- **Run 1 rests on an assumption:**
  - Its 200-byte column assumes the unknown UDP into S2 is only 200-byte
    and 64-byte packets: Fortnite and the player, Ping's peer and the
    Home users flood.
  - The S4 column needs no assumption: every packet there is exactly
    200 bytes.

## Correction to earlier notes

Both notes read this as an on/off cycle; the double second says
otherwise. They are not edited here:
- `runs/submit/run2/FINDINGS.md`, "Pauses: ... The Fortnite player's
  cycle".
- `runs/submit/run2/ODDS.md`, background "Fortnite player: 4 s on,
  1 s off", under 2%.

## What a claim would need

A sketch, not built:

- **Log:**
  - Per S2 host port, UDP packets sent in finer bins than a second
    (100 ms).
  - Every second, zeros included once a port is active.
  - Plus UDP delivered to the port, and the /24 its UDP goes to.
- **Rule:**
  - Four or more silences of 0.5 s or longer.
  - Each followed, in the next second, by a normal second plus at least
    half of what the silence held back.
- **Recognise the player by its traffic.** Ranges are reshuffled. It
  sends one-way UDP to a /24 that another S2 port also sends to, and
  gets nothing back.
- **Near misses to expect:**
  - Plain pauses, with no catch-up.
  - A single lag.
  - Another customer lagging. At S2, Jane Street also sends 200-byte
    UDP toward S4, and the sibling Fortnite shares the player's
    destination.

## Method

- **Run 2:** customer-delta records (tag 18) from `runs/submit/run2/team.log`,
  carried forward as `held.rs` does. They are decoded with
  `scripts/stress-check.py`'s decoder and match `print --detail`.
  Customers: player c25, sibling c24, Fortnite at S4 c21.
- **Run 1:** TRAFFIC records (tag 4) for "unknown" (customer 0) from
  `runs/submit/run1/team.log`:
  - UDP entering at S2, numbered (class 2);
  - UDP delivered to S4's hosts (class 0x42).
- **The 200-byte count:** `(bytes - 64 x packets) / 136`.

## Reproduce

From the repo root, `python3 fortnite_evidence.py` with this script:

```python
import importlib.util, ipaddress
from collections import defaultdict
spec = importlib.util.spec_from_file_location('d', 'scripts/stress-check.py')
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)

def load(run):
    dec, used, _ = m.decode(open(f'runs/submit/{run}/team.log', 'rb').read())
    ranges = next(c for t, h, c in dec if t == 3)
    cust = lambda a, l: ranges.index((int(ipaddress.IPv4Address(a)), l)) + 1
    return dec, cust

# Run 1: Fortnite was not tracked, so it sits in "unknown" (customer 0).
dec, _ = load('run1')
pkts, byts, s4 = defaultdict(int), defaultdict(int), defaultdict(int)
for t, head, cells in m.filled(dec):
    if t != 4: continue
    sw, sec = head[0], head[1]
    for c, k, p, b in cells:
        if c == 0 and sw == 2 and k == 2: pkts[sec] += p; byts[sec] += b   # UDP in, numbered
        if c == 0 and sw == 4 and k == 0x42: s4[sec] += p                    # UDP out to S4's hosts
print('run1 200-byte UDP into S2', [round((byts[s] - 64 * pkts[s]) / 136) for s in range(39)])
print('run1 UDP delivered at S4 ', [s4[s] for s in range(39)])

# Run 2: tracked; customer-delta records (tag 18), carried forward as held.rs does.
dec, cust = load('run2')
P, F2, F4 = cust('10.42.152.200', 32), cust('10.42.152.0', 24), cust('10.31.43.0', 24)
s = defaultdict(lambda: defaultdict(int))
for t, head, cells in m.filled(dec):
    if t != 18: continue
    sw, sec = head[0], head[1]
    for c, k, p, b in cells: s[(sw, c, k & 0x7f)][sec] += p
row = lambda sw, c, k: [s[(sw, c, k)][x] for x in range(39)]
print('run2 player sent at S2     ', row(2, P, 2))
print('run2 player received at S2 ', sum(row(2, P, 0x42)))
print('run2 Fortnite S2 sent      ', row(2, F2, 2))
print('run2 Fortnite S2 received  ', row(2, F2, 0x42))
print('run2 Fortnite S4 received  ', row(4, F4, 0x42))
```

Output, seconds 0-38:

```text
run1 200-byte UDP into S2 [219, 293, 256, 257, 256, 218, 294, 257, 256, 255, 219, 295, 256, 256, 256, 219, 294, 256, 256, 256, 219, 294, 256, 257, 256, 218, 294, 257, 256, 255, 219, 295, 256, 256, 256, 219, 294, 256, 256]
run1 UDP delivered at S4  [219, 295, 256, 256, 256, 219, 294, 256, 256, 256, 219, 294, 256, 257, 256, 218, 294, 257, 256, 255, 219, 295, 256, 256, 256, 219, 294, 256, 256, 256, 219, 294, 256, 257, 256, 218, 294, 257, 256]
run2 player sent at S2      [0, 94, 47, 47, 47, 0, 94, 47, 46, 46, 0, 94, 47, 47, 47, 0, 93, 47, 47, 47, 0, 94, 47, 47, 47, 0, 94, 47, 47, 47, 0, 94, 46, 47, 47, 0, 94, 47, 47]
run2 player received at S2  0
run2 Fortnite S2 sent       [274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 274, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273, 273]
run2 Fortnite S2 received   [290, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289, 289]
run2 Fortnite S4 received   [274, 367, 321, 320, 320, 273, 368, 320, 319, 319, 273, 368, 320, 321, 321, 273, 367, 320, 321, 321, 274, 367, 321, 320, 320, 274, 367, 321, 320, 320, 273, 367, 320, 320, 320, 273, 368, 320, 321]
```
