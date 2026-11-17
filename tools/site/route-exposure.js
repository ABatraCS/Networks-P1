/* Local route evidence and export-policy comparison. No game actions. */
(() => {
  const el = (tag, attrs = {}, ...children) => {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
    node.append(...children);
    return node;
  };
  const roles = {provider: "We buy transit", customer: "We sell transit", peer: "We peer",
                 backup: "Backup only", none: "No ordinary link"};
  const state = {data: null, world: null, round: null, peer: null, mode: "recorded", intent: "", selected: null};
  const root = () => document.getElementById("route-exposure-body");
  const label = (id, world) => `AS${id}${world.map.find(s => s.as_id === Number(id))?.team ? " · " + world.map.find(s => s.as_id === Number(id)).team : ""}`;
  const table = (headers, rows) => el("div", {style: "overflow:auto;max-height:360px"}, el("table", {class: "data", style: "width:100%;text-align:left"},
    el("thead", {}, el("tr", {}, ...headers.map(h => el("th", {}, h)))),
    el("tbody", {}, ...rows.map(cells => el("tr", {}, ...cells.map(c => el("td", {style:"text-align:left"}, c)))))));
  const note = text => el("p", {class: "note"}, text);
  const yes = value => value == null ? "Unknown" : value ? "Announce" : "Withhold";
  function intended(text) {
    if (!text.trim()) return null;
    const values = text.split(/[,\s]+/).filter(Boolean);
    if (values.some(v => !/^\d+$/.test(v) || Number(v) < 1)) throw Error("Enter positive AS numbers separated by spaces or commas.");
    return new Set(values.map(Number));
  }
  function intentStatus(row, wanted) {
    if (!wanted || row.current == null) return "—";
    return wanted.has(row.dest) === row.current ? "Matches" : row.current ? "Outside intended set" : "Intended but withheld";
  }
  function relationExplanation(role) {
    if (role === "provider") return "We are the customer; this neighbour is our provider. Under the usual rule we advertise our own and customer-learned routes to it. Its selected routes can be passed to our customers. Packets can flow both ways.";
    if (role === "customer") return "We are the provider; this neighbour is our customer. Under the usual rule we advertise our selected non-Tier-1 routes to it, subject to loop checks. Its selected routes can be passed to our other ordinary neighbours. Packets can flow both ways.";
    if (role === "peer") return "Peers normally exchange their own and customer-learned routes. Passing a peer-learned route to another peer/provider exceeds the usual rule; explicit repository exceptions appear below.";
    if (role === "backup") return "Backup supplies a route between the buyer’s towns for switch failover. The platform handles it separately; rank/announce do not export backup routes.";
    if (role === "none") return "Without an ordinary link there are no ordinary announcements to this neighbour. This does not model a separate backup agreement.";
    return "The saved log does not establish a single ordinary role for this neighbour. Select an explicit role to inspect a hypothetical change.";
  }
  function flowMap(world, us, peer, row) {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", "0 0 680 340"); svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", "Selected route: potential packet flow through our AS");
    svg.style.cssText = "max-width:760px;width:100%;background:var(--plate);border-radius:6px";
    const add = (tag, attrs, text) => {
      const n = document.createElementNS(ns, tag);
      for (const [k,v] of Object.entries(attrs)) n.setAttribute(k, v);
      if (text !== undefined) n.textContent = text;
      svg.append(n); return n;
    };
    const seats = world.map, sectors = Math.max(1, ...seats.map(s => s.sector + 1));
    const positions = new Map(seats.map(s => {
      const a = 2 * Math.PI * (s.sector + (s.slot + .5) / 4) / sectors - Math.PI / 2;
      return [s.as_id, [340 + 270 * Math.cos(a), 165 + 130 * Math.sin(a)]];
    }));
    // Packet direction is opposite to the route announcement on its first leg.
    const path = row ? [row.to, us, ...row.as_path] : [Number(peer), us];
    for (let i = 1; i < path.length; i++) {
      const a = positions.get(path[i-1]), b = positions.get(path[i]);
      if (!a || !b) continue;
      add("line", {x1:a[0], y1:a[1], x2:b[0], y2:b[1], stroke:"var(--provider)", "stroke-width":2.5});
      const angle = Math.atan2(b[1]-a[1], b[0]-a[0]);
      const x = a[0] + .67*(b[0]-a[0]), y = a[1] + .67*(b[1]-a[1]);
      add("path", {d:`M${x-9*Math.cos(angle-.5)},${y-9*Math.sin(angle-.5)} L${x},${y} L${x-9*Math.cos(angle+.5)},${y-9*Math.sin(angle+.5)}`, fill:"none", stroke:"var(--provider)", "stroke-width":2.5});
    }
    for (const s of seats) {
      const [x,y] = positions.get(s.as_id);
      const circle = add("circle", {cx:x, cy:y, r: s.as_id === us ? 13 : 10,
        fill: s.as_id === us ? "var(--us)" : path.includes(s.as_id) ? "var(--provider)" : "var(--surface)", stroke:"var(--ink-2)"});
      const title = document.createElementNS(ns, "title"); title.textContent = label(s.as_id, world); circle.append(title);
      add("text", {x,y:y+4,"text-anchor":"middle","font-size":10,fill:"var(--ink)"}, s.as_id);
    }
    add("text", {x:340,y:330,"text-anchor":"middle","font-size":12,fill:"var(--ink)"}, row ? `Potential packets: ${path.map(n=>`AS${n}`).join(" → ")}` : "Select an announced destination below to trace potential packets");
    return svg;
  }
  function render() {
    if (!state.data || !state.world || !state.round) return;
    const data = state.data, world = data.worlds[String(state.world)];
    if (!world) { root().replaceChildren(note("No saved map for this world.")); return; }
    const round = data.rounds.find(r => r.world === state.world && r.round === state.round);
    const intro = [note(`W${state.world} · route evidence R${state.round}. Map/agreements read ${data.as_of}. Check saved facts on the website before acting.`),
      note("A single transit link means one buyer and one seller, with packets in both directions. Reverse packets do not create a second transit sale. Standard transit bills the customer for both directions; a custom file’s settlement code decides its payments."),
      note("Reciprocal transit means two provider/customer relationships, not merely two packet directions. Opposite transit links are not safely interpreted as a mutual service: the local simulator picks the first ordinary relationship for a pair. Inspect the roles actually recorded.")];
    if (!round || round.error) { root().replaceChildren(...intro, el("p",{class:"alert"},round?.error || "No saved route log for this round.")); return; }
    const peers = Object.keys(round.scenarios).map(Number);
    if (!peers.includes(state.peer)) state.peer = peers[0];
    const peerSelect = el("select", {"aria-label":"Route neighbour"}, ...peers.map(p=>el("option",{value:p},label(p,world))));
    peerSelect.value = state.peer;
    peerSelect.onchange = e => {state.peer=Number(e.target.value);state.selected=null;state.intent="";render();};
    const modes = el("select", {"aria-label":"Transit scenario"}, el("option",{value:"recorded"},"Recorded border role"),
      ...Object.entries(roles).map(([key,text])=>el("option",{value:key},`What if: ${text.toLowerCase()}`)));
    modes.value=state.mode; modes.onchange=e=>{state.mode=e.target.value;state.selected=null;render();};
    const intent = el("input", {type:"text",placeholder:"Optional AS list, e.g. 1, 2, 3", "aria-label":"Intended export destinations"});
    intent.value=state.intent;
    const compare = el("button",{type:"button"},"Compare my intended set");
    compare.onclick=()=>{state.intent=intent.value;render();};
    const variant = round.scenarios[String(state.peer)]?.[state.mode];
    if (!variant) {root().replaceChildren(...intro,note("No border candidates recorded."));return;}
    let wanted=null, intentError="";
    try {wanted=intended(state.intent);} catch(error) {intentError=error.message;}
    const controls=el("div",{class:"controls"},el("label",{},"Neighbour ",peerSelect),el("label",{},"Compare ",modes),el("label",{},"Destinations we intend to expose ",intent),compare);
    const exports=variant.exports, onward=variant.onward;
    const baseline=round.scenarios[String(state.peer)].recorded;
    const changes=(section)=>{
      if (state.mode==="recorded" || baseline.error) return null;
      const key=r=>`${r.dest}:${r.to}`;
      const before=new Map(baseline[section].filter(r=>r.current).map(r=>[key(r),r]));
      const after=new Map(variant[section].filter(r=>r.current).map(r=>[key(r),r]));
      const describe=items=>items.map(r=>`AS${r.dest} to AS${r.to}`).join(", ") || "none";
      return note(`With paths fixed, ${section==="exports"?"exports to this neighbour":"onward exports"} versus recorded role — newly allowed: ${describe([...after].filter(([k])=>!before.has(k)).map(([,r])=>r))}; withdrawn: ${describe([...before].filter(([k])=>!after.has(k)).map(([,r])=>r))}.`);
    };
    const picked=exports.find(r=>r.dest===state.selected && r.current);
    const diagram=el("div",{},flowMap(world, round.as_id, state.peer, picked),note("Arrows show potential packet flow, not observed traffic. Advertising “I reach D” to N invites N → us → D. The reverse path is independently selected."));
    const makeRows=(rows,checkIntent)=>rows.map(r=>{
      const choose=el("button",{type:"button"},`AS${r.dest}`);
      choose.disabled=!r.current || !checkIntent;
      choose.onclick=()=>{state.selected=r.dest;render();};
      return [choose, `AS${r.to}`, r.rel === "own" ? "Our own AS" : `via AS${r.neighbour} · ${r.effective_rel}`,
        r.as_path.length ? r.as_path.map(n=>`AS${n}`).join(" → ") : "Local delivery", yes(r.usual), yes(r.current),
        r.error || (r.platform_blocked ? "Platform blocks (loop / Tier-1 / non-ordinary link)" : r.difference),
        checkIntent ? intentStatus(r,wanted) : "—"];
    });
    const headers=["Destination","Announce to","Selected route","Path after us","Usual rule","Repository policy","Difference / reason","Our intended set"];
    const meter=round.volumes[String(state.peer)];
    const chosen=round.selected.filter(r=>r.neighbour===state.peer && r.rel!=="own");
    const agreementRows=world.links.filter(l=>[l.buyer,l.seller].includes(data.team)).filter(l=>[l.buyer,l.seller].includes(world.map.find(s=>s.as_id===state.peer)?.team));
    const missingIntent=wanted ? [...wanted].filter(d=>!exports.some(r=>r.dest===d)) : [];
    root().replaceChildren(...intro,controls,note(relationExplanation(variant.role)),
      note("Usual rule is a comparison baseline, not a recommended strategy. Repository policy is evaluated from current local source on logged selections; actual round announcements and remote policies are unknown."),
      note("What-if changes this neighbour’s role while holding selected paths fixed. It does not recompute rank or convergence, discover a new provider’s routes, predict congestion, or change any program/agreement."),
      ...(variant.error ? [el("p",{class:"alert"},variant.error)] : []),
      ...(intentError ? [el("p",{class:"alert"},intentError)] : []),
      ...(missingIntent.length ? [note(`No selected-route evidence to assess intended destinations: ${missingIntent.map(n=>`AS${n}`).join(", ")}.`)] : []),
      ...(round.policy_failed ? [el("p",{class:"alert"},`Recorded policy failure: ${round.policy_failed}. The platform used the usual rule in that round.`)] : []),
      ...(round.routes_unsettled ? [el("p",{class:"alert"},"Recorded routes did not settle.")] : []),
      note(meter ? `Recorded customer traffic on this border: ${meter.in_mb.toFixed(2)} Mb in; ${meter.out_mb.toFixed(2)} Mb out. These are border totals, not per-destination demand or payments.` : round.meters_available ? "No meter rows for this border; volume unknown." : "No saved meters; volume unknown."),
      diagram, el("h3",{},"Routes we expose to this neighbour"),
      note(`${exports.filter(r=>r.current).length} recorded route entries would be announced by repository policy; ${exports.filter(r=>r.usual).length} by the usual rule.`),
      ...(changes("exports") ? [changes("exports")] : []), table(headers, makeRows(exports,true)),
      el("h3",{},"Routes selected through this neighbour"), note(chosen.length ? chosen.map(r=>`AS${r.dest} via ${r.as_path.map(n=>`AS${n}`).join(" → ")}`).join("; ") : "No selected routes recorded through this neighbour. This does not establish what it offered or would offer after a new deal."),
      el("h3",{},"Where we pass this neighbour’s selected routes onward"),
      ...(changes("onward") ? [changes("onward")] : []),
      onward.length ? table(headers,makeRows(onward,false)) : note("No onward comparisons available from the recorded routes and border roles."),
      el("h3",{},`Saved agreement legs for Round ${data.next_round.n}`),
      agreementRows.length ? table(["File / form","Link","Status","Covers next round"],agreementRows.map(l=>[
        `${l.source} ${l.id}`,l.kind==="peer" ? `${l.buyer} ↔ ${l.seller}: peer` : `${l.buyer} buys ${l.kind} from ${l.seller}`,
        String(l.status),l.active ? "Yes" : "No"])) : note("No saved agreement leg for this pair. Joint-bid membership with links: [] creates no link."),
      ...round.notes.map(note),
      note(`Source: ${round.source}. Policy source SHA256 ${data.policy_sha256.slice(0,12)}; exceptions ${data.rules_sha256.slice(0,12)}. Tier-1-learned routes are never passed on; an ordinary transit seller cannot export the Tier-1 default.`));
  }
  window.RouteExposure={select(world,round){
    if (state.world!==Number(world) || state.round!==Number(round)) {
      state.peer=null;state.selected=null;state.intent="";state.mode="recorded";
    }
    state.world=Number(world);state.round=Number(round);render();
  },intended,intentStatus,relationExplanation};
  async function load() {
    try {
      const response=await fetch("/api/route-exposure");
      if (!response.ok) throw Error(await response.text());
      state.data=await response.json();
      state.world=Number(document.getElementById("world").value)||state.world;
      state.round=Number(document.getElementById("round").value)||state.round;
      render();
    } catch(error) {root().replaceChildren(el("p",{class:"alert"},`Route analysis unavailable: ${error.message}`));}
  }
  load();
})();
