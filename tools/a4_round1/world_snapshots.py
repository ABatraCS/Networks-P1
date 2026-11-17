#!/usr/bin/env python3
"""Convert locally saved A4 Worlds HTML into seat/link reference files.

Reads only script#mapdata JSON; never executes scripts or requests a URL.
"""
import argparse
from collections import defaultdict
import csv
from datetime import datetime, timezone
import hashlib
from html.parser import HTMLParser
import json
import os
from pathlib import Path
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parents[2]
CENTRAL = ZoneInfo('America/Chicago')


def file_timestamp(path):
    return datetime.fromtimestamp(path.stat().st_mtime, timezone.utc).astimezone(CENTRAL).isoformat(timespec='seconds')


def write_snapshot_markdown(path, content, maps, generated_at):
    rows = [[f"W{w}", d['source']['local_file_modified_at']] for w, d in sorted(maps.items())]
    note = '\n'.join([
        '**Snapshot timing — America/Chicago**', '',
        table(['Source world', 'Local HTML file modified at'], rows), '',
        'These are local saved-file modification times, used as capture-time proxies; '
        'the HTML does not supply an authoritative map capture timestamp. '
        'Hardware and agreements may have changed after these snapshots. '
        '“Since round 2” is an effective round, not the time an item was installed.', '',
        f'Markdown generated at: `{generated_at}`. Regenerating Markdown does not refresh the source observation.', '',
    ])
    duplicates = [f"W{w}: `{other['path']}` ({other['local_file_modified_at']})"
                  for w, d in sorted(maps.items())
                  for other in d['source'].get('equivalent_sources', [])]
    if duplicates:
        note += ('Equivalent saved mapdata also appears in ' + '; '.join(duplicates) +
                 '. The selected copy has the latest recorded local modification time; '
                 'the JSON retains both source hashes.\n\n')
    # Render source and ledger links relative to the chosen output directory.
    # Historical snapshots now live one level deeper, under obsolete/.
    content = content.replace('(<../../', f'(<{os.path.relpath(ROOT, path.parent)}/')
    ledger_link = os.path.relpath(ROOT / 'obsolete/a4-notes/round-1-ledger-links.md', path.parent)
    content = content.replace('(../round-1-ledger-links.md)', f'({ledger_link})')
    content = content.replace('\n\n', '\n\n> Historical snapshot; regeneration does not refresh the observations.\n\n', 1)
    title, body = content.split('\n', 1)
    path.write_text(title + '\n\n' + note + body)


class MapData(HTMLParser):
    def __init__(self):
        super().__init__()
        self.inside = False
        self.parts = []
        self.count = 0

    def handle_starttag(self, tag, attrs):
        if tag == "script" and dict(attrs).get("id") == "mapdata":
            self.inside = True
            self.count += 1

    def handle_endtag(self, tag):
        if tag == "script":
            self.inside = False

    def handle_data(self, data):
        if self.inside:
            self.parts.append(data)


def read_map(path):
    parser = MapData()
    parser.feed(path.read_text())
    if parser.count != 1:
        raise ValueError(f"{path}: expected one mapdata block")
    data = json.loads("".join(parser.parts))
    seats = data["seats"]
    if len(seats) != 32 or {s["as_id"] for s in seats} != set(range(1, 33)):
        raise ValueError(f"{path}: incomplete AS roster")
    if len({s["team"] for s in seats}) != 32:
        raise ValueError(f"{path}: duplicate team IDs")
    if sum(s["team"] == data["me"] for s in seats) != 1:
        raise ValueError(f"{path}: invalid own-team ID")
    data["source"] = {"path": str(path.relative_to(ROOT)),
                      "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                      "local_file_modified_at": file_timestamp(path),
                      "timestamp_basis": "Local file mtime; capture-time proxy, not server timestamp",
                      "extracted_from": "script#mapdata; local saved HTML only"}
    # Git does not preserve mtimes. Reuse the archived observation time only
    # when the source bytes still match the recorded artifact.
    manifest_path = ROOT / 'runs/artifact-sha256.json'
    if manifest_path.exists():
        archived = json.loads(manifest_path.read_text()).get(data['source']['path'], {})
        if (archived.get('sha256') == data['source']['sha256']
                and archived.get('local_file_modified_at')):
            data['source']['local_file_modified_at'] = archived['local_file_modified_at']
    return data


def select_maps(paths):
    """Use payload world IDs, deduplicating only semantically identical maps.

    HTML wrappers may differ while script#mapdata is identical. Keep all source
    hashes and select the latest recorded observation proxy for that payload.
    Different payloads for the same world need explicit user selection instead
    of silently combining snapshots or trusting a filename/mtime alone.
    """
    candidates = defaultdict(list)
    for path in sorted(paths):
        data = read_map(path.resolve())
        candidates[data['world']].append(data)
    if set(candidates) != {1, 2, 3, 4}:
        raise ValueError(f'expected all four saved world maps; found {sorted(candidates)}')
    maps = {}
    for world, copies in sorted(candidates.items()):
        payload = lambda d: {k: v for k, v in d.items() if k != 'source'}
        if any(payload(d) != payload(copies[0]) for d in copies[1:]):
            sources = ', '.join(d['source']['path'] for d in copies)
            raise ValueError(f'conflicting snapshots for world {world}: {sources}; '
                             'use --snapshot once per world to select explicit files')
        chosen = max(copies, key=lambda d: (
            datetime.fromisoformat(d['source']['local_file_modified_at']),
            d['source']['path']))
        others = [d['source'] for d in copies if d is not chosen]
        if others:
            chosen['source']['equivalent_sources'] = others
        maps[world] = chosen
    return maps


def cell(value):
    return str(value).replace("|", "\\|").replace("\n", " ")


def table(headers, rows):
    return "\n".join(["| " + " | ".join(headers) + " |",
                      "| " + " | ".join("---" for _ in headers) + " |"] +
                     ["| " + " | ".join(cell(v) for v in row) + " |" for row in rows])


def attachments(data, round_number=2):
    """Physical IXP attachments derived from the kit's numbering convention."""
    result = defaultdict(list)
    for seat in data["seats"]:
        a, sector = seat["as_id"], seat["sector"]
        result[a] += [dict(ixp=sector, switch=10*a+1, via="base west hub"),
                      dict(ixp=(sector+1) % data["sectors"], switch=10*a+2, via="base east hub")]
    for h in data["hardware"]:
        if h["since"] <= round_number and h["key"].startswith("cross_ring."):
            a = h["as_id"]
            if any(x["via"].startswith("cross_ring") for x in result[a]):
                raise ValueError("multiple far switches require explicit switch IDs")
            result[a].append(dict(ixp=h["far"], switch=10*a+5, via=h["key"]))
    return result


def endpoints(data, a, b):
    ports = attachments(data)
    return [dict(ixp=x["ixp"], a_switch=x["switch"], b_switch=y["switch"],
                 a_via=x["via"], b_via=y["via"])
            for x in ports[a] for y in ports[b] if x["ixp"] == y["ixp"]]


def endpoint_text(rows):
    return "; ".join(f"IXP {r['ixp']}: {r['a_switch']}–{r['b_switch']}" for r in rows) or "No known shared IXP"


def world_markdown(data):
    seats = {s["team"]: s for s in data["seats"]}
    by_as = {s["as_id"]: s for s in data["seats"]}
    own = seats[data["me"]]
    lines = [f"# World {data['world']} — saved seat and link snapshot", "",
             f"[Full link conversion](world-{data['world']}-links.md): agreements, offers, cross-ring links, and physical IXP attachments.", "",
             f"Source: [saved HTML](<../../{data['source']['path']}>). SHA-256: `{data['source']['sha256']}`.", "",
             f"Our team: **{own['name']}**, team ID **{own['team']}**, AS **{own['as_id']}**, sector **{own['sector']}**, slot **{own['slot']}**.", "",
             "This is the saved Round 2 preparation snapshot, not a live view or the Round 1 cutoff state. "
             "AS IDs are world-specific; team IDs identify the same team across worlds. "
             "The HTML's `me` field is a team ID. JSON fields are transcribed; IXP and switch endpoints below are inferred from the kit's numbering convention.", "",
             "## Seats", "",
             table(["AS", "Team", "Team ID", "Sector", "Slot", "Base IXPs", "Pass", "Our neighbor flag"],
                   [[s['as_id'], s['name'], s['team'], s['sector'], s['slot'],
                     f"{s['sector']}, {(s['sector']+1)%data['sectors']}",
                     "N" if s['slot'] < 2 else "S", "yes" if s['nb'] else "no"]
                    for s in sorted(data['seats'], key=lambda s: s['as_id'])]), "",
             "Pass assignment and base IXPs follow the handout/kit; `nb` is the saved page's neighbor flag. "
             "A neighboring or reachable AS is not automatically covered by an agreement.", "",
             "## Our signed or renewing agreements", "",
             "These rows describe our agreements only. Repeated counterpart rows and `n` are retained; "
             "do not count repeated contracts as extra physical ports. Price/cap/refund terms are absent from this map JSON.", "",
             table(["Peer AS", "Team", "Kind", "Our side", "Count n", "State", "Rounds", "Possible physical endpoints"],
                   [[seats[g['team']]['as_id'], seats[g['team']]['name'], g['kind'], g['side'],
                     g['n'], g['state'], g['rounds'], endpoint_text(endpoints(data, own['as_id'], seats[g['team']]['as_id']))]
                    for g in data['agreements']]), "",
             "## Pending offers — excluded from active links", "",
             table(["Offer ID", "Peer AS", "Team", "Kind", "Direction", "Our side", "Held"],
                   [[g['id'], seats[g['team']]['as_id'], seats[g['team']]['name'], g['kind'],
                     g['dir'], g['side'], g['held']] for g in data['offers']]), "",
             "Offer/held status is transcribed without treating it as a signature or acceptance.", "",
             "## Installed hardware shown on the map", "",
             table(["AS", "Team", "Item", "Since round", "Placement / physical effect"],
                   [[h['as_id'], by_as[h['as_id']]['name'], h['name'], h['since'], hardware_text(data, h)]
                    for h in data['hardware']]), "",
             "Map entries establish installed hardware as represented by this saved page, with its effective round. "
             "Auction cost is not included here; join the ledger's award rows by world, team and item. "
             "A missing hardware row does not prove the team owns no uninstalled inventory.", "",
             "## Limits for simulation and cost comparisons", "",
             "- The map exposes all seats and displayed hardware, but only our signed/renewing agreements and pending offers.",
             "- Cross-ring endpoints are known when `ixp` and `far` are present. Buffer upgrades omit the target switch; private-interconnect placements cannot be inferred from an auction win.",
             "- Unknown other-team agreements remain unknown, rather than absent or a full mesh.",
             "- Hardware purchases use credits; traffic and settlements use dollars. Keep the two cost columns separate.", ""]
    return "\n".join(lines)


def hardware_text(data, h):
    a, key = h['as_id'], h['key']
    if key.startswith("cross_ring."):
        sector = next(s['sector'] for s in data['seats'] if s['as_id'] == a)
        if h['ixp'] not in (sector, (sector+1) % data['sectors']):
            raise ValueError("cross-ring origin is not one of owner's towns")
        hub = 10*a + (1 if h['ixp'] == sector else 2)
        return f"IXP {h['ixp']} → {h['far']}; internal {hub}–{10*a+5}; far-switch IXP attachments require agreements"
    if key == "second_cable":
        return f"Crossing {10*a+1}–{10*a+2}: +100 real Mb/s; same pass failure"
    if key == "repair_crew":
        return "Eligible owned outages ×0.5 duration; no new link"
    if key == "upgrades.program_memory":
        return "+128 MiB for switch program; no new link"
    if key == "upgrades.buffer":
        return "+12,500 bytes per port on one switch; target switch missing"
    return "Placement not specified in map JSON"


def cite(r):
    # Ledger PDF rows cite page / row in the copy they were read from (34- or 35-page).
    return f"{r['pdf_page']} / {r['source_row']} ({r['pdf_copy_pages']}-pg copy)"


def transit_label(row):
    """Never infer payer roles from ledger display order."""
    if row.get('kind', row.get('template')) != 'transit':
        return '—'
    if row.get('transit_direction') == 'party_a_buys_from_party_b':
        return f"{row['party_a']} → {row['party_b']}"
    if row.get('transit_direction') == 'party_b_buys_from_party_a':
        return f"{row['party_b']} → {row['party_a']}"
    return 'Unresolved'


def cancellations_for(row, ledger):
    """Pair-level evidence cannot identify one of several parallel contracts."""
    pair = {row['party_a'], row['party_b']}
    return [event for event in ledger.get('events', [])
            if event['event_kind'] == 'cancelled' and event['world'] == row['world']
            and {event['party_a'], event['party_b']} == pair]


def merged_links(maps, ledger):
    result = []
    for w, data in sorted(maps.items()):
        seats = {s['team']: s for s in data['seats']}
        names = {s['name']: s for s in data['seats']}
        own = seats[data['me']]
        for i, g in enumerate(data['agreements']):
            other = seats[g['team']]
            result.append(dict(world=w, party_a_as=own['as_id'], party_b_as=other['as_id'],
                               party_a=own['name'], party_b=other['name'], kind=g['kind'],
                               own_side=g['side'], count=g['n'], state=g['state'], rounds=g['rounds'],
                               source=data['source']['path'], source_row=i, terms=None,
                               endpoints=endpoints(data, own['as_id'], other['as_id'])))
        for event in ledger.get('events', []):
            if event['world'] != w or event['event_kind'] != 'signed':
                continue
            a, b = names[event['party_a']]['as_id'], names[event['party_b']]['as_id']
            result.append(dict(world=w, party_a_as=a, party_b_as=b,
                               party_a=event['party_a'], party_b=event['party_b'], kind=event['template'],
                               round_start=event['round_start'], round_end=event['round_end'],
                               source=ledger['source'], pdf_page=event['page'], source_row=event['row'],
                               pdf_copy_pages=event.get('pdf_copy_pages', ledger['source']['pages']),
                               terms=event['terms'], max_dollars=event['max_dollars'],
                               transit_direction=event.get('transit_direction'),
                               transit_direction_source=event.get('transit_direction_source'),
                               endpoints=endpoints(data, a, b)))
    for row in result:
        if 'pdf_page' in row:
            cancellations = cancellations_for(row, ledger)
            if cancellations:
                row['activity_uncertain'] = True
                row['cancellation_evidence'] = cancellations
    return result


def links_markdown(data, links):
    world = data['world']
    subset = [r for r in links if r['world'] == world]
    seats = {s['team']: s for s in data['seats']}
    by_as = {s['as_id']: s for s in data['seats']}
    own = seats[data['me']]['as_id']
    pairs = {tuple(sorted((r['party_a_as'], r['party_b_as']))) for r in subset}
    lines = [f'# World {world} — network links', '',
             f'[Seat map](world-{world}.md) · [All worlds](round2-links.md) · [Cost comparisons](cost-comparisons.md)', '',
             f'Source: [saved HTML](<../../{data["source"]["path"]}>), plus the '
             '[ledger transcription](../round-1-ledger-links.md). This is a Round 2 preparation snapshot. '
             f'There are **{len(pairs)} known AS pairs** in {len(subset)} agreement evidence rows. '
             'Duplicate evidence and parallel contracts are retained; these are not counts of physical cables. '
             'Other teams’ unobserved agreements remain unknown.', '',
             '## Our agreement links from the HTML', '',
             table(['AS pair', 'Teams', 'Kind', 'Our side', 'Count n', 'State', 'Rounds', 'Inferred IXP endpoints'],
                   [[f"{own} ↔ {seats[g['team']]['as_id']}",
                     f"{seats[data['me']]['name']} ↔ {seats[g['team']]['name']}",
                     g['kind'], g['side'], g['n'], g['state'], g['rounds'],
                     endpoint_text(endpoints(data, own, seats[g['team']]['as_id']))]
                    for g in data['agreements']]), '',
             'The HTML does not include prices, caps, or refunds for these rows. '
             'Same-sector agreements can have endpoints at both IXPs; an endpoint pair is not a verified port number.', '',
             '## Additional signed-link evidence from the ledger', '',
             'Ledger party order does not identify the customer/provider. Known buyer → seller roles are shown only when independently evidenced by our saved map agreement; others remain unresolved.', '',
             'Signed rows are historical evidence, not a complete active-agreement list. '
             'An unidentified cancellation may concern one shown or an older unlisted agreement. '
             'It is flagged on every potentially affected parallel contract; it does not prove all were cancelled.', '',
             table(['AS pair', 'Teams', 'Template', 'Transit buyer → seller', 'Rounds', 'Terms', 'Cap $/round', 'Status caveat', 'PDF page / row', 'Inferred IXP endpoints'],
                   [[f"{r['party_a_as']} ↔ {r['party_b_as']}", f"{r['party_a']} ↔ {r['party_b']}",
                     r['kind'], transit_label(r), f"{r['round_start']}–{r['round_end']}",
                     json.dumps(r['terms'], sort_keys=True), r['max_dollars'],
                     'Cancellation ambiguous; see ledger' if r.get('activity_uncertain') else 'Signed evidence',
                     cite(r), endpoint_text(r['endpoints'])]
                    for r in subset if 'pdf_page' in r]), '',
             '## Pending offer links — not signed connections', '',
             table(['Offer ID', 'AS pair', 'Other team', 'Kind', 'Direction', 'Our side', 'Held'],
                   [[g['id'], f"{own} ↔ {seats[g['team']]['as_id']}", seats[g['team']]['name'],
                     g['kind'], g['dir'], g['side'], g['held']] for g in data['offers']]), '',
             '## Installed cross-ring links', '',
             'These are owned physical extensions to a far IXP. They require agreements to exchange traffic with teams there. '
             'The faint background diameters in the saved map drawing are not evidence of installed links.', '']
    crossring = [h for h in data['hardware'] if h['key'].startswith('cross_ring.')]
    lines += [table(['Owner AS', 'Team', 'Hardware', 'Since round', 'Endpoints'],
                    [[h['as_id'], by_as[h['as_id']]['name'], h['name'], h['since'], hardware_text(data, h)]
                     for h in crossring]) if crossring else 'No installed cross-ring links are listed in this snapshot.', '',
              '## Physical IXP attachments', '',
              'Base attachments and switch IDs are inferred from the kit topology; cross-ring IXP placements come from the HTML. '
              'Sharing an IXP indicates a possible connection, not an active agreement. Every AS also has a Tier-1 link at each base hub under R4; '
              'those links are not peer agreements.', '',
              table(['AS', 'Team', 'IXP', 'Switch', 'Attachment'],
                    [[a, by_as[a]['name'], r['ixp'], r['switch'], r['via']]
                     for a, rows in sorted(attachments(data).items()) for r in rows]), '',
              'Missing: the complete other-team agreement graph, actual port IDs, route announcements, '
              'unlisted installation placements, and some ledger transit contracts’ payer roles. '
              'These files do not reconstruct the earlier Round 1 cutoff.', '']
    return '\n'.join(lines)


def cost_markdown(maps, ledger, input_dir):
    rows = []
    transits = [e for e in ledger.get('events', []) if e['template'] == 'transit']
    for event in transits:
        terms = event['terms']
        cap = event['max_dollars']
        price = terms['price']
        charge = lambda mb, refund: max(-cap, min(cap, price*mb-refund))
        rows.append([event['world'], f"{event['party_a']} ↔ {event['party_b']}",
                     transit_label(event),
                     f"${price:.2f}", f"${cap}",
                     f"${charge(100, 0):.2f}", f"${charge(500, 0):.2f}",
                     f"${charge(1000, 0):.2f}",
                     f"${charge(500, terms.get('refund', 0)):.2f}" if 'refund' in terms else 'No refund',
                     'Cancellation ambiguous' if cancellations_for(event, ledger) else 'Signed evidence',
                     cite(dict(pdf_page=event['page'], source_row=event['row'], pdf_copy_pages=event.get('pdf_copy_pages', ledger['source']['pages']))).replace(' / ', ':')])
    lines = ['# Link cost comparison reference', '',
             'Sources: [full ledger transcription](../round-1-ledger-links.md), '
             '[seat index](seat-index.md), saved world-map JSON, and the locally supplied W4 meter file when present. '
             'All sample charges are calculations, not observed payments.', '',
             '## Recorded Round 2 transit terms', '',
             'M is metered megabits in both directions combined. '
             f'The payer/customer is unresolved for {sum(transit_label(e) == "Unresolved" for e in transits)} of these {len(transits)} PDF rows. '
             'Known buyer → seller roles come from our saved map agreement, not PDF party order. '
             'Normal columns assume no refund; the refund column assumes the stated minimum delivery fraction is missed. '
             'Apply the refund before the symmetric signed cap. Prices are dollars, not hardware credits. '
             'A cancellation with no contract identifier may concern one shown or an older unlisted agreement; these calculations do not establish that a contract remains active.', '',
             table(['World', 'Parties', 'Buyer → seller', '$/Mb', 'Cap/round', '100 Mb', '500 Mb', '1000 Mb', '500 Mb + refund triggered', 'Status caveat', 'PDF page'], rows), '',
             'Refund triggers: W3 123455/Rapid Otters below q=0.70; W2 Packet Lanterns/123455 below q=0.60; W2 JalebiStreet/123455 below q=0.70 (refund $10). '
             'Equality does not trigger a refund, and M=0 does not trigger the supplied template refund. '
             'Every listed peering row has cap $0. Do not assign those zero-price terms to an older, different agreement.', '',
             '## Hardware acquisition costs', '',
             'Credits cannot be pooled across worlds or converted into score dollars. Award prices are sunk acquisition costs; '
             'compare simulated changes in delivery/utility separately.', '']
    awards = ledger.get('hardware_awards', [])
    items = sorted({a['item'] for a in awards})
    costs = []
    for item in items:
        row = [item]
        for world in range(1, 5):
            values = [a['cost_credits'] for a in awards if a['item'] == item and a['world'] == world]
            row.append(', '.join(map(str, sorted(values))) + ' cr' if values else 'Not in PDF')
        costs.append(row)
    lines += [table(['Item', 'W1 winning unit prices', 'W2', 'W3', 'W4'], costs), '',
              'The PDF contains no cross-ring award prices. The maps show '
              f"{sum(h['key'].startswith('cross_ring.') for d in maps.values() for h in d['hardware'])} installed cross-ring links. "
              'An award is not an installation; see the ledger transcription for the owner-by-owner join.', '']
    meter = input_dir / 'readings-w4-r1.csv'
    statement = input_dir / 'statement-w4-r1.json'
    if meter.exists() and statement.exists():
        totals = defaultdict(lambda: defaultdict(int))
        with meter.open(newline='') as stream:
            for row in csv.DictReader(stream):
                a, b = int(row['from']), int(row['to'])
                if 13 not in (a, b):
                    raise ValueError('W4 meter includes a link not involving our AS13')
                if sum(int(row[k]) for k in ('on_time', 'late', 'lost')) != int(row['bytes']):
                    raise ValueError('W4 meter outcome bytes do not reconcile')
                peer = b if a == 13 else a
                for key in ('bytes', 'on_time', 'late', 'lost'):
                    totals[peer][key] += int(row[key])
        st = json.loads(statement.read_text())
        names = {s['as_id']: s['name'] for s in maps[4]['seats']}
        names[100] = 'Tier-1'
        lines += ['## Observed W4 Round 1 border costs', '',
                  'From `runs/a4-r1/readings-w4-r1.csv` and `statement-w4-r1.json`. '
                  'Meter bytes are real-rate bytes (no additional ×10 scaling); totals below sum both directions and both five-second epochs. '
                  'The on-time percentage covers all metered classes together, not one class or home revenue.', '',
                  table(['Neighbor AS', 'Team', 'Metered Mb', 'On-time bytes', 'Net settlement received $'],
                        [[peer, names[peer], f"{v['bytes']*8/1e6:.2f}",
                          f"{100*v['on_time']/v['bytes']:.2f}%",
                          'Tier-1 billed separately' if peer == 100 else
                          f"{st['paid_by'].get(str(peer), 0)-st['paid_to'].get(str(peer), 0):.2f}"]
                         for peer, v in sorted(totals.items())]), '']
        mb = totals[19]['bytes']*8/1e6
        received = st['paid_by']['19']
        lines += [f"AS19 (123455) is our confirmed transit customer: **{mb:.2f} metered Mb**, "
                  f"**${received:.2f} received**, hence **${received/mb:.2f}/Mb observed effective rate**. "
                  'This is consistent with a plain $0.50/Mb contract, but does not recover its cap, refunds, or other terms. '
                  'Use `--transit-price 0.5` only as that explicitly stated scenario assumption.', '',
                  f"The statement bills **{st['tier1_mb']:.5f} Tier-1 Mb** and **${st['tier1_fee']:.5f}**. "
                  f"The customer meter totals **{totals[100]['bytes']*8/1e6:.2f} Mb**. "
                  'These differ; the customer meter must not replace the statement’s bill. Control traffic and measurement timing/semantics need separate reconciliation.', '',
                  f"Meter SHA-256: `{hashlib.sha256(meter.read_bytes()).hexdigest()}`.", '']
    return '\n'.join(lines)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--input', type=Path, default=ROOT / 'runs/a4-r1')
    p.add_argument('--out', type=Path, default=ROOT / 'obsolete/a4-notes/worlds')
    p.add_argument('--ledger', type=Path, default=ROOT / 'tools/a4_round1/ledger_links.json')
    p.add_argument('--snapshot', type=Path, action='append',
                   help='Explicit saved HTML to use; repeat once per world when local copies conflict')
    args = p.parse_args()
    generated_at = datetime.now(CENTRAL).isoformat(timespec='seconds')
    maps = select_maps(args.snapshot if args.snapshot is not None else args.input.glob('*.html'))
    args.out.mkdir(parents=True, exist_ok=True)
    for w, data in sorted(maps.items()):
        write_snapshot_markdown(args.out / f'world-{w}.md', world_markdown(data), {w: data}, generated_at)
    teams = {s['team']: s['name'] for d in maps.values() for s in d['seats']}
    positions = {(w, s['team']): s['as_id'] for w, d in maps.items() for s in d['seats']}
    index = ['# Team seats across all four worlds', '',
             'Converted from the four locally saved Worlds HTML snapshots. All 128 seat assignments are included; no website access or JavaScript execution.', '',
             table(['Team ID', 'Team', 'W1 AS', 'W2 AS', 'W3 AS', 'W4 AS'],
                   [[t, n] + [positions[w, t] for w in range(1, 5)] for t, n in sorted(teams.items())]), '',
             'Detailed snapshots: [W1](world-1.md), [W2](world-2.md), [W3](world-3.md), [W4](world-4.md).', '',
             'Network links: [W1](world-1-links.md), [W2](world-2-links.md), [W3](world-3-links.md), [W4](world-4-links.md).', '',
             'Reproduce: `python3 tools/a4_round1/world_snapshots.py`. The machine-readable `snapshots.json` preserves map fields; '
             '`round2-links.json` joins our agreement rows and the visible ledger rows to inferred physical endpoints. '
             'It retains duplicate evidence rows, excludes pending offers, and does not claim a complete global agreement graph.', '']
    write_snapshot_markdown(args.out / 'seat-index.md', '\n'.join(index), maps, generated_at)
    (args.out / 'snapshots.json').write_text(json.dumps(maps, indent=2, ensure_ascii=False)+'\n')
    ledger = json.loads(args.ledger.read_text()) if args.ledger.exists() else {}
    links = merged_links(maps, ledger)
    (args.out / 'round2-links.json').write_text(json.dumps(dict(
        generated_at=generated_at,
        map_sources=[d['source'] for d in maps.values()],
        freshness='Saved observations only; later hardware placements and agreement updates are not included',
        evidence_rows=links, complete_global_graph=False,
        cancellation_events=[e for e in ledger.get('events', []) if e['event_kind'] == 'cancelled'],
        activity_caveat='Signed ledger rows are historical evidence. An unidentified cancellation may concern one shown or an older unlisted agreement; all potentially affected parallel contracts are flagged without asserting all were cancelled.',
        physical_endpoints='Inferred from kit numbering and saved installed hardware; not port numbers',
        unknown_transit_direction='Do not guess customer/provider from ledger display order',
    ), indent=2, ensure_ascii=False)+'\n')
    graph_lines = ['# Known Round 2 agreement links and physical endpoints', '',
                   'This joins the saved map’s own agreements with the visible PDF’s signed agreements. '
                   'It is a partial graph: older other-team agreements are missing. Parallel contracts and duplicate evidence rows are retained. '
                   'Endpoints are inferred switch IDs at a shared IXP, not verified port numbers. Pending offers are excluded. '
                   'Signed ledger rows are historical evidence: an unidentified cancellation may concern one shown or an older unlisted agreement. Each potentially affected parallel contract is flagged without claiming all were cancelled.', '']
    for w in range(1, 5):
        subset = [r for r in links if r['world'] == w]
        pairs = {tuple(sorted((r['party_a_as'], r['party_b_as']))) for r in subset}
        write_snapshot_markdown(args.out / f'world-{w}-links.md', links_markdown(maps[w], links), {w: maps[w]}, generated_at)
        graph_lines += [f'## World {w}: {len(pairs)} known AS pairs', '',
                        f'[World {w} full link conversion](world-{w}-links.md): roles, round status, terms, pending offers, cross-ring links, and IXP attachments.', '',
                        table(['AS pair', 'Teams', 'Relationship/template', 'Source', 'Physical possibilities'],
                              [[f"{r['party_a_as']} ↔ {r['party_b_as']}", f"{r['party_a']} ↔ {r['party_b']}",
                                r['kind'], (f"PDF {cite(r)}" + ('; cancellation ambiguous' if r.get('activity_uncertain') else '')) if 'pdf_page' in r else 'Own map agreement',
                                endpoint_text(r['endpoints'])] for r in subset]), '']
    write_snapshot_markdown(args.out / 'round2-links.md', '\n'.join(graph_lines), maps, generated_at)
    write_snapshot_markdown(args.out / 'cost-comparisons.md', cost_markdown(maps, ledger, args.input), maps, generated_at)
    print(f'Wrote four world Markdown files, seat-index.md and JSONs: {args.out}')
    print(f'128 seats; {len(links)} agreement evidence rows; '
          f'{sum(not r["endpoints"] for r in links)} rows without a known physical connection')


if __name__ == '__main__':
    main()
