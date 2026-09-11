// Graph layout for the topology canvas.
//
// The worlds are generated from a family (ring + chords, grid, hub and
// spoke, dumbbell) and then have their switch ids shuffled, so the only
// record of the intended shape is the edge set. Drawing the switches in
// id order around a circle throws that away: a grid shows up as a circle
// with chords across it.
//
// So instead of placing nodes, we place *distances*. Compute the hop
// count between every pair of switches, then look for the drawing whose
// straight-line distances match those hop counts as closely as possible.
// A ring's hop counts are only satisfiable by a circle, a grid's by a
// mesh, and the shape falls out on its own.
//
// The measure of "as closely as possible" is Kamada-Kawai stress:
//
//     stress(X) = sum over pairs  w_ij * (|x_i - x_j| - d_ij)^2
//
// with w_ij = d_ij^-2, which makes a hop of error on a short path cost
// more than the same error across the diameter. `smacof` below minimizes
// it by majorization: each iteration solves an easier quadratic upper
// bound on the stress, so the true stress falls monotonically.
//
// Nothing here touches the canvas or the DOM. Coordinates come out
// normalized to a [0,1] box; the caller scales them to pixels.

/** Shortest-path hop counts from `src` to every node. Unreachable = -1. */
function bfs(src, adj, n) {
  const dist = new Array(n).fill(-1);
  dist[src] = 0;
  const queue = [src];
  for (let head = 0; head < queue.length; head++) {
    const u = queue[head];
    for (const v of adj[u]) {
      if (dist[v] === -1) {
        dist[v] = dist[u] + 1;
        queue.push(v);
      }
    }
  }
  return dist;
}

/**
 * All-pairs hop counts. Pairs in different components have no hop count
 * at all, and `Infinity` would make every later formula NaN, so they get
 * one longer than the widest real path: far enough that majorization
 * pushes the components apart, finite enough to stay solvable.
 */
function hopMatrix(adj, n) {
  const d = [];
  let diameter = 1;
  for (let i = 0; i < n; i++) {
    d.push(bfs(i, adj, n));
    for (const v of d[i]) if (v > diameter) diameter = v;
  }
  const disconnected = diameter + 1;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (d[i][j] === -1) d[i][j] = disconnected;
    }
  }
  return d;
}

/**
 * Classical multidimensional scaling: the starting layout for `smacof`.
 *
 * Double-centering -d_ij^2 / 2 gives a matrix whose two leading
 * eigenvectors are the 2-D projection that preserves the hop counts best
 * in a least-squares sense. Power iteration finds them; the second is
 * deflated against the first to keep the axes independent.
 *
 * Majorization is a local method, so where it starts decides which shape
 * it finds. From a circle a grid folds onto itself and stays folded.
 * From classical MDS the grid is already a mesh and majorization only
 * has to tighten it. It is also deterministic, which matters: a random
 * start would redraw the topology differently on every load.
 */
function classicalMds(d, n) {
  // b = -1/2 * J D2 J, built directly from row/column/grand means.
  const sq = [];
  const rowMean = new Array(n).fill(0);
  let grandMean = 0;
  for (let i = 0; i < n; i++) {
    sq.push(new Array(n));
    for (let j = 0; j < n; j++) {
      const v = d[i][j] * d[i][j];
      sq[i][j] = v;
      rowMean[i] += v;
    }
    rowMean[i] /= n;
    grandMean += rowMean[i];
  }
  grandMean /= n;
  const b = [];
  for (let i = 0; i < n; i++) {
    b.push(new Array(n));
    for (let j = 0; j < n; j++) {
      b[i][j] = -0.5 * (sq[i][j] - rowMean[i] - rowMean[j] + grandMean);
    }
  }

  const mul = (v) => {
    const out = new Array(n).fill(0);
    for (let i = 0; i < n; i++) {
      let s = 0;
      for (let j = 0; j < n; j++) s += b[i][j] * v[j];
      out[i] = s;
    }
    return out;
  };
  const norm = (v) => Math.sqrt(v.reduce((a, x) => a + x * x, 0));

  // A fixed, spread-out seed vector: deterministic, and unlikely to be
  // orthogonal to the eigenvector we are after.
  const seed = () => {
    const v = new Array(n);
    for (let i = 0; i < n; i++) v[i] = Math.sin((i + 1) * 1.37) + 0.3;
    return v;
  };
  const power = (deflate) => {
    let v = seed();
    let lambda = 0;
    for (let iter = 0; iter < 200; iter++) {
      if (deflate) {
        // Remove the component along the already-found eigenvector.
        let dot = 0;
        for (let i = 0; i < n; i++) dot += v[i] * deflate.vec[i];
        for (let i = 0; i < n; i++) v[i] -= dot * deflate.vec[i];
      }
      const next = mul(v);
      const len = norm(next);
      if (len < 1e-12) return { vec: new Array(n).fill(0), value: 0 };
      for (let i = 0; i < n; i++) next[i] /= len;
      lambda = len;
      v = next;
    }
    return { vec: v, value: lambda };
  };

  const e1 = power(null);
  const e2 = power(e1);
  const s1 = Math.sqrt(Math.max(e1.value, 0));
  const s2 = Math.sqrt(Math.max(e2.value, 0));
  const pos = [];
  for (let i = 0; i < n; i++) {
    pos.push([e1.vec[i] * s1, e2.vec[i] * s2]);
  }
  return pos;
}

/**
 * Stress majorization (SMACOF). Each iteration replaces the stress with
 * a quadratic that touches it at the current layout and sits above it
 * everywhere else, then jumps to that quadratic's minimum — which is the
 * weighted average of where each other node would like this one to be.
 * Stress cannot rise, so this just runs to a fixed point.
 */
function smacof(pos, d, n, iterations = 300) {
  // w_ij = d_ij^-2, precomputed with the row sums the update divides by.
  const w = [];
  const wSum = new Array(n).fill(0);
  for (let i = 0; i < n; i++) {
    w.push(new Array(n).fill(0));
    for (let j = 0; j < n; j++) {
      if (i === j) continue;
      const wij = 1 / (d[i][j] * d[i][j]);
      w[i][j] = wij;
      wSum[i] += wij;
    }
  }

  let cur = pos.map((p) => [p[0], p[1]]);
  let prevStress = Infinity;
  for (let iter = 0; iter < iterations; iter++) {
    const next = [];
    for (let i = 0; i < n; i++) {
      if (wSum[i] === 0) {
        next.push([cur[i][0], cur[i][1]]);
        continue;
      }
      let sx = 0;
      let sy = 0;
      for (let j = 0; j < n; j++) {
        if (i === j) continue;
        const dx = cur[i][0] - cur[j][0];
        const dy = cur[i][1] - cur[j][1];
        const len = Math.hypot(dx, dy);
        // Two nodes exactly on top of each other have no direction to
        // separate along; leaving them put lets a later iteration, moved
        // by their other neighbours, break the tie.
        const scale = len > 1e-9 ? d[i][j] / len : 0;
        sx += w[i][j] * (cur[j][0] + scale * dx);
        sy += w[i][j] * (cur[j][1] + scale * dy);
      }
      next.push([sx / wSum[i], sy / wSum[i]]);
    }
    cur = next;

    let stress = 0;
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const err = Math.hypot(cur[i][0] - cur[j][0], cur[i][1] - cur[j][1]) - d[i][j];
        stress += w[i][j] * err * err;
      }
    }
    // Converged: the remaining moves are smaller than the drawing can show.
    if (prevStress - stress < 1e-9 * Math.max(stress, 1)) break;
    prevStress = stress;
  }
  return cur;
}

/**
 * The angle to rotate the drawing by, so the same world always comes out
 * in the same pose.
 *
 * Two rules, because neither covers both cases. A long shape — a
 * dumbbell, a chain — should lie along its length on a canvas that is
 * wider than it is tall, which is the principal axis of the point cloud.
 * But a grid is as wide as it is tall, its principal axis is whichever
 * way the rounding fell, and it lands tilted at 45 degrees. A grid
 * instead wants the axis its *links* run along.
 *
 * So: use the principal axis when the shape is clearly longer one way,
 * and otherwise align the links. Link directions are averaged as 4*angle
 * to make the four quarter turns equivalent, since a grid rotated by 90
 * degrees is the same grid. When the links point every which way, as on
 * a ring, that average collapses to nothing and the pose does not matter
 * anyway.
 */
function poseAngle(centered, edgeList) {
  let sxx = 0;
  let sxy = 0;
  let syy = 0;
  for (const p of centered) {
    sxx += p[0] * p[0];
    sxy += p[0] * p[1];
    syy += p[1] * p[1];
  }
  // Eigenvalues of [[sxx, sxy], [sxy, syy]], for how elongated this is.
  const mean = (sxx + syy) / 2;
  const diff = Math.sqrt(((sxx - syy) / 2) ** 2 + sxy * sxy);
  const elongation = mean - diff > 1e-12 ? (mean + diff) / (mean - diff) : Infinity;
  if (elongation > 1.3) {
    return 0.5 * Math.atan2(2 * sxy, sxx - syy);
  }

  let rx = 0;
  let ry = 0;
  let count = 0;
  for (const [i, j] of edgeList) {
    const dx = centered[j][0] - centered[i][0];
    const dy = centered[j][1] - centered[i][1];
    if (Math.hypot(dx, dy) < 1e-9) continue;
    const a = 4 * Math.atan2(dy, dx);
    rx += Math.cos(a);
    ry += Math.sin(a);
    count++;
  }
  if (count === 0) return 0;
  // A short resultant means the links have no shared direction to align to.
  if (Math.hypot(rx, ry) / count < 0.3) {
    return 0.5 * Math.atan2(2 * sxy, sxx - syy);
  }
  return Math.atan2(ry, rx) / 4;
}

/**
 * Rotate and reflect to a canonical pose, then fit the unit box.
 *
 * Stress is blind to rotation and reflection, so the same topology can
 * come out sideways or mirrored depending on where MDS happened to land.
 * `poseAngle` picks the rotation; fixing the reflection from the node
 * ids keeps a world looking the same every time it is opened.
 */
function canonicalize(pos, n, edgeList) {
  let cx = 0;
  let cy = 0;
  for (const p of pos) {
    cx += p[0];
    cy += p[1];
  }
  cx /= n;
  cy /= n;
  const centered = pos.map((p) => [p[0] - cx, p[1] - cy]);

  const theta = poseAngle(centered, edgeList);
  const cos = Math.cos(-theta);
  const sin = Math.sin(-theta);
  const rotated = centered.map((p) => [
    p[0] * cos - p[1] * sin,
    p[0] * sin + p[1] * cos,
  ]);

  // Reflection: put the first node above the axis, and the second node
  // left of it. Arbitrary, but stable across loads and resizes.
  if (rotated[0][1] > 0) {
    for (const p of rotated) p[1] = -p[1];
  }
  if (n > 1 && rotated[1][0] > 0) {
    for (const p of rotated) p[0] = -p[0];
  }

  return fitUnitBox(rotated, n);
}

/**
 * Fit the points into [0,1]^2 with one scale for both axes, so the shape
 * is not stretched into whatever aspect ratio the canvas happens to have.
 */
function fitUnitBox(pts, n) {
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (const p of pts) {
    if (p[0] < minX) minX = p[0];
    if (p[0] > maxX) maxX = p[0];
    if (p[1] < minY) minY = p[1];
    if (p[1] > maxY) maxY = p[1];
  }
  const spanX = maxX - minX;
  const spanY = maxY - minY;
  const span = Math.max(spanX, spanY);
  if (!(span > 1e-9)) {
    // Every node in one spot (one switch, or an empty graph). Spread
    // them on a small circle rather than dividing by zero.
    return pts.map((_, i) => {
      const a = (i / Math.max(n, 1)) * Math.PI * 2;
      return [0.5 + 0.3 * Math.cos(a), 0.5 + 0.3 * Math.sin(a)];
    });
  }
  return pts.map((p) => [
    (p[0] - minX) / span + (1 - spanX / span) / 2,
    (p[1] - minY) / span + (1 - spanY / span) / 2,
  ]);
}

/**
 * Pull apart nodes drawn closer together than a switch is wide.
 *
 * Some graphs have no faithful flat drawing at all. The hub-and-spoke
 * family is the clear case: both hubs are one hop from every spoke and
 * every spoke is two hops from every other, which asks the two hubs to
 * occupy the same point — and stress obliges, landing them exactly on
 * top of each other where neither can be clicked. This nudges such pairs
 * apart by the smallest amount that makes them distinct, which distorts
 * the distances a little in exchange for a drawing you can use.
 */
function separate(pts, n, minSep, iterations = 40) {
  const out = pts.map((p) => [p[0], p[1]]);
  for (let iter = 0; iter < iterations; iter++) {
    let moved = false;
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const dx = out[j][0] - out[i][0];
        const dy = out[j][1] - out[i][1];
        const len = Math.hypot(dx, dy);
        if (len >= minSep) continue;
        let ux, uy;
        if (len < 1e-9) {
          // Exactly coincident: no direction to separate along, so take
          // one from the indices to keep the result deterministic.
          const a = ((i * 7 + j * 13) % 360) * (Math.PI / 180);
          ux = Math.cos(a);
          uy = Math.sin(a);
        } else {
          ux = dx / len;
          uy = dy / len;
        }
        // Each of the two moves half the shortfall, so they end up
        // exactly `minSep` apart and no further.
        const half = (minSep - len) / 2;
        out[i][0] -= ux * half;
        out[i][1] -= uy * half;
        out[j][0] += ux * half;
        out[j][1] += uy * half;
        moved = true;
      }
    }
    if (!moved) break;
  }
  return out;
}

/**
 * Lay out a graph so that drawn distance tracks hop count.
 *
 * `ids` are the node ids, `edges` a list of `[idA, idB]` pairs; both
 * self-loops and repeats are fine. `minSep` is the closest two nodes may
 * be drawn, as a fraction of the box. Returns a `Map` from id to
 * `{ x, y }` in [0,1], along with the final stress, which the caller can
 * show or ignore.
 */
export function layoutGraph(ids, edges, minSep = 0.05) {
  const n = ids.length;
  const index = new Map(ids.map((id, i) => [id, i]));
  if (n === 0) return { positions: new Map(), stress: 0 };

  const adj = [];
  for (let i = 0; i < n; i++) adj.push(new Set());
  for (const [a, b] of edges) {
    const ia = index.get(a);
    const ib = index.get(b);
    if (ia === undefined || ib === undefined || ia === ib) continue;
    adj[ia].add(ib);
    adj[ib].add(ia);
  }
  // Deduped edges, by index, for the pose step.
  const edgeList = [];
  for (let i = 0; i < n; i++) {
    for (const j of adj[i]) if (j > i) edgeList.push([i, j]);
  }

  const d = hopMatrix(adj.map((s) => [...s]), n);
  const start = classicalMds(d, n);
  const solved = smacof(start, d, n);
  const unit = fitUnitBox(separate(canonicalize(solved, n, edgeList), n, minSep), n);

  let stress = 0;
  for (let i = 0; i < n; i++) {
    for (let j = i + 1; j < n; j++) {
      const err = Math.hypot(solved[i][0] - solved[j][0], solved[i][1] - solved[j][1]) - d[i][j];
      stress += (err * err) / (d[i][j] * d[i][j]);
    }
  }

  const positions = new Map();
  ids.forEach((id, i) => positions.set(id, { x: unit[i][0], y: unit[i][1] }));
  return { positions, stress };
}

/**
 * Nodes evenly around a circle in the order given: the layout the viewer
 * used before this module existed. Kept as an option because it is the
 * honest drawing of a ring, and because a reader who wants ids in order
 * rather than shape can ask for it.
 */
export function layoutCircle(ids) {
  const positions = new Map();
  const n = Math.max(ids.length, 1);
  ids.forEach((id, i) => {
    const angle = (i / n) * Math.PI * 2 - Math.PI / 2;
    positions.set(id, {
      x: 0.5 + Math.cos(angle) * 0.5,
      y: 0.5 + Math.sin(angle) * 0.5,
    });
  });
  return { positions, stress: 0 };
}

/**
 * Where to hang an app off its switch.
 *
 * `neighborDirs` are unit vectors from the switch toward each of its
 * switch neighbours. The app goes in the widest angular gap between
 * them, so it never lands on top of a link — which is what the old
 * "push it away from the canvas centre" rule did constantly on a grid,
 * where away-from-centre is usually straight into the next switch over.
 * Several apps on one switch fan out inside that gap.
 */
export function appDirection(neighborDirs, appIndex, appCount) {
  if (neighborDirs.length === 0) {
    // No links to avoid: fan the apps over a full circle.
    const a = (appIndex / Math.max(appCount, 1)) * Math.PI * 2 - Math.PI / 2;
    return { x: Math.cos(a), y: Math.sin(a) };
  }
  const angles = neighborDirs
    .map((d) => Math.atan2(d.y, d.x))
    .sort((p, q) => p - q);
  let bestStart = angles[0];
  let bestGap = -1;
  for (let i = 0; i < angles.length; i++) {
    const from = angles[i];
    const to = i + 1 < angles.length ? angles[i + 1] : angles[0] + Math.PI * 2;
    const gap = to - from;
    if (gap > bestGap) {
      bestGap = gap;
      bestStart = from;
    }
  }
  // Spread the apps across the gap, keeping clear of the two links that
  // bound it: with one app that is the middle of the gap.
  const frac = (appIndex + 1) / (appCount + 1);
  const angle = bestStart + bestGap * frac;
  return { x: Math.cos(angle), y: Math.sin(angle) };
}
