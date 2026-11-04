# Report batching

Switches still sample counters every 100 ms and produce the same timestamped
records. Only transmission changes: locally generated records wait for a
2-second slot, with phase `(switch_id % 20) * 100 ms`. A delayed timer sends
on the next callback and then returns to the absolute schedule. Empty slots
send nothing. The logging switch writes its own records immediately; relay
switches forward received reports immediately.

Records from successive callbacks share packets up to the existing 805-byte
record payload limit. Records are never split. Origin and sequence headers,
record formats, and the decoder are unchanged. Flooding still creates duplicate
controller events; batching reduces packet count but cannot guarantee that
traffic plus keepalives stays below 80 events/s.

The send loop checks the encoded action output against 4064 bytes, reserving
32 bytes for scheduling the next timer. Remaining records stay in FIFO order
and drain on subsequent callbacks without waiting another two seconds.
Sequence numbers advance only for reports actually emitted.

## End of the 40-second run

Final measurement windows still close at 39 seconds. At
`39 s + (switch_id % 3) * 100 ms`, each source enters final-drain mode,
bypassing its normal slot. This prevents final records waiting until 40 or
41 seconds. The shortened offset leaves at least 600 ms before the burst
collector's 39.8-second cutoff. Large batches drain over successive callbacks;
late records also send immediately after this deadline. Local latency flushing
and burst collection retain their existing cutoffs.

There is no timer at 40 seconds and no delivery acknowledgement. Congestion,
controller event drops, missed callbacks, or a sufficiently large backlog can
still lose final records. Source emission is not proof of arrival; burst
coverage counts and missing traffic seconds remain meaningful.
