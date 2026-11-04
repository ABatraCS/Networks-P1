# Login application-stop worlds

Generated with `scripts/make-login-worlds.py`. Grid and other observed failures
come from the traffic-world generator. Side flows are numbered in the kit;
this detector deliberately accepts numbered and unnumbered TCP. Reverse Login
traffic is a normal TCP app so the S8 endpoint sends real ACKs. These are
local models, not the hidden grader. Each runs at loads 1, 1.25 and 1.5.

- `run01.toml` (True): both, as observed in truth run 1: UDP flood from Home users (S2) to Fastly (S7), 2000 pkt/s of 64 B, 15-30 s; Login's peer (S8) stops for good at 18 s.
- `run02.toml` (False): neither: background and run-1 customers only (Sync's late start included).
- `run03.toml` (False): flood as observed (2000 pkt/s of 64 B, 15-30 s), Login normal.
- `run04.toml` (False): flood earlier and shorter: 8 s, 8-16 s, 2000 pkt/s of 64 B.
- `run05.toml` (False): flood at half the rate: 1000 pkt/s of 64 B, 15-30 s.
- `run06.toml` (True): Login's peer stops for good at 18 s, as observed; no flood.
- `run07.toml` (True): Login's peer stops for good early, at 10 s.
- `run08.toml` (True): Login's peer stops for good late, at 30 s.
- `run09.toml` (False): near miss 31: the same flood all run (2000 pkt/s of 64 B, 0-40 s): high but steady.
- `run10.toml` (False): near miss 31: the same flood entering at S8, not S2 (Login's peer, also untracked, to Login at S7), 15-30 s.
- `run11.toml` (False): near miss 31: a 2 s burst, 15-17 s, 2000 pkt/s of 64 B.
- `run12.toml` (False): near miss 31: a TCP bulk transfer at S2 of the flood's byte rate (1.024 Mbit/s of 1000 B, acked) to Fastly, 15-30 s.
- `run13.toml` (False): near miss 32: Login's peer pauses 8 s (10-18 s) and comes back.
- `run14.toml` (False): near miss 32: a different customer at S8 stops for good: Steam paused from 18 s past the end of the run.
- `run15.toml` (False): near miss 32: Login's peer slows from 25 to 5 pkt/s at 18 s but never stops.
- `run16.toml` (False): near miss 32: a late starter at S8: Login's peer silent until 19 s, then 25 pkt/s (the mirror of Sync's late start).
- `run17.toml` (True): Login's peer on a fresh prefix (10.37.140.0/24, not 10.11.92) stops for good at 18 s, as observed; no flood.
- `run18.toml` (False): Both directions stop: no inbound liveness.
- `run19.toml` (False): Only two terminal silent seconds.
- `run20.toml` (False): Receiver never sent application data.
