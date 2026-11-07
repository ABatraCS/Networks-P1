# Run3 collector address dictionary

Switch-to-collector reports retain their original full-IP tag 51/50 encoding.
Only final log writes may use tag **52** (run3 records) or **53** (camera IP
histories). Decoding restores the same semantic records and full IPv4 addresses.
Legacy tag 51/50 records remain readable, including mixed old/new streams.

There is one dictionary across the entire log, independent of switch-local
TinyVM IDs. IDs **0–511** are assigned in first-written order, source before
destination within pairs. There is no eviction or reuse. ID zero is valid;
IPv4 zero is also a valid literal. No standalone dictionary mapping is required.
Supported plain records seed the dictionary too. Only IP-bearing run3 records
listed below seed it; legacy PAIRS/CUSTOMERS prefixes do not implicitly create
exact-IP IDs. CUSTOMERS supplies the separate customer-prefix map.

| Two-bit mode | Following bytes | Meaning |
|---|---|---|
| 0 | ID:u8 | Exact-IP ID 0–255 |
| 1 | ID:u16 little endian | Exact-IP ID 256–511 |
| 2 | customer:u8, host:u8 | Existing CUSTOMERS /24 plus host suffix; /32 requires host=0 |
| 3 | IPv4:u32 little endian | Full exact address |

Literal modes 2/3 insert an unseen IP while fewer than 512 IPs are registered.
Existing references do not insert again. After saturation, literals still
identify any address exactly, but do not replace dictionary entries. Unknown
customer IDs, unsupported prefix lengths and invalid /32 padding are rejected;
the writer falls back to a full IP instead. A missing dictionary reference is a
decode error, never an invented address.

**Tag 52** preserves the original subtype, switch, tick, offset varint and row
count. For pair subtype 0, each row starts with one control byte:

```
bits 0–1: traffic class
bits 2–3: source mode
bits 4–5: destination mode
bits 6–7: zero (reserved)
```

The encoded source and destination follow. There is no separate class byte.
Other supported subtypes (1 destination, 6 candidates, 7 selection, 10 source
mapping, 14 camera pins) replace each full IP with `[mode:u8][endpoint]`; upper
six mode-byte bits must be zero. Other fields retain their original layout.
An absent camera pin has no endpoint field. No other subtype permits tag 52.

**Tag 53** preserves camera subtype 4/5 and switch, replaces the full source IP
with `[mode:u8][endpoint]`, and keeps flags and both history masks/count arrays
unchanged. No other history subtype permits tag 53.

The encoder previews against a temporary dictionary and uses packed encoding
only if smaller than the plain record. After checking the actual encoded byte
budget, the writer commits definitions only for a successfully written record.
Skipped records cannot create dangling references. The decoder likewise commits
only complete valid records. Decode the ordered log, not individual LogWrite
chunks without their preceding dictionary context. A damaged/missing prefix
cannot safely be repaired by guessing dictionary IDs.

Pair records have a **4,096-byte total log allowance**, charged using their
actual encoded lengths, including headers and literals. Other compressed record
types retain their own existing log priorities. Common repeated pairs occupy
3–5 bytes plus shared headers; first definitions and literal fallbacks cost more.
The cap still reports omitted pair rows and does not guarantee late-flow coverage.
