# Event log + browser viewer

The simulator can write a structured event log to disk, and a separate
browser-based viewer can replay it interactively.

## Recording a log

Logging is opt-in. The CLI exposes it on the `simulate` subcommand:

```sh
cargo run -- simulate --log /tmp/demo.simlog --until-ms 200
```

Programmatically:

```rust
let mut sim = Simulator::new();
sim.start_logging(std::path::Path::new("run.simlog"))?;
// ... add switches/apps/links, run as usual ...
```

For integration tests that take that pattern, the convention is an
environment variable:

```sh
ROUTING_SIMLOG=/tmp/routing.simlog \
    cargo test --features wasm --test routing_uptime
```

When set, the test calls `start_logging` with that path. Unset, the
test runs with no logging overhead.

`start_logging` is safe to call after the topology has been built — the
existing apps, switches, links, and (if present) the BGP registry are
backfilled into the log so the file is self-contained.

The hot-path cost when logging is **not** enabled is one
`Option::is_none()` check per hook site.

## File format

```
[u32 length LE][postcard(LogFrame)]
[u32 length LE][postcard(LogFrame)]
...
```

The first frame is always `LogEvent::Header { magic: 0x4E45_534D, version: 1 }`.
Subsequent frames are ordered by simulator time.

`LogFrame { at_ns: u64, event: LogEvent }` and the `LogEvent` enum live
in [`src/sim_log/schema.rs`](../src/sim_log/schema.rs). Events:

| Event                  | When                                                        |
|------------------------|-------------------------------------------------------------|
| `Header`               | First frame in every file.                                  |
| `AppAdded`             | `Simulator::add_app`                                        |
| `SwitchAdded`          | `Simulator::add_switch`                                     |
| `LinkAdded`            | `Simulator::connect`                                        |
| `BgpConfigured`        | `Simulator::configure_bgp`                                  |
| `LinkFailed/Restored`  | `Simulator::fail_link` / `restore_link`                     |
| `SwitchFailed`         | `Simulator::fail_switch`                                    |
| `CpuFailed`            | `Simulator::fail_cpu`                                       |
| `PacketIngress`        | every switch ingress, after trail stamping                  |
| `PacketEgress`         | every successful link enqueue out of a switch                |
| `PacketDropped`        | every drop, with `DropReason`                                |
| `PacketDelivered`      | when a packet reaches an app                                 |
| `PacketPunted`         | when a packet hits the controller                            |
| `ProgramInstalled`     | initial snapshot via `Simulator::install_program`            |
| `TableEntryInstalled`  | controller action arrives via the config pipe                |
| `TableEntryDeleted`    | ditto                                                        |
| `QueueConfigChanged`   | controller `SetQueueConfig` arrives                          |

`PacketSnapshot` carries id / kind / size / ip / ttl / label-stack
summary, but **not** the payload bytes — those would balloon the log
and would expose BGP/trace internals to a generic log consumer.

## Viewer

The viewer is a separate Cargo crate at `viewer/`, compiled to wasm and
loaded by a static HTML page.

### One-time setup

```sh
cargo install wasm-pack
```

### Build

```sh
cd viewer
./build.sh
```

This produces `viewer/web/pkg/` containing `viewer.js` and
`viewer_bg.wasm`. The wasm bundle itself is ~120 KB; gitignored.

### Run

```sh
cd viewer/web
python3 -m http.server 8080
open http://localhost:8080
```

Drag a `.simlog` onto the drop zone. The page lays out the topology on a
canvas, apps hanging off their attached switch. Press play to animate
packets. Use the speed selector (0.1× … 1000×) to scale time.

### Layout

A world is generated from a family — a ring with chords, a grid, a hub
and spoke, a dumbbell — and its switch ids are then shuffled, so nothing
in the log says what shape the topology was meant to be. The `layout`
selector picks how to recover it.

**topology shape** (the default) reads the shape back out of the links.
It counts hops between every pair of switches and then looks for the
drawing whose straight-line distances match those hop counts as closely
as possible — Kamada-Kawai stress, minimized by majorization, from a
classical-MDS starting point. A ring's hop counts can only be satisfied
by a circle and a grid's by a mesh, so the family draws itself. The
solver is deterministic: the same log always opens to the same picture.
It runs once per log, in well under a second for the world sizes here.

**circle by id** is the old layout: switches evenly spaced around a
circle in id order. Useful when you want to find a switch by number
rather than see the shape.

Some graphs have no faithful flat drawing at all, and the header says
`shape approximate` when this is one of them. Hub-and-spoke worlds
always are: both hubs sit one hop from every spoke and every spoke is
two hops from every other, which no arrangement of points on a plane
can satisfy. The drawing is still the closest fit, but read its edge
lengths loosely.

Above the per-link `summary @` threshold — packets-per-link-per-frame —
the viewer collapses individual packets into a heat-shaded summary
showing pkt/s and bps. Reduce playback speed (or raise the threshold) to
see individual packets again.

### Cut links

A link that is down is drawn red and dashed, and it is drawn after the
traffic badges rather than before, so a badge can never cover the one
thing on the canvas you least want hidden. It reverts the instant the
link comes back, at whatever cursor position, not just during playback.

`blink cuts` adds a ring at the midpoint of each cut link, pulsing at
about 1.2 Hz, to pull the eye to a failure off in the corner of a big
world. Untick it for a static picture; the red dashed line stays either
way. The blink keeps animating while playback is paused, repainting at
roughly 14 Hz rather than the full frame rate, since each repaint
re-walks the log to rebuild the frame.

A failed switch is a grey disk, and one whose CPU alone has failed is
yellow: the data plane still forwards, but your program has stopped
being woken.

### Pause + inspect

While paused, click any switch to open the inspector pane. It shows:

- The TinyVM program currently installed at that switch, pretty-printed
  in the same text format the simulator's `text::parse_tiny_program`
  understands.
- Every match-action table with its current entries (key, prefix length,
  action), folded forward from the most recent `ProgramInstalled` plus
  every `TableEntryInstalled` / `TableEntryDeleted` up to the cursor.
- Register and counter array declarations.

The inspector reflects exactly what the data plane would see at the
cursor's timestamp.

### What's drawn

| State                  | Rendering                                  |
|------------------------|--------------------------------------------|
| Switch                 | Green disk, `S<id>` label                   |
| Switch (CPU failed)    | Yellow disk                                 |
| Switch (whole failed)  | Grey disk                                   |
| Link                   | Solid 2px grey line                         |
| Link (cut)             | Red dashed line, over the traffic badges    |
| Data packet            | White dot moving along link                 |
| SimpleBGP packet       | Yellow dot                                  |
| TraceReply             | Blue dot                                    |
| Selected switch        | White outline                               |
| High-density link      | Heat-shaded badge with pkt/s + bps          |
