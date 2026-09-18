// Entry point. Loads the wasm bindings, wires drag/drop, drives the
// canvas + inspector.
import init, { LogPlayer } from './pkg/viewer.js';
import { layoutGraph, layoutCircle, appDirection } from './layout.js';

const ui = {
  drop: document.getElementById('dropzone'),
  canvas: document.getElementById('topology'),
  play: document.getElementById('play'),
  stepBack: document.getElementById('step-back'),
  stepFwd: document.getElementById('step-fwd'),
  scrub: document.getElementById('scrubber'),
  time: document.getElementById('time'),
  speed: document.getElementById('speed'),
  threshold: document.getElementById('threshold'),
  layoutMode: document.getElementById('layout-mode'),
  highlightCuts: document.getElementById('highlight-cuts'),
  showFwd: document.getElementById('show-fwd'),
  routeDst: document.getElementById('route-dst'),
  flashChanges: document.getElementById('flash-changes'),
  showPacketRoute: document.getElementById('show-packet-route'),
  layoutNote: document.getElementById('layout-note'),
  inspector: document.getElementById('inspector'),
  inspectorTitle: document.getElementById('inspector-title'),
  inspectorClose: document.getElementById('inspector-close'),
  inspectorAddresses: document.getElementById('inspector-addresses'),
  inspectorPorts: document.getElementById('inspector-ports'),
  inspectorProgram: document.getElementById('inspector-program'),
  inspectorTables: document.getElementById('inspector-tables'),
  inspectorArrays: document.getElementById('inspector-arrays'),
  inspectorPacket: document.getElementById('inspector-packet'),
  inspectorLink: document.getElementById('inspector-link'),
};

function speedFactor() {
  const v = parseFloat(ui.speed.value);
  return Number.isFinite(v) && v > 0 ? v : 1;
}

function fmtIp(v) {
  const n = Number(v) >>> 0;
  return `${(n >>> 24) & 0xff}.${(n >>> 16) & 0xff}.${(n >>> 8) & 0xff}.${n & 0xff}`;
}

const state = {
  player: null,
  topology: null,
  cursorNs: 0,
  durationNs: 1,
  playing: false,
  lastFrameTs: 0,
  // Switch positions in a [0,1] box, independent of canvas size. Computed
  // once per log (and again if the layout mode changes), because the
  // solver is the expensive part and a resize does not change the shape.
  normalized: null,
  // Those positions in pixels, plus the apps hung off them:
  // { switches: Map<id, {x,y}>, apps: Map<id, {x,y}> }. Recomputed on resize.
  layout: null,
  selectedSwitch: null,
  // Last drawn packets, populated each `draw()`. Each item is
  // { packetId: BigInt, kind, x, y }. Used for click-to-inspect.
  lastPackets: [],
  // Last drawn summary badges. Each item is
  // { link, x, y, w, h, packetCount, fromNs, toNs, packets: undefined|Array }.
  lastSummaries: [],
  // Currently inspected packet (BigInt id), or null.
  selectedPacket: null,
  // `inspect_packet` result for `selectedPacket`, or null. Cached because
  // that query walks the whole log, so it is refreshed when the selection
  // or the cursor moves rather than on every repaint.
  packetRoute: null,
  // Currently inspected link summary (link id as Number), or null.
  selectedLink: null,
  // Pending repaint that keeps the cut-link blink animating while paused.
  blinkTimer: 0,
};

await init();

ui.drop.addEventListener('dragover', e => {
  e.preventDefault();
  ui.drop.classList.add('dragover');
});
ui.drop.addEventListener('dragleave', () => ui.drop.classList.remove('dragover'));
ui.drop.addEventListener('drop', async e => {
  e.preventDefault();
  ui.drop.classList.remove('dragover');
  const file = e.dataTransfer.files[0];
  if (!file) return;
  const buf = new Uint8Array(await file.arrayBuffer());
  loadLog(buf);
});
ui.drop.addEventListener('click', async () => {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = '.simlog,application/octet-stream';
  input.addEventListener('change', async () => {
    if (input.files[0]) {
      const buf = new Uint8Array(await input.files[0].arrayBuffer());
      loadLog(buf);
    }
  });
  input.click();
});

ui.play.addEventListener('click', () => {
  state.playing = !state.playing;
  ui.play.textContent = state.playing ? '⏸' : '▶';
  state.lastFrameTs = performance.now();
  if (state.playing) requestAnimationFrame(tick);
  // When pausing, leave the inspector functional.
});
ui.stepBack.addEventListener('click', () => {
  if (!state.player) return;
  const prev = Number(state.player.prev_event_ns(BigInt(state.cursorNs)));
  state.playing = false;
  ui.play.textContent = '▶';
  seek(prev);
  draw();
});
ui.stepFwd.addEventListener('click', () => {
  if (!state.player) return;
  const next = Number(state.player.next_event_ns(BigInt(state.cursorNs)));
  state.playing = false;
  ui.play.textContent = '▶';
  seek(next);
  draw();
});
ui.scrub.addEventListener('input', () => {
  if (!state.player) return;
  const ns = Math.round((Number(ui.scrub.value) / 1000) * state.durationNs);
  seek(ns);
  if (!state.playing) draw();
});
ui.canvas.addEventListener('click', e => {
  if (!state.player || !state.layout) return;
  const rect = ui.canvas.getBoundingClientRect();
  const x = (e.clientX - rect.left) * (ui.canvas.width / rect.width);
  const y = (e.clientY - rect.top) * (ui.canvas.height / rect.height);
  // Packets first — they sit on top of links.
  const pkt = pickPacket(x, y);
  if (pkt !== null) {
    state.selectedSwitch = null;
    state.selectedLink = null;
    state.selectedPacket = pkt.packetId;
    refreshPacketRoute();
    showPacketInspector(pkt);
    draw();
    return;
  }
  // Then link summary badges.
  const sum = pickSummary(x, y);
  if (sum !== null) {
    state.selectedSwitch = null;
    state.selectedPacket = null;
    state.packetRoute = null;
    state.selectedLink = sum.link;
    showLinkSummaryInspector(sum);
    return;
  }
  const sw = pickSwitch(x, y);
  if (sw !== null) {
    state.selectedSwitch = sw;
    state.selectedPacket = null;
    state.packetRoute = null;
    state.selectedLink = null;
    showInspector(sw);
    draw();
    return;
  }
  // An app answers a different question than a switch does — not "what is
  // your state" but "how does the network reach you" — so clicking one
  // aims the forwarding overlay at it and switches the overlay on. This is
  // the discovery path for the whole feature.
  const app = pickApp(x, y);
  if (app !== null) {
    const a = state.topology.apps.find(t => t.id === app);
    if (a) {
      ui.routeDst.value = String(Number(a.ip) >>> 0);
      ui.showFwd.checked = true;
      draw();
    }
  }
});
ui.layoutMode.addEventListener('change', () => {
  relayout();
  draw();
});
ui.highlightCuts.addEventListener('change', draw);
// The forwarding overlays keep no state of their own: the controls *are*
// the state, read at render time, as `highlight-cuts` does.
for (const el of [ui.showFwd, ui.routeDst, ui.flashChanges, ui.showPacketRoute]) {
  el.addEventListener('change', draw);
}
ui.inspectorClose.addEventListener('click', () => {
  ui.inspector.hidden = true;
  state.selectedSwitch = null;
  state.selectedPacket = null;
  state.selectedLink = null;
});

function loadLog(bytes) {
  state.player = new LogPlayer(bytes);
  state.topology = state.player.topology();
  state.durationNs = Number(state.player.duration_ns) || 1;
  state.cursorNs = 0;
  state.player.seek(0n);
  // Drop the previous log's shape before measuring, so nothing projects
  // stale positions against the new topology.
  state.normalized = null;
  // A packet id from the previous log means nothing in this one.
  state.selectedPacket = null;
  state.packetRoute = null;
  resizeCanvas();
  relayout();
  populateRouteDst();
  updateScrubber();
  draw();
}

/**
 * Fill the `routes to` picker with one option per app.
 *
 * App IPs are the only destinations a log names — `AppAdded` carries
 * `{ id, ip, dst_ip }` and no prefix length — and a host IP is the right
 * key regardless: the overlay does a longest-prefix match on it, so
 * whatever prefix each switch happens to hold is what answers.
 */
function populateRouteDst() {
  const prev = ui.routeDst.value;
  ui.routeDst.innerHTML = '';
  const none = document.createElement('option');
  none.value = '';
  none.textContent = '(pick a destination)';
  ui.routeDst.appendChild(none);
  const apps = [...state.topology.apps].sort((a, b) => a.id - b.id);
  const known = new Set(apps.map(a => Number(a.ip) >>> 0));
  for (const a of apps) {
    const opt = document.createElement('option');
    opt.value = String(Number(a.ip) >>> 0);
    opt.textContent = `A${a.id} — ${fmtIp(a.ip)}`;
    ui.routeDst.appendChild(opt);
  }
  // Default to wherever the first app is sending, so checking the box is
  // usually the only thing needed to see something interesting.
  const sender = apps.find(a => known.has(Number(a.dst_ip) >>> 0));
  if (prev !== '' && known.has(Number(prev) >>> 0)) ui.routeDst.value = prev;
  else if (sender) ui.routeDst.value = String(Number(sender.dst_ip) >>> 0);
}

/**
 * Re-read the selected packet's observed hops.
 *
 * Deliberately not called from `draw()`: `inspect_packet` is the one
 * scanning query in the overlay work, and the hop list only changes when
 * the selection or the cursor does.
 */
function refreshPacketRoute() {
  if (!state.player || state.selectedPacket === null) {
    state.packetRoute = null;
    return;
  }
  state.packetRoute = state.player.inspect_packet(
    BigInt(state.selectedPacket),
    BigInt(state.cursorNs),
  ) || null;
}

function seek(ns) {
  state.cursorNs = ns;
  state.player.seek(BigInt(ns));
  updateScrubber();
  refreshPacketRoute();
  if (state.selectedSwitch !== null) showInspector(state.selectedSwitch);
  else if (state.selectedPacket !== null) {
    showPacketInspector({ packetId: state.selectedPacket, kind: 0 });
  }
}

function updateScrubber() {
  ui.scrub.value = String(Math.round((state.cursorNs / state.durationNs) * 1000));
  ui.time.textContent = `${(state.cursorNs / 1e9).toFixed(3)}s`;
}

function tick(ts) {
  if (!state.playing || !state.player) return;
  const dt = ts - state.lastFrameTs;
  state.lastFrameTs = ts;
  const speed = speedFactor();
  state.cursorNs += Math.round(dt * 1_000_000 * speed); // ms -> ns * speed
  if (state.cursorNs > state.durationNs) {
    state.cursorNs = state.durationNs;
    state.playing = false;
    ui.play.textContent = '▶';
  }
  state.player.seek(BigInt(state.cursorNs));
  updateScrubber();
  // A drawn route has to grow as the packet travels, or it would freeze at
  // whatever extent it had when it was clicked. This costs a second log
  // scan per frame on top of `frame()`, which is why it is gated on the
  // checkbox and on something actually being selected.
  if (ui.showPacketRoute.checked && state.selectedPacket !== null) {
    refreshPacketRoute();
  }
  draw();
  if (state.playing) requestAnimationFrame(tick);
}

// ----- layout -----

// How far an app sits from the switch it is attached to, in pixels, and
// the room the border has to leave for one.
const APP_DIST = 64;
const MARGIN = APP_DIST + 34;

/**
 * Solve for the shape of the switch graph, in a [0,1] box.
 *
 * A world's topology is generated from a family — a ring with chords, a
 * grid, a hub and spoke, a dumbbell — and its switch ids are then
 * shuffled, so the circle-by-id layout this viewer started with drew
 * every family as the same circle. `layoutGraph` recovers the shape from
 * the links instead, by placing switches so that the distance between
 * any two of them tracks the number of hops between them.
 */
function solveLayout(topo) {
  const ids = topo.switches.map(s => s.id);
  if (ui.layoutMode && ui.layoutMode.value === 'circle') {
    return layoutCircle(ids);
  }
  const edges = topo.links
    .filter(l => l.a_kind === 1 && l.b_kind === 1)
    .map(l => [l.a_id, l.b_id]);
  // Keep two switches at least a node's width apart, so every one of
  // them stays clickable even where the shape wants them on one spot.
  // 0.08 of the box clears the 44px disks at the sizes drawn here.
  return layoutGraph(ids, edges, 0.08);
}

/**
 * Place the solved shape on the canvas, then hang the apps off it.
 *
 * One scale factor serves both axes — a ring squashed to the canvas
 * aspect ratio would read as an ellipse — but it is chosen against the
 * shape's own extent rather than the square it was normalized into, so a
 * wide, short topology like a dumbbell uses the full width of a wide
 * canvas instead of a square patch in the middle of it.
 */
function projectLayout(topo, normalized) {
  const switches = new Map();
  const apps = new Map();
  const W = ui.canvas.width;
  const H = ui.canvas.height;
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
  for (const p of normalized.positions.values()) {
    minX = Math.min(minX, p.x); maxX = Math.max(maxX, p.x);
    minY = Math.min(minY, p.y); maxY = Math.max(maxY, p.y);
  }
  const spanX = Math.max(maxX - minX, 1e-6);
  const spanY = Math.max(maxY - minY, 1e-6);
  const availW = Math.max(W - 2 * MARGIN, 1);
  const availH = Math.max(H - 2 * MARGIN, 1);
  const scale = Math.min(availW / spanX, availH / spanY);
  const originX = (W - spanX * scale) / 2 - minX * scale;
  const originY = (H - spanY * scale) / 2 - minY * scale;
  for (const [id, p] of normalized.positions) {
    switches.set(id, { x: originX + p.x * scale, y: originY + p.y * scale });
  }

  // Which switch each app hangs off, and how many share it.
  const appSwitch = new Map();
  const perSwitch = new Map();
  for (const a of topo.apps) {
    let sw = null;
    for (const link of topo.links) {
      if (link.a_kind === 0 && link.a_id === a.id && link.b_kind === 1) { sw = link.b_id; break; }
      if (link.b_kind === 0 && link.b_id === a.id && link.a_kind === 1) { sw = link.a_id; break; }
    }
    appSwitch.set(a.id, sw);
    if (sw !== null) {
      if (!perSwitch.has(sw)) perSwitch.set(sw, []);
      perSwitch.get(sw).push(a.id);
    }
  }

  // Directions from each switch toward its switch neighbours, so an app
  // can be put somewhere that is not already occupied by a link.
  const neighborDirs = new Map();
  for (const link of topo.links) {
    if (link.a_kind !== 1 || link.b_kind !== 1) continue;
    const pa = switches.get(link.a_id);
    const pb = switches.get(link.b_id);
    if (!pa || !pb) continue;
    const dx = pb.x - pa.x, dy = pb.y - pa.y;
    const len = Math.hypot(dx, dy) || 1;
    if (!neighborDirs.has(link.a_id)) neighborDirs.set(link.a_id, []);
    if (!neighborDirs.has(link.b_id)) neighborDirs.set(link.b_id, []);
    neighborDirs.get(link.a_id).push({ x: dx / len, y: dy / len });
    neighborDirs.get(link.b_id).push({ x: -dx / len, y: -dy / len });
  }

  topo.apps.forEach((a, i) => {
    const sw = appSwitch.get(a.id);
    const anchor = sw === null ? null : switches.get(sw);
    if (!anchor) {
      // An app with no switch link has nothing to hang off; park it on
      // the top edge, as this viewer always has.
      apps.set(a.id, { x: 60 + i * 100, y: 40 });
      return;
    }
    const siblings = perSwitch.get(sw);
    const dir = appDirection(neighborDirs.get(sw) || [], siblings.indexOf(a.id), siblings.length);
    apps.set(a.id, { x: anchor.x + dir.x * APP_DIST, y: anchor.y + dir.y * APP_DIST });
  });
  return { switches, apps };
}

function relayout() {
  if (!state.topology) return;
  state.normalized = solveLayout(state.topology);
  state.layout = projectLayout(state.topology, state.normalized);
  showLayoutNote();
}

/**
 * Say how well the drawing matches the graph.
 *
 * Not every graph has a faithful flat drawing. A hub-and-spoke world is
 * the honest example: both hubs are one hop from every spoke and the
 * spokes are all two hops from each other, which no arrangement of
 * points on a plane can satisfy. The drawing is still the closest one
 * available, but its edge lengths mean much less, so say so rather than
 * letting a hairball pass for the topology.
 */
function showLayoutNote() {
  if (!ui.layoutNote) return;
  if (!state.normalized || ui.layoutMode.value === 'circle') {
    ui.layoutNote.textContent = '';
    return;
  }
  const n = state.topology.switches.length;
  const pairs = Math.max((n * (n - 1)) / 2, 1);
  const perPair = state.normalized.stress / pairs;
  const approximate = perPair > 0.05;
  ui.layoutNote.textContent = approximate ? 'shape approximate' : '';
  ui.layoutNote.title = approximate
    ? 'No arrangement of points on a plane can match this graph\u2019s hop '
      + 'counts, so distances on the canvas are the closest fit rather than '
      + 'the real thing. A hub-and-spoke world is the usual cause: both hubs '
      + 'are one hop from every spoke, and every spoke is two hops from '
      + 'every other.'
    : '';
}

function nodePos(kind, id) {
  if (kind === 0) return state.layout.apps.get(id);
  return state.layout.switches.get(id);
}

function pickSwitch(x, y) {
  const R = 22;
  for (const [id, pos] of state.layout.switches) {
    const dx = x - pos.x, dy = y - pos.y;
    if (dx * dx + dy * dy < R * R) return id;
  }
  return null;
}

function pickApp(x, y) {
  const R = 14; // drawn r=12, with a little slack
  for (const [id, pos] of state.layout.apps) {
    const dx = x - pos.x, dy = y - pos.y;
    if (dx * dx + dy * dy < R * R) return id;
  }
  return null;
}

function pickSummary(x, y) {
  for (const s of state.lastSummaries) {
    if (x >= s.x && x <= s.x + s.w && y >= s.y && y <= s.y + s.h) {
      return s;
    }
  }
  return null;
}

function pickPacket(x, y) {
  const R = 12; // generous hit radius (drawn dot is r=5)
  let best = null;
  let bestDist = R * R;
  for (const p of state.lastPackets) {
    const dx = x - p.x, dy = y - p.y;
    const d2 = dx * dx + dy * dy;
    if (d2 < bestDist) { bestDist = d2; best = p; }
  }
  return best;
}

function resizeCanvas() {
  const rect = ui.canvas.getBoundingClientRect();
  ui.canvas.width = Math.max(rect.width, 800);
  ui.canvas.height = Math.max(rect.height, 500);
  // The shape is already solved; a resize only rescales it.
  if (state.normalized && state.topology) {
    state.layout = projectLayout(state.topology, state.normalized);
  }
}
window.addEventListener('resize', () => { resizeCanvas(); draw(); });

// The canvas is a flex child, so the inspector opening or closing
// resizes it with no window resize to notice. Left unhandled the backing
// store keeps its old dimensions and everything is drawn stretched — a
// ring turns into an ellipse the moment you click a switch.
new ResizeObserver(() => {
  const rect = ui.canvas.getBoundingClientRect();
  const w = Math.max(rect.width, 800);
  const h = Math.max(rect.height, 500);
  if (Math.abs(w - ui.canvas.width) < 1 && Math.abs(h - ui.canvas.height) < 1) return;
  resizeCanvas();
  draw();
}).observe(ui.canvas);

// ----- draw -----

// `SwitchFwdOut.status` / `.path_status`, mirroring the PATH_* constants in
// viewer/src/lib.rs.
const PATH_OK = 0;
const PATH_LOOP = 1;
const PATH_BLACKHOLE = 2;
const PATH_LINK_DOWN = 3;
const PATH_SWITCH_DOWN = 4;
const PATH_NO_PROGRAM = 5;
const PATH_TOO_LONG = 6;

// Hues picked to stay clear of the existing vocabulary: #444 live link,
// #ff4d4d dashed cut, #2c5 switch, white packet dot.
const FWD_CYAN = '#39d0d8';     // a route that reaches the destination
const FWD_MAGENTA = '#ff5ec4';  // a route that loops, or points into a cut
const FWD_AMBER = '#e8a33d';    // a route that goes nowhere
const ROUTE_GREEN = '#4ade80';  // the path a real packet actually took
// How long a table change stays ringed, in *simulated* nanoseconds.
const FLASH_WINDOW_NS = 100_000_000;

/**
 * A short arrow leaving `a` in the direction of `b`.
 *
 * Drawn at the source end of the cable rather than its midpoint, so both
 * endpoints' opinions about one link are visible side by side — which is
 * what makes a two-switch loop legible as two arrows aimed at each other.
 * Returns the tip and the unit normal, for labelling.
 */
function drawNextHopArrow(ctx, a, b, color, dashed) {
  const dx = b.x - a.x, dy = b.y - a.y;
  const len = Math.hypot(dx, dy) || 1;
  const ux = dx / len, uy = dy / len;
  const START = 24, LEN = 18, HEAD = 6;
  // Never overshoot the far node on a short cable.
  const span = Math.min(LEN, Math.max(len - START - 12, 6));
  const x0 = a.x + ux * START, y0 = a.y + uy * START;
  const x1 = x0 + ux * span, y1 = y0 + uy * span;
  ctx.strokeStyle = color;
  ctx.lineWidth = 2.5;
  ctx.setLineDash(dashed ? [4, 3] : []);
  ctx.beginPath();
  ctx.moveTo(x0, y0);
  ctx.lineTo(x1, y1);
  ctx.stroke();
  ctx.setLineDash([]);
  const nx = -uy, ny = ux;
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(x1 - ux * HEAD + nx * HEAD * 0.6, y1 - uy * HEAD + ny * HEAD * 0.6);
  ctx.moveTo(x1, y1);
  ctx.lineTo(x1 - ux * HEAD - nx * HEAD * 0.6, y1 - uy * HEAD - ny * HEAD * 0.6);
  ctx.stroke();
  return { x: x1, y: y1, nx, ny };
}

/** Colour and dash for a path ending in `pathStatus`. */
function pathStyle(pathStatus) {
  switch (pathStatus) {
    case PATH_OK: return [FWD_CYAN, false];
    // A loop is a live forwarding decision that never terminates, so it
    // gets a solid line in a hue reserved for "wrong", not "broken".
    case PATH_LOOP: return [FWD_MAGENTA, false];
    // Pointing into a cut cable: the signature of a stale route, and the
    // one state worth staring at during a reconvergence window.
    case PATH_LINK_DOWN: return [FWD_MAGENTA, true];
    default: return [FWD_AMBER, true];
  }
}

/**
 * One leg of an observed route: the link `linkId`, oriented so the arrow
 * points at the node that received the packet.
 */
function routeLeg(linkId, towardKind, towardId) {
  const link = state.topology.links.find(l => l.id === Number(linkId));
  if (!link) return null;
  const a = nodePos(link.a_kind, link.a_id);
  const b = nodePos(link.b_kind, link.b_id);
  if (!a || !b) return null;
  const bIsTarget = link.b_kind === towardKind && link.b_id === towardId;
  return bIsTarget ? { from: a, to: b } : { from: b, to: a };
}

/**
 * The path one packet actually took, leg by leg.
 *
 * Each hop names the link it *arrived* on, which is what makes the first
 * leg drawable at all: the simulator emits no egress event for a packet an
 * app originates, but the first switch's ingress port sits on that cable.
 * The final switch-to-app leg has no ingress frame either, so it comes
 * from `outcome_link` instead.
 */
function drawPacketRoute(ctx, route) {
  const legs = [];
  for (const h of route.hops) {
    if (h.ingress_link == null) continue;
    const leg = routeLeg(h.ingress_link, 1, h.switch);
    if (leg) legs.push(leg);
  }
  if (route.outcome === 1 && route.outcome_link != null && route.outcome_node != null) {
    const leg = routeLeg(route.outcome_link, 0, route.outcome_node);
    if (leg) legs.push(leg);
  }
  if (legs.length === 0) return;

  ctx.strokeStyle = ROUTE_GREEN;
  ctx.lineWidth = 4;
  ctx.lineCap = 'round';
  for (const l of legs) {
    ctx.beginPath();
    ctx.moveTo(l.from.x, l.from.y);
    ctx.lineTo(l.to.x, l.to.y);
    ctx.stroke();
  }
  ctx.lineCap = 'butt';

  // Direction and order at each leg's midpoint, so a path that doubles
  // back over a cable it already used still reads in sequence.
  legs.forEach((l, i) => {
    const dx = l.to.x - l.from.x, dy = l.to.y - l.from.y;
    const len = Math.hypot(dx, dy) || 1;
    const ux = dx / len, uy = dy / len;
    const mx = l.from.x + ux * len * 0.5, my = l.from.y + uy * len * 0.5;
    const nx = -uy, ny = ux;
    ctx.strokeStyle = '#0d0d0f';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(mx + ux * 6, my + uy * 6);
    ctx.lineTo(mx - ux * 4 + nx * 5, my - uy * 4 + ny * 5);
    ctx.moveTo(mx + ux * 6, my + uy * 6);
    ctx.lineTo(mx - ux * 4 - nx * 5, my - uy * 4 - ny * 5);
    ctx.stroke();
    ctx.fillStyle = ROUTE_GREEN;
    ctx.font = 'bold 9px sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(i + 1), mx + nx * 11, my + ny * 11);
  });

  // How it ended, at the far end of the last leg.
  if (route.outcome === 0) return;
  const end = legs[legs.length - 1].to;
  ctx.fillStyle = route.outcome === 1 ? ROUTE_GREEN : '#ff4d4d';
  ctx.font = 'bold 15px sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(route.outcome === 1 ? '✓' : '✕', end.x + 17, end.y - 17);
}

function draw() {
  const ctx = ui.canvas.getContext('2d');
  const W = ui.canvas.width, H = ui.canvas.height;
  ctx.fillStyle = '#0d0d0f';
  ctx.fillRect(0, 0, W, H);

  if (!state.player || !state.topology) return;

  const dtNs = Math.round(16_000_000 * speedFactor());
  const threshold = parseInt(ui.threshold.value, 10) || 20;
  // Each packet is visible for at least 250 ms of *wall-clock* time,
  // regardless of how short its real flight is. In simulated-time terms
  // that's 250ms × speed.
  const minVisibleNs = Math.max(1, Math.round(0.25 * 1_000_000_000 * speedFactor()));
  const frame = state.player.frame(
    BigInt(state.cursorNs),
    BigInt(dtNs),
    threshold,
    BigInt(minVisibleNs),
  );

  const failedLinks = new Set(frame.link_failed.map(Number));
  const failedSwitches = new Set(frame.switch_failed.map(Number));
  const cpuFailed = new Set(frame.cpu_failed.map(Number));
  const summaryByLink = new Map(frame.summaries.map(s => [Number(s.link), s]));
  const summaryHits = [];

  // The forwarding overlay. Unlike `frame()` above this reads only folded
  // switch state and never walks the log, so it is cheap enough for the
  // repaint path — and it is skipped outright when both boxes are off, so
  // the default view pays nothing for the feature existing.
  //
  // `flash changes` works without a destination: `changed_ago_ns` does not
  // depend on one, so an unpicked destination still rings the switches.
  const dstIp = ui.routeDst.value === '' ? null : Number(ui.routeDst.value) >>> 0;
  const wantArrows = ui.showFwd.checked && dstIp !== null;
  const fwd = (wantArrows || ui.flashChanges.checked)
    ? state.player.forwarding_view(dstIp === null ? 0 : dstIp)
    : null;

  // Links. A cut one is held back and drawn after the traffic badges,
  // which are wide enough to sit right on top of it otherwise — the one
  // thing on the canvas you least want covered up.
  const cuts = [];
  for (const link of state.topology.links) {
    const a = nodePos(link.a_kind, link.a_id);
    const b = nodePos(link.b_kind, link.b_id);
    if (!a || !b) continue;
    if (failedLinks.has(link.id)) {
      cuts.push({ a, b });
    } else {
      ctx.strokeStyle = '#444';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
    }

    const sum = summaryByLink.get(link.id);
    if (sum) {
      const mx = (a.x + b.x) / 2, my = (a.y + b.y) / 2;
      const pps = sum.packets_per_sec;
      const bps = sum.bytes_per_sec * 8;
      const heat = Math.min(1, Math.log10(pps + 1) / 4);
      ctx.fillStyle = `rgba(255, ${Math.round(220 - heat * 200)}, 80, 0.85)`;
      ctx.fillRect(mx - 60, my - 10, 120, 20);
      ctx.fillStyle = '#000';
      ctx.font = '10px monospace';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(`${pps.toFixed(0)} pkt/s, ${formatRate(bps)}`, mx, my);
      summaryHits.push({
        link: link.id,
        x: mx - 60, y: my - 10, w: 120, h: 20,
        fromNs: BigInt(state.cursorNs) - BigInt(dtNs),
        toNs: BigInt(state.cursorNs),
      });
    }
  }

  // Next-hop arrows: every switch's chosen egress for the picked
  // destination. Taken together they are the sink tree, which is the
  // forwarding tables rendered spatially *and* every end-to-end route to
  // that destination at once — so a loop or a blackhole falls out of the
  // picture instead of needing to be hunted for.
  //
  // Colour follows `path_status`, how the whole path leaving the switch
  // ends, so an entire broken subtree lights up rather than only the one
  // switch at fault. `status`, the switch's own fault, marks the culprit
  // with an ✕ in the marker pass below.
  if (wantArrows) {
    for (const f of fwd) {
      const a = state.layout.switches.get(f.switch);
      // No link means nothing to point along: no matching entry, a
      // non-forwarding action, or a port with no cable. The ✕ says so.
      if (!a || f.link == null) continue;
      const peer = f.peer_kind === 0
        ? state.layout.apps.get(f.peer_id)
        : state.layout.switches.get(f.peer_id);
      if (!peer) continue;
      const [color, dashed] = pathStyle(f.path_status);
      const tip = drawNextHopArrow(ctx, a, peer, color, dashed);
      // Distance to the destination, so the tree can be read as a gradient
      // and a switch routing the long way round is obvious.
      if (f.hops_to_dst != null) {
        ctx.fillStyle = FWD_CYAN;
        ctx.font = '9px monospace';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(String(f.hops_to_dst), tip.x + tip.nx * 8, tip.y + tip.ny * 8);
      }
      // Which table entry produced this arrow, spelled out for the selected
      // switch only — one label is readable where a dozen would be a wall of
      // text. The id is the same one the inspector's table lists, so the two
      // views can be lined up against each other.
      if (state.selectedSwitch === f.switch && f.prefix != null) {
        ctx.fillStyle = color;
        ctx.font = '9px monospace';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(`#${f.entry_id} ${fmtIp(f.prefix)}/${f.prefix_len}`,
          tip.x - tip.nx * 11, tip.y - tip.ny * 11);
      }
    }
  }

  // Cut links, on top of everything drawn so far: red and dashed at the
  // same width as a live link, so a failure reads as louder than what is
  // working rather than fainter.
  const blink = ui.highlightCuts.checked && cuts.length > 0;
  // One sine, ~1.2 Hz, shared by every marker so they pulse together.
  const pulse = blink
    ? 0.5 + 0.5 * Math.sin((performance.now() / 1000) * Math.PI * 2 * 1.2)
    : 0;
  for (const c of cuts) {
    ctx.strokeStyle = '#ff4d4d';
    ctx.lineWidth = 2;
    ctx.setLineDash([6, 5]);
    ctx.beginPath();
    ctx.moveTo(c.a.x, c.a.y);
    ctx.lineTo(c.b.x, c.b.y);
    ctx.stroke();
    ctx.setLineDash([]);
    if (!blink) continue;
    // A ring at the midpoint, breathing in size and opacity together, to
    // pull the eye to a cut that may be off in a corner of a big world.
    const mx = (c.a.x + c.b.x) / 2, my = (c.a.y + c.b.y) / 2;
    ctx.strokeStyle = `rgba(255, 77, 77, ${(0.3 + 0.7 * pulse).toFixed(3)})`;
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.arc(mx, my, 13 + 9 * pulse, 0, Math.PI * 2);
    ctx.stroke();
  }

  // The selected packet's observed path. Above the cut layer so a route
  // crossing a cut stays readable, below the packet dots so the animated
  // packet still sits on top of its own trail.
  //
  // This is ground truth from the log, where the arrows above are a
  // prediction from the tables. The two agreeing means converged; the two
  // disagreeing is a packet in flight on a path the tables have abandoned.
  if (ui.showPacketRoute.checked && state.packetRoute) {
    drawPacketRoute(ctx, state.packetRoute);
  }

  // Moving packets.
  state.lastPackets.length = 0;
  for (const p of frame.packets) {
    const link = state.topology.links.find(l => l.id === Number(p.link));
    if (!link) continue;
    const a = nodePos(link.a_kind, link.a_id);
    const b = nodePos(link.b_kind, link.b_id);
    if (!a || !b) continue;
    const t = p.forward ? p.progress : 1 - p.progress;
    const x = a.x + (b.x - a.x) * t;
    const y = a.y + (b.y - a.y) * t;
    ctx.fillStyle = packetColor(p.kind);
    ctx.beginPath();
    ctx.arc(x, y, 5, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = '#000';
    ctx.lineWidth = 1;
    ctx.stroke();
    state.lastPackets.push({ packetId: p.packet_id, kind: p.kind, x, y });
  }

  // Apps.
  for (const a of state.topology.apps) {
    const p = state.layout.apps.get(a.id);
    if (!p) continue;
    ctx.fillStyle = '#88c';
    ctx.beginPath();
    ctx.arc(p.x, p.y, 12, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = '#558';
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.fillStyle = '#fff';
    ctx.font = 'bold 11px sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(`A${a.id}`, p.x, p.y);
    // Address label below the node.
    ctx.font = '10px monospace';
    ctx.fillStyle = '#aac';
    ctx.textBaseline = 'top';
    ctx.fillText(fmtIp(a.ip), p.x, p.y + 14);
  }

  // Switches.
  for (const s of state.topology.switches) {
    const p = state.layout.switches.get(s.id);
    if (!p) continue;
    const dead = failedSwitches.has(s.id);
    const cpuDead = cpuFailed.has(s.id);
    ctx.fillStyle = dead ? '#444' : (cpuDead ? '#552' : '#2c5');
    ctx.beginPath();
    ctx.arc(p.x, p.y, 22, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = state.selectedSwitch === s.id ? '#fff' : '#333';
    ctx.lineWidth = state.selectedSwitch === s.id ? 3 : 2;
    ctx.stroke();
    ctx.fillStyle = '#fff';
    ctx.font = 'bold 12px sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(`S${s.id}`, p.x, p.y);
    // Address label below: BGP speaker IP if known.
    if (s.bgp_speaker_ip != null) {
      ctx.font = '10px monospace';
      ctx.fillStyle = '#9c9';
      ctx.textBaseline = 'top';
      ctx.fillText(fmtIp(s.bgp_speaker_ip), p.x, p.y + 24);
    }
  }

  // Forwarding markers, last so a switch disk cannot occlude them.
  if (fwd) {
    for (const f of fwd) {
      const p = state.layout.switches.get(f.switch);
      if (!p) continue;
      if (ui.flashChanges.checked && f.changed_ago_ns != null) {
        // The ring decays in *simulated* time, not wall clock: it means
        // "this switch changed a route 40ms of sim time before the
        // cursor", which is a fact about where the cursor is rather than an
        // animation. So it holds still while paused — which is what you
        // want while reading it — and sweeps outward across the network
        // during playback as a flood propagates. Deliberately unlike the
        // cut-link blink, and so it needs no `scheduleBlink` of its own.
        const decay = Math.max(0, Math.min(1,
          1 - Number(f.changed_ago_ns) / FLASH_WINDOW_NS));
        if (decay > 0) {
          ctx.strokeStyle = `rgba(57, 208, 216, ${(0.9 * decay).toFixed(3)})`;
          ctx.lineWidth = 2;
          ctx.beginPath();
          ctx.arc(p.x, p.y, 26 + 8 * decay, 0, Math.PI * 2);
          ctx.stroke();
        }
      }
      // This switch itself drops the packet: nothing matched, the action
      // does not forward, or the chosen port has no cable. Different causes,
      // the same consequence, so one marker covers them.
      const dead = f.status === PATH_BLACKHOLE || f.status === PATH_NO_PROGRAM;
      if (wantArrows && dead) {
        ctx.fillStyle = FWD_AMBER;
        ctx.font = 'bold 13px sans-serif';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText('✕', p.x + 19, p.y - 19);
      }
    }
  }
  state.lastSummaries = summaryHits;

  // Nothing repaints the canvas while playback is paused, so the blink
  // has to drive itself. Well under 60 Hz: each repaint re-walks the log
  // to rebuild the frame, and a 1.2 Hz pulse looks the same either way.
  if (blink && !state.playing) scheduleBlink();
}

function scheduleBlink() {
  if (state.blinkTimer) return;
  state.blinkTimer = setTimeout(() => {
    state.blinkTimer = 0;
    if (!state.playing) draw();
  }, 70);
}

function packetColor(kind) {
  switch (kind) {
    case 1: return '#ffd34d'; // SimpleBgp
    case 2: return '#aaff77'; // TraceProbe (legacy / unused)
    case 3: return '#7777ff'; // TraceReply
    default: return '#fff';   // Data
  }
}

function formatRate(bps) {
  if (bps > 1e9) return `${(bps / 1e9).toFixed(1)} Gbps`;
  if (bps > 1e6) return `${(bps / 1e6).toFixed(1)} Mbps`;
  if (bps > 1e3) return `${(bps / 1e3).toFixed(1)} kbps`;
  return `${bps.toFixed(0)} bps`;
}

// ----- inspector -----

function setInspectorMode(mode) {
  ui.inspector.dataset.mode = mode;
  for (const sec of ui.inspector.querySelectorAll('section[data-mode]')) {
    sec.hidden = sec.dataset.mode !== mode;
  }
}

/**
 * An entry's match condition.
 *
 * An Lpm table is keyed on a destination IP everywhere in this codebase, so
 * its key reads as a prefix. An Exact table can be keyed on anything —
 * `our_switch` uses one for `ip_proto` — so its key stays a number.
 */
function fmtTableKey(kind, e) {
  if (kind === 'Lpm') {
    return `${fmtIp(e.key)}/${Math.min(Number(e.prefix_len), 32)}`;
  }
  const n = BigInt(e.key);
  return `${n} <span style="color:#666">0x${n.toString(16)}</span>`;
}

/**
 * What an entry does. A forwarding action names the peer on the port it
 * chose, which is the thing worth reading; every other action falls back to
 * the string the Rust side already formats.
 */
function fmtTableAction(e, peerByPort) {
  if (e.egress_port == null) return e.action;
  const peer = peerByPort.get(e.egress_port);
  return peer
    ? `→ p${e.egress_port} <span style="color:#9c9">${peer}</span>`
    : `→ p${e.egress_port} <span style="color:#c77">(no link)</span>`;
}

function showInspector(switchId) {
  const data = state.player.inspect_switch(switchId);
  if (!data) return;
  ui.inspector.hidden = false;
  ui.inspectorTitle.textContent = `S${switchId}`;
  setInspectorMode('switch');
  ui.inspectorProgram.textContent = data.program_text || '(no program)';
  // Addresses block.
  ui.inspectorAddresses.innerHTML = '';
  const addrDl = document.createElement('dl');
  addrDl.innerHTML += `<dt>switch_id</dt><dd>S${data.switch}</dd>`;
  if (data.bgp_speaker_ip != null) {
    addrDl.innerHTML += `<dt>BGP speaker</dt><dd>${fmtIp(data.bgp_speaker_ip)}</dd>`;
  } else {
    addrDl.innerHTML += `<dt>BGP speaker</dt><dd style="color:#666">(none)</dd>`;
  }
  ui.inspectorAddresses.appendChild(addrDl);
  // Ports block.
  ui.inspectorPorts.innerHTML = '';
  if (data.ports.length === 0) {
    ui.inspectorPorts.innerHTML = '<div style="color:#666">no links attached</div>';
  } else {
    const wrap = document.createElement('div');
    wrap.className = 'table-wrap';
    const tbl = document.createElement('table');
    tbl.innerHTML = `<thead><tr><th>port</th><th>peer</th><th>peer port</th><th>peer ip</th></tr></thead>`;
    const tbody = document.createElement('tbody');
    for (const p of data.ports) {
      const peer = p.peer_kind === 0 ? `A${p.peer_id}` : `S${p.peer_id}`;
      const peerIp = p.peer_ip != null ? fmtIp(p.peer_ip) : '—';
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${p.port}</td><td>${peer}</td><td>${p.peer_port}</td><td>${peerIp}</td>`;
      tbody.appendChild(tr);
    }
    tbl.appendChild(tbody);
    wrap.appendChild(tbl);
    ui.inspectorPorts.appendChild(wrap);
  }
  // Which peer sits on each port, so a forwarding entry can name where it
  // sends rather than just which local port number it picked.
  const peerByPort = new Map(data.ports.map(
    p => [p.port, `${p.peer_kind === 0 ? 'A' : 'S'}${p.peer_id}`]));
  ui.inspectorTables.innerHTML = '';
  for (const t of data.tables) {
    const div = document.createElement('div');
    div.innerHTML = `<strong>t${t.table_id}</strong> · ${t.kind} · max ${t.max_entries}`;
    if (t.entries.length === 0) {
      div.innerHTML += '<div style="color:#666">empty</div>';
    } else {
      const wrap = document.createElement('div');
      wrap.className = 'table-wrap';
      const tbl = document.createElement('table');
      tbl.innerHTML = `<thead><tr><th>id</th><th>match</th><th>action</th></tr></thead>`;
      const tbody = document.createElement('tbody');
      for (const e of t.entries) {
        const tr = document.createElement('tr');
        tr.innerHTML = `<td>${e.id}</td><td>${fmtTableKey(t.kind, e)}</td>`
          + `<td>${fmtTableAction(e, peerByPort)}</td>`;
        tbody.appendChild(tr);
      }
      tbl.appendChild(tbody);
      wrap.appendChild(tbl);
      div.appendChild(wrap);
    }
    ui.inspectorTables.appendChild(div);
  }
  ui.inspectorArrays.innerHTML = '';
  for (const r of data.registers) {
    const d = document.createElement('div');
    d.textContent = `register a${r.array_id}: ${r.size} u64 slots`;
    ui.inspectorArrays.appendChild(d);
  }
  for (const c of data.counters) {
    const d = document.createElement('div');
    d.textContent = `counter c${c.array_id}: ${c.size} u64 slots`;
    ui.inspectorArrays.appendChild(d);
  }
}

const PACKET_KIND_NAMES = ['Data', 'SimpleBgp', 'TraceProbe', 'TraceReply'];

function showLinkSummaryInspector(sum) {
  ui.inspector.hidden = false;
  ui.inspectorTitle.textContent = `Link L${sum.link} · packets in window`;
  setInspectorMode('link');
  const list = state.player.inspect_link(sum.link, sum.fromNs, sum.toNs);
  ui.inspectorLink.innerHTML = '';
  if (!list || list.length === 0) {
    ui.inspectorLink.innerHTML = '<div style="color:#666">no packets in this window</div>';
    return;
  }
  const wrap = document.createElement('div');
  wrap.className = 'table-wrap';
  const tbl = document.createElement('table');
  tbl.innerHTML = `<thead><tr><th>packet_id</th><th>size</th><th>egress @</th></tr></thead>`;
  const tbody = document.createElement('tbody');
  for (const p of list) {
    const tr = document.createElement('tr');
    tr.style.cursor = 'pointer';
    const idHex = `0x${BigInt(p.packet_id).toString(16)}`;
    const tNs = Number(p.at_ns);
    tr.innerHTML = `<td>${idHex}</td><td>${p.size_bytes}</td><td>${(tNs / 1e9).toFixed(6)}s</td>`;
    tr.addEventListener('click', () => {
      state.selectedLink = null;
      state.selectedPacket = p.packet_id;
      refreshPacketRoute();
      showPacketInspector({ packetId: p.packet_id, kind: 0 });
      draw();
    });
    tbody.appendChild(tr);
  }
  tbl.appendChild(tbody);
  wrap.appendChild(tbl);
  ui.inspectorLink.appendChild(wrap);
}

/**
 * How a packet ended, as one line. "in flight" is relative to the cursor,
 * not to the log: a packet delivered later still reads as in flight until
 * the cursor reaches its delivery.
 */
function packetOutcomeText(data) {
  const at = data.outcome_at_ns != null
    ? ` @ ${(Number(data.outcome_at_ns) / 1e9).toFixed(6)}s`
    : '';
  const node = data.outcome_node == null
    ? '?'
    : `${data.outcome_kind === 0 ? 'A' : 'S'}${data.outcome_node}`;
  switch (data.outcome) {
    case 1: return `delivered to ${node}${at}`;
    case 2: return `dropped at ${node}${at} (${data.drop_reason || 'unknown'})`;
    default: return 'in flight at the cursor';
  }
}

function showPacketInspector(pick) {
  ui.inspector.hidden = false;
  ui.inspectorTitle.textContent = `Packet 0x${BigInt(pick.packetId).toString(16)}`;
  setInspectorMode('packet');
  // The same `inspect_packet` result the route layer draws from. Every
  // caller refreshes it just before getting here, so the pane and the
  // canvas cannot disagree and the log is walked once instead of twice.
  const data = state.packetRoute;
  ui.inspectorPacket.innerHTML = '';
  if (!data) {
    ui.inspectorPacket.textContent = '(no ingress event seen yet for this packet)';
    return;
  }
  const dl = document.createElement('dl');
  const kindName = PACKET_KIND_NAMES[Number(data.kind)] || `kind${data.kind}`;
  const rows = [
    ['kind', kindName],
    ['size', `${data.size_bytes} bytes`],
    ['ip_src', fmtIp(data.ip_src)],
    ['ip_dst', fmtIp(data.ip_dst)],
    ['ip_proto', String(data.ip_proto)],
    ['ip_ttl', String(data.ip_ttl)],
    ['label_top', String(data.label_top)],
    ['label_depth', String(data.label_depth)],
    ['hops', data.hops.map(h => `S${h.switch}`).join(' → ') || '(none)'],
    ['outcome', packetOutcomeText(data)],
  ];
  for (const [k, v] of rows) {
    const dt = document.createElement('dt');
    dt.textContent = k;
    const dd = document.createElement('dd');
    dd.textContent = v;
    dl.appendChild(dt);
    dl.appendChild(dd);
  }
  ui.inspectorPacket.appendChild(dl);
}
