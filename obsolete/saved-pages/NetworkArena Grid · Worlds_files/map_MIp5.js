// The world map, drawn as the handout's one-world figure, from the JSON the page carries.
(function () {
  var D = JSON.parse(document.getElementById('mapdata').textContent);
  var S = D.sectors, cx = 380, cy = 380, RING = 262, ROUT = 222, RIN = 158, RIDGE = 190, KC = D.kc;
  var me = D.seats.filter(function (s) { return s.kind === 'me'; })[0];
  var byTeam = {};
  D.seats.forEach(function (s) { if (s.team) byTeam[s.team] = s; });
  var sel = null;
  function ang(i) { return (-90 + i * 360 / S) * Math.PI / 180; }
  function pt(a, r) { return [cx + r * Math.cos(a), cy + r * Math.sin(a)]; }
  function off(k) { return (k % 2 ? 1 : -1) * 0.16 * 8 / S; }
  function seatPos(s) { return pt(ang(s.sector + .5) + off(s.slot), s.slot < 2 ? ROUT : RIN); }
  function esc(t) { return String(t).replace(/[&<>"]/g, function (c) { return {'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'}[c]; }); }
  function plate(x, y, cs, col) {
    var ws = cs.map(function (c) { return c.length * 8.2 + 16; }), tot = ws.reduce(function (a, b) { return a + b; }), x0 = x - tot / 2;
    var h = '<rect x="' + x0 + '" y="' + (y - 13) + '" width="' + tot + '" height="26" rx="4" fill="#000" stroke="' + col + '" stroke-width="1.5"/>';
    cs.forEach(function (c, i) {
      var w = ws[i];
      if (i === 0) h += '<path d="M' + (x0 + 4) + ' ' + (y - 13) + 'h' + (w - 4) + 'v26h-' + (w - 4) + 'a4 4 0 0 1-4-4v-18a4 4 0 0 1 4-4z" fill="' + col + '"/>';
      else h += '<line x1="' + x0 + '" y1="' + (y - 13) + '" x2="' + x0 + '" y2="' + (y + 13) + '" stroke="' + col + '" stroke-width="1.2" opacity=".6"/>';
      h += '<text x="' + (x0 + w / 2) + '" y="' + (y + 5) + '" text-anchor="middle" font-size="13.5" style="font-weight:700;font-style:italic;fill:' + (i === 0 ? '#0b0b10' : '#fff') + '">' + esc(c) + '</text>';
      x0 += w;
    });
    return h;
  }
  function cells(g) {
    var c = g.kind === 'peer' ? ['PEERING'] : [g.kind.toUpperCase(), g.side];
    if (g.n > 1) c[0] += ' ×' + g.n;
    return c;
  }
  function draw() {
    var h = '', mp = me ? seatPos(me) : [cx, cy];
    if (me) {
      var a0 = ang(me.sector - 1), a1 = ang(me.sector + 2), r0 = RIN - 30, r1 = ROUT + 24, q = [pt(a0, r1), pt(a1, r1), pt(a1, r0), pt(a0, r0)];
      var big = 3 * 360 / S > 180 ? 1 : 0;
      h += '<path d="M' + q[0] + ' A' + r1 + ' ' + r1 + ' 0 ' + big + ' 1 ' + q[1] + ' L' + q[2] + ' A' + r0 + ' ' + r0 + ' 0 ' + big + ' 0 ' + q[3] + ' Z" fill="rgba(255,255,255,.06)" stroke="rgba(255,255,255,.35)" stroke-width="1.5"/>';
    }
    if (S % 2 === 0) for (var i = 0; i < S / 2; i++) {
      var a = pt(ang(i), RING), b = pt(ang(i + S / 2), RING);
      h += '<line x1="' + a[0] + '" y1="' + a[1] + '" x2="' + b[0] + '" y2="' + b[1] + '" stroke="#6e6e7e" stroke-width="3" stroke-dasharray="0.1 9" stroke-linecap="round"/>';
    }
    for (var s = 0; s < S; s++) {
      var p1 = pt(ang(s + .5) - 0.2 * 8 / S, RIDGE), p2 = pt(ang(s + .5) + 0.2 * 8 / S, RIDGE);
      h += '<line x1="' + p1[0] + '" y1="' + p1[1] + '" x2="' + p2[0] + '" y2="' + p2[1] + '" stroke="#44444f" stroke-width="4" stroke-linecap="round"/>';
    }
    if (me) h += '<line x1="' + cx + '" y1="' + cy + '" x2="' + mp[0] + '" y2="' + mp[1] + '" stroke="#9c9cab" stroke-width="2" stroke-dasharray="3 5"/>';
    h += '<circle cx="' + cx + '" cy="' + cy + '" r="46" fill="#15151c" stroke="#9c9cab" stroke-width="1.5"/><text x="' + cx + '" y="' + (cy + 6) + '" text-anchor="middle" font-size="17" style="fill:#fff;font-style:italic;font-weight:800">TIER-1</text>';
    (D.hardware || []).forEach(function (x) {
      var t = D.seats.filter(function (q) { return q.as_id === x.as_id; })[0];
      if (!t || x.far === undefined) return;
      var a = seatPos(t), b = pt(ang(x.far), RING);
      h += '<line x1="' + a[0] + '" y1="' + a[1] + '" x2="' + b[0] + '" y2="' + b[1] + '" stroke="#b36bff" stroke-width="3" opacity=".85"/>';
    });
    var tags = '', used = {};
    D.agreements.forEach(function (g) {
      var t = byTeam[g.team]; if (!t || !me || g.state === 'ends') return;
      var b = seatPos(t), col = KC[g.kind], mx = (mp[0] + b[0]) / 2, my = (mp[1] + b[1]) / 2, c = [mx + (cx - mx) * .35, my + (cy - my) * .35];
      h += '<path d="M' + mp[0] + ' ' + mp[1] + ' Q' + c[0] + ' ' + c[1] + ' ' + b[0] + ' ' + b[1] + '" fill="none" stroke="' + col + '" stroke-width="4" stroke-linecap="round"' + (g.kind === 'backup' ? ' stroke-dasharray="9 7"' : '') + '/>';
      h += '<circle cx="' + b[0] + '" cy="' + b[1] + '" r="13" fill="none" stroke="' + col + '" stroke-width="2.5"/>';
      var key = t.sector + (t.slot < 2 ? 'o' : 'i'), n = used[key] = (used[key] || 0) + 1;
      var tp = pt(ang(t.sector + .5), t.slot < 2 ? ROUT + 40 + (n - 1) * 30 : RIN - 60 - (n - 1) * 30);
      tags += plate(tp[0], tp[1], cells(g), col);
    });
    (D.offers || []).forEach(function (o) {
      var t = byTeam[o.team]; if (!t || !me) return;
      var b = seatPos(t), mx = (mp[0] + b[0]) / 2, my = (mp[1] + b[1]) / 2, c = [mx - (cx - mx) * .3, my - (cy - my) * .3];
      h += '<path d="M' + mp[0] + ' ' + mp[1] + ' Q' + c[0] + ' ' + c[1] + ' ' + b[0] + ' ' + b[1] + '" fill="none" class="of-line ' + o.dir + '" stroke="#ff7a00" stroke-width="3.5" stroke-dasharray="1 8" stroke-linecap="round"><title>' + (o.kind === 'peer' ? 'peering' : o.kind) + (o.dir === 'in' ? ' offer from them, waiting for you' : ' offer you sent, not signed yet') + '</title></path>';
      h += '<circle class="of-ring" cx="' + b[0] + '" cy="' + b[1] + '" r="17" fill="none" stroke="#ff7a00" stroke-width="2"' + (o.dir === 'in' ? '' : ' stroke-dasharray="3 4"') + '/>';
    });
    var codes = {};
    (D.hardware || []).forEach(function (x) { codes[x.as_id] = (codes[x.as_id] || '') + (codes[x.as_id] && codes[x.as_id].indexOf(x.code) >= 0 ? '' : x.code); });
    D.seats.forEach(function (t) {
      var p = seatPos(t), isSel = sel && sel.as_id === t.as_id, dot;
      if (t.kind === 'me') dot = '<circle cx="' + p[0] + '" cy="' + p[1] + '" r="11" fill="#e10600" stroke="#fff" stroke-width="2.5"/>';
      else if (t.kind === 'ai') dot = '<circle cx="' + p[0] + '" cy="' + p[1] + '" r="' + (t.nb ? 7 : 6) + '" fill="#0b0b10" stroke="' + (t.nb ? '#c8c8d0' : '#6e6e7e') + '" stroke-width="2.5"/>';
      else dot = '<circle cx="' + p[0] + '" cy="' + p[1] + '" r="' + (t.nb ? 8 : 6.5) + '" fill="' + (t.kind === 'empty' ? '#2c2c37' : (t.nb ? '#c8c8d0' : '#44444f')) + '"/>';
      if (codes[t.as_id]) dot += '<text x="' + (p[0] + 12) + '" y="' + (p[1] - 10) + '" font-size="12" style="fill:#b36bff;font-weight:800">' + esc(codes[t.as_id]) + '</text>';
      h += '<g class="seat" data-as="' + t.as_id + '" tabindex="0" role="button" aria-label="' + esc(t.name) + '"><circle cx="' + p[0] + '" cy="' + p[1] + '" r="18" fill="transparent"/>' + dot + (isSel && t.kind !== 'me' ? '<circle cx="' + p[0] + '" cy="' + p[1] + '" r="14" fill="none" stroke="#ffd800" stroke-width="2"/>' : '') + '</g>';
    });
    for (var i2 = 0; i2 < S; i2++) {
      var q2 = pt(ang(i2), RING), l = pt(ang(i2), 298);
      h += '<rect x="' + (q2[0] - 15) + '" y="' + (q2[1] - 15) + '" width="30" height="30" rx="4" fill="#fff"/><text x="' + q2[0] + '" y="' + (q2[1] + 6) + '" text-anchor="middle" font-size="17" style="fill:#0b0b10;font-weight:800;font-style:italic">' + i2 + '</text>';
      h += '<text x="' + l[0] + '" y="' + (l[1] + 5) + '" text-anchor="middle" font-size="13" style="fill:#9c9cab;font-weight:600;letter-spacing:.08em">IXP ' + i2 + '</text>';
    }
    for (var s2 = 0; s2 < S; s2++) {
      var l2 = pt(ang(s2 + .5), 334);
      h += '<text x="' + l2[0] + '" y="' + (l2[1] + 5) + '" text-anchor="middle" font-size="14" style="fill:#fff;font-weight:800;font-style:italic;letter-spacing:.04em">SECTOR ' + s2 + '</text>';
    }
    var svg = document.getElementById('map');
    svg.innerHTML = h + tags;
    [].forEach.call(svg.querySelectorAll('.seat'), function (g) {
      var pick = function () { sel = D.seats.filter(function (x) { return x.as_id === +g.dataset.as; })[0]; draw(); };
      g.addEventListener('click', pick);
      g.addEventListener('keydown', function (ev) { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); pick(); } });
    });
    card();
    document.getElementById('worldAgr').innerHTML = D.agreements.length ? D.agreements.map(function (g) {
      var t = byTeam[g.team];
      return '<div class="row' + (g.state === 'ends' ? ' rn-end' : '') + '" style="justify-content:space-between"><b>' + esc(t ? t.name : '?') + '</b><span class="plate" style="--pc:' + KC[g.kind] + '">' +
        cells(g).concat([g.rounds]).map(function (c) { return '<span>' + esc(c) + '</span>'; }).join('') + '</span></div>';
    }).join('') : '<div class="small muted">None for the next round. You reach everyone through the Tier-1.</div>';
  }
  function card() {
    var t = sel || me;
    if (!t) { document.getElementById('seatCard').innerHTML = '<h2>Seat</h2><div class="small">You have no seat in this world.</div>'; return; }
    var where;
    if (t.kind === 'me') where = 'Your seat. Your hubs are in the towns at IXP ' + t.sector + ' and IXP ' + ((t.sector + 1) % S) + '.';
    else if (t.kind === 'empty') where = 'No team: run by us with our starter. It cannot sign agreements.';
    else if (t.nb) {
      var d = ((t.sector - me.sector) % S + S) % S;
      where = (d !== 0 && d !== 1 && d !== S - 1) ? 'Possible neighbour: meets you at the far end of a link across the ring.' :
        'Possible neighbour: meets you at IXP ' + (d === 0 ? t.sector + ' and ' + ((t.sector + 1) % S) + ' (same sector)' : d === 1 ? t.sector : me.sector) + '.' +
        (d === 0 && ((t.slot < 2) === (me.slot < 2)) ? ' Your pass-mate.' : '');
    } else where = 'Not a neighbour of yours in this world. Only microwave links cross the ring.';
    var h = '<h2>' + (t.kind === 'me' ? 'Your seat' : 'Seat') + '</h2><div class="row"><span class="badge' + (['#3671c6', '#229971', '#c92d4b', '#6692ff', '#0090ff', '#00a19c', '#e10600', '#4a4a58'].indexOf(t.liv) >= 0 ? ' dark' : '') + '" style="--liv:' + t.liv + '">' + esc(t.code) + '</span><b style="font-size:20px;font-weight:600">' + esc(t.name) + '</b></div>';
    h += '<div class="strip"><div><span class="num">W' + D.world + '</span><span class="lbl">World</span></div><div><span class="num">S' + t.sector + '</span><span class="lbl">Sector · slot ' + t.slot + '</span></div><div><span class="num">' + (t.slot < 2 ? 'North' : 'South') + '</span><span class="lbl">Pass</span></div></div><div class="small">' + where + '</div>';
    var mine = (D.hardware || []).filter(function (x) { return x.as_id === t.as_id; });
    if (mine.length) h += '<div class="small"><b>Hardware:</b> ' + mine.map(function (x) {
      return esc(x.name) + (x.far !== undefined ? ' (IXP ' + x.ixp + ' to IXP ' + x.far + ')' : '') + ' from Round ' + x.since; }).join(' · ') + '</div>';
    if (t.kind === 'ai') h += '<div class="small muted">Played by AI. Deals only through offers, no chat. Acts after each round\'s results and 8:00–9:00 each morning.</div>';
    var offs = (D.offers || []).filter(function (o) { return o.team === t.team; }), inc = offs.filter(function (o) { return o.dir === 'in'; })[0];
    offs.forEach(function (o) {
      h += '<div class="small' + (o.dir === 'in' ? ' warn' : '') + '"><b>Open offer:</b> ' + (o.dir === 'in' ? 'they offer you ' : 'you sent ') + (o.kind === 'peer' ? 'peering' : o.kind + ' (' + o.side.toLowerCase() + ')') + ', not signed yet.</div>';
    });
    if (t.kind !== 'me' && t.kind !== 'empty' && t.nb) h += '<div class="row">' + (inc ? '<a class="btn pri" href="/agreements#offer' + inc.id + '">Review their offer</a>' : '') + '<a class="btn' + (offs.length ? '' : ' pri') + '" href="/agreements?w=' + D.world + '&to=' + t.team + '">' + (offs.length ? 'Make another offer' : 'Make an offer') + '</a>' + (t.kind === 'ai' ? '' : '<a class="btn" href="/chat?c=dm&to=' + t.team + '">Message</a>') + '</div>';
    document.getElementById('seatCard').innerHTML = h;
  }
  draw();
})();
