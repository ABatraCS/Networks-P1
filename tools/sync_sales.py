#!/usr/bin/env python3
"""Last-minute sync: which of our sell files are signed for the next round.

Reads the game once through the course's read-only API
(`python3 harness/tools/na4.py state`; the key comes from NA4_KEY or .env and
na4.py handles it), or a saved copy with --state. It never acts on the website
and never polls: one read per run. Then it rewrites, in this checkout:

- examples/a4_switch/cache_access.txt: each partner line's last word becomes
  `allow` if that team holds a signed cache-access file or a signed transit
  sell file (near, full or plain) with us in that world, or buys cache
  access through a verified rider on a transit buy, `block` otherwise.
  Nothing else in the file changes; no line is added or removed.
- examples/a4_switch/signed.txt: the block between `# BEGIN sync_sales` and
  `# END sync_sales` (appended if missing) gets one line per signed transit
  sell file, plus `shared-seat-ok` lines for World 3/4 seats that are safe.
  Hand-written lines outside the block are never touched.
- examples/a4_switch/src/refund_buys.generated.rs: the runtime policy's
  refund-buy table for the same round and snapshot.

    python3 tools/sync_sales.py                    # one read through na4.py
    python3 tools/sync_sales.py --state FILE.json  # a saved `na4.py state`
    python3 tools/sync_sales.py --dry-run          # print, write nothing

What counts as signed for round n (the state's next_round):
- status "signed" and every party signed: true;
- in_force null (it starts at the next cutoff), or first <= n <= last, or
  last == n - 1 with no renewal_declined_by (every file renews for its term
  unless a side declines, R19). A file whose renewal was declined still runs
  to the end of its term. The same rule as tools/sell_list.py.

A state file is one of our sell files when its sha256 is in
submission/sell/SHA256SUMS, or else when its uploaded file name (without
.wasm) is a sell-file name; either way its world and counterparty must match
the README row. Sell files come from submission/sell/ of the checkout this
script sits in (README.md and SHA256SUMS).
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

if __package__:
    from .refund_buys import render as render_refund_buys, verified_terms
else:
    from refund_buys import render as render_refund_buys, verified_terms

ROOT = Path(__file__).resolve().parents[1]
US = 'JalebiStreet'
BEGIN = '# BEGIN sync_sales'
END = '# END sync_sales'
TRANSIT = ('near', 'full', 'transit')
# Unmatched signed files with these names get a warning (a sell file we failed to match).
# Plain `_transit` names are old uploads; one we sell is caught by its link instead.
SELL_NAME = re.compile(r'^w[1-4]_.+_(near_transit|full_transit|cache_access)$', re.I)
CACHE_LINE = re.compile(r'^(?P<head>\s*w(?P<w>[1-4])\s+(?P<team>\S.*?)\s+)(?P<word>allow|block)(?P<tail>\s*(#.*)?)$')


class Abort(Exception):
    """Stop before writing anything."""


# ------------------------------------------------------------------ inputs

def read_state(root, path):
    """The state JSON: from `path`, or from one `na4.py state` read. Any failure is an Abort."""
    try:
        if path:
            text = Path(path).read_text()
        else:
            r = subprocess.run([sys.executable, str(root / 'harness/tools/na4.py'), 'state'], cwd=root,
                               capture_output=True, text=True, timeout=120)
            if r.returncode != 0:
                raise Abort(f'na4.py state failed (exit {r.returncode}): {r.stderr.strip()[-500:]}')
            text = r.stdout
        state = json.loads(text)
    except (OSError, subprocess.SubprocessError, ValueError) as e:
        raise Abort(f'could not read the state ({type(e).__name__}: {e})') from e
    if not isinstance(state, dict):
        raise Abort('the state is not a JSON object')
    return state


def micros(cell):
    """'$0.85/Mb' -> 850000, else None."""
    m = re.fullmatch(r'\$(\d+)(?:\.(\d{1,6}))?/Mb', (cell or '').strip())
    if not m:
        return None
    return int(m.group(1)) * 1_000_000 + int((m.group(2) or '').ljust(6, '0'))


def category(name, kind):
    if kind == 'transit' and name.endswith('_transit'):
        return 'near' if name.endswith('_near_transit') else 'full' if name.endswith('_full_transit') else 'transit'
    if name.endswith('_cache_access'):
        return 'cache'
    if kind == 'peer' or name.endswith('_peer'):
        return 'peer'
    return 'other'


def sell_files(root):
    """README rows by name, and SHA256SUMS sha -> name."""
    sell = root / 'submission/sell'
    rows = {}
    for line in (sell / 'README.md').read_text().splitlines():
        cells = [c.strip() for c in line.strip().strip('|').split('|')]
        if len(cells) < 9 or not cells[0].isdigit() or not cells[2].isdigit():
            continue
        m = re.fullmatch(r'`?w[1-4]/(\S+)\.wasm`?', cells[4])
        if not m:
            continue
        name = m.group(1)
        rows[name] = dict(name=name, world=int(cells[0]), team=cells[1], as_id=int(cells[2]), kind=cells[5],
                          price=cells[6], cat=category(name, cells[5]))
    if not rows:
        raise Abort(f'{sell / "README.md"} has no file table')
    sums = {}
    sums_path = sell / 'SHA256SUMS'
    if sums_path.is_file():
        for line in sums_path.read_text().splitlines():
            parts = line.split()
            if len(parts) == 2:
                sums[parts[0].lower()] = Path(parts[1].lstrip('*')).name.removesuffix('.wasm')
    return rows, sums


# ------------------------------------------------------------------ state

def counterpart(f):
    others = {p.get('team') for p in f.get('parties') or []} - {US}
    return others.pop() if len(others) == 1 else None


def covers(f, n):
    """(covers round n?, why)."""
    term = f.get('in_force')
    if not term:
        return True, 'starts at the next cutoff'
    first, last = term
    declined = f.get('renewal_declined_by')
    if first <= n <= last:
        return True, f'in term {first}-{last}'
    if first > n:
        return False, f'starts in round {first}'
    if last == n - 1 and not declined:
        return True, f'ran {first}-{last}, renews'
    return False, f'ended after round {last}' + (f', renewal declined by {declined}' if declined else '')


def signed_for(f, n):
    parties = f.get('parties') or []
    return (f.get('status') == 'signed' and bool(parties) and all(p.get('signed') for p in parties)
            and covers(f, n)[0])


def match(f, rows, sums):
    """(README row, 'sha256' | 'name') or (None, None)."""
    sha = (f.get('sha256') or '').lower()
    if sha and sums.get(sha) in rows:
        return rows[sums[sha]], 'sha256'
    stem = Path(f.get('file') or '').name
    stem = re.sub(r'\.wasm$', '', stem, flags=re.I).strip().lower()
    by_lower = {k.lower(): v for k, v in rows.items()}
    if stem in by_lower:
        return by_lower[stem], 'name'
    return None, None


def term_price(f):
    for t in f.get('terms') or []:
        if len(t) >= 4 and t[0] == 'price' and isinstance(t[3], int):
            return t[3]
    return None


def we_sell_transit(f):
    alias = dict(zip(f.get('parties_as_written') or [], [p.get('team') for p in f.get('parties') or []]))
    return any(len(link) >= 3 and alias.get(link[1], link[1]) == US and link[2] == 'transit'
               for link in f.get('links') or [])


def any_agreement(state, world, team, n):
    """Ids of signed files or old-form agreements with `team` in `world` that cover round n."""
    ids = [f'#{f["id"]}' for f in state.get('agreement_files') or []
           if f.get('world') == world and signed_for(f, n)
           and {US, team} <= {p.get('team') for p in f.get('parties') or []}]
    for a in state.get('agreements') or []:
        rounds = a.get('rounds') or [0, 0]
        if a.get('world') == world and {a.get('a'), a.get('b')} == {US, team} and rounds[0] <= n <= rounds[1]:
            ids.append(f'old-form #{a.get("id")}')
    return ids


# ------------------------------------------------------------------ signed.txt

def split_block(text):
    """(lines before, lines after) the generated block; the block's own lines are dropped."""
    lines = text.splitlines()
    begins = [i for i, l in enumerate(lines) if l.strip().startswith(BEGIN)]
    ends = [i for i, l in enumerate(lines) if l.strip().startswith(END)]
    if not begins and not ends:
        return lines, []
    if len(begins) != 1 or len(ends) != 1 or ends[0] < begins[0]:
        raise Abort('signed.txt: the sync_sales block markers are broken (need one BEGIN line, then one END line); '
                    'fix them by hand')
    return lines[:begins[0]], lines[ends[0] + 1:]


def hand_entries(lines, rows):
    """Hand-written buyers {(world, as): text} and shared-seat-ok names."""
    buyers, ok = {}, set()
    for raw in lines:
        words = raw.split('#')[0].split()
        if words[:1] == ['shared-seat-ok'] and len(words) == 2:
            ok.add(words[1])
        elif len(words) == 4 and words[0] == 'transit':
            m = re.fullmatch(r'w([1-4])', words[1]), re.fullmatch(r'AS(\d+)', words[2])
            if all(m):
                buyers[(int(m[0].group(1)), int(m[1].group(1)))] = (raw.split('#')[0].strip(), micros(words[3]),
                                                                     f'w{m[0].group(1)}:AS{m[1].group(1)}')
        elif len(words) == 1 and words[0] in rows:
            r = rows[words[0]]
            buyers[(r['world'], r['as_id'])] = (words[0], micros(r['price']), words[0])
    return buyers, ok


# ------------------------------------------------------------------ main

def sync(root, state, out):
    """Compute everything, then return {path: new text} and the report lines."""
    warn = []
    if state.get('team') != US:
        raise Abort(f'state is for team {state.get("team")!r}, not {US}')
    files = state.get('agreement_files')
    if not files:
        raise Abort('state has no agreement_files: refusing to block everyone on an empty read')
    try:
        n = int(state['next_round']['n'])
    except (KeyError, TypeError, ValueError):
        raise Abort('state has no usable next_round.n: refusing to guess the round')
    rows, sums = sell_files(root)
    maps = {int(w): {m['as_id']: m['team'] for m in v.get('map') or []} for w, v in (state.get('worlds') or {}).items()}

    out.append(f'sync_sales: state as_of {state.get("as_of")}, next round {n} '
               f'(cutoff {state["next_round"].get("cutoff")}). Check every line on the website before uploading.')

    spath = root / 'examples/a4_switch/signed.txt'
    stext = spath.read_text()
    before, after = split_block(stext)
    hand, hand_ok = hand_entries(before + after, rows)

    # Signed sell files, by (world, team).
    held = {}      # (world, team) -> [(cat, row, file)]
    paying = {}    # (world, team) -> ['#id transit ...']: transit we sell that is not a sell file
    for a in state.get('agreements') or []:   # old form: a buys from b; never renews
        rounds = a.get('rounds') or [0, 0]
        if (a.get('kind') == 'transit' and a.get('b') == US and not a.get('declined')
                and rounds[0] <= n <= rounds[1]):
            paying.setdefault((a.get('world'), a.get('a')), []).append(f'old-form #{a.get("id")} transit')
    signed_rows = []
    ignored = []
    for f in files:
        if US not in {p.get('team') for p in f.get('parties') or []}:
            continue
        status = f.get('status')
        unsigned = [p.get('team') for p in f.get('parties') or [] if not p.get('signed')]
        if status == 'open' and US not in unsigned:
            warn.append(f'open offer of ours, unsigned by {", ".join(unsigned)}: #{f["id"]} W{f.get("world")} '
                        f'{f.get("file")}: withdraw it by hand on the website if we no longer want it')
        if not signed_for(f, n):
            continue
        row, how = match(f, rows, sums)
        team = counterpart(f)
        if row and (row['world'] != f.get('world') or row['team'] != team):
            warn.append(f'#{f["id"]} {f.get("file")} looks like sell file {row["name"]} ({how}) but is W{f.get("world")} '
                        f'with {team}, not W{row["world"]} {row["team"]}: ignored')
            row = None
        if not row:
            stem = re.sub(r'\.wasm$', '', Path(f.get('file') or '').name, flags=re.I)
            buy_terms = verified_terms(f, root)
            if buy_terms and buy_terms.get('cache_price', 0) > 0 and buy_terms.get('cache_mb', 0) > 0:
                paying.setdefault((f['world'], team), []).append(f'#{f["id"]} cache access in transit buy')
            elif we_sell_transit(f):
                paying.setdefault((f.get('world'), team), []).append(f'#{f["id"]} transit (not a sell file)')
                as_id = next((a for a, t in maps.get(f.get('world'), {}).items() if t == team), None)
                p = term_price(f)
                if (f.get('world'), as_id) in hand:
                    out.append(f'Signed transit we sell, not a sell file: #{f["id"]} W{f.get("world")} {team} '
                               f'(AS{as_id}): covered by the hand-written line {hand[(f.get("world"), as_id)][0]!r}')
                    continue
                warn.append(f'signed transit we sell, not a sell file: #{f["id"]} W{f.get("world")} {team} (AS{as_id}) '
                            f'{f.get("file")}: not listed in signed.txt; if it should be, a hand-written line such as '
                            f'`transit w{f.get("world")} AS{as_id} ${(p or 0) / 1e6:.2f}/Mb` (in W3/W4 the shared-seat rule applies)')
            elif SELL_NAME.match(stem):
                warn.append(f'signed file #{f["id"]} W{f.get("world")} {f.get("file")} looks like a sell file but '
                            f'matches none in submission/sell (README/SHA256SUMS): check it by hand')
            else:
                ignored.append(f'#{f["id"]}')
            continue
        if row['cat'] in ('peer', 'other'):
            continue
        if how == 'name':
            warn.append(f'#{f["id"]} {f.get("file")} matched {row["name"]} by name only: its sha256 is not in '
                        f'SHA256SUMS (a different build was uploaded); check its price on the website')
        signed_rows.append((f, row, how))
        held.setdefault((row['world'], row['team']), []).append((row['cat'], row, f))
    if ignored:
        out.append(f'Other signed files ignored (peer, backup, joint bid, buys): {" ".join(ignored)}')

    out.append(f'Signed sell files for round {n} ({len(signed_rows)}):')
    for f, row, how in sorted(signed_rows, key=lambda x: (x[1]['world'], x[1]['name'])):
        out.append(f'  W{row["world"]} #{f["id"]:<5} {row["name"]:<40} {row["team"]} AS{row["as_id"]}, '
                   f'{row["price"]}, {covers(f, n)[1]}, by {how}')
    if not signed_rows:
        out.append('  (none)')

    for (w, team), items in sorted(held.items()):
        cats = {c for c, _, _ in items}
        ids = ' '.join(f'#{f["id"]} {r["name"]}' for _, r, f in items)
        if 'cache' in cats and cats & set(TRANSIT):
            warn.append(f'W{w} {team} signed transit AND cache access ({ids}): it pays twice for the cache; '
                        f'a person should cancel one (both sign a cancellation)')
        if sum(c in TRANSIT for c, _, _ in items) > 1:
            warn.append(f'W{w} {team} signed more than one transit file ({ids}): both bill the same bytes; '
                        f'a person should cancel one. signed.txt lists the highest price only')

    # cache_access.txt
    cpath = root / 'examples/a4_switch/cache_access.txt'
    ctext = cpath.read_text()
    new_lines, report = [], []
    for raw in ctext.splitlines():
        m = CACHE_LINE.match(raw)
        if not m:
            if raw.split('#')[0].strip():
                warn.append(f'cache_access.txt line not understood, left alone: {raw.strip()!r}')
            new_lines.append(raw)
            continue
        w, team, word = int(m['w']), m['team'], m['word']
        if maps and team not in maps.get(w, {}).values():
            warn.append(f'cache_access.txt: W{w} {team!r} is not a team in World {w} of the state (typo?)')
        why = [f'#{f["id"]} {c}' for c, _, f in held.get((w, team), []) if c == 'cache' or c in TRANSIT]
        why += paying.get((w, team), [])   # anyone paying us for transit keeps the cache (transit bundles it)
        want = 'allow' if why else 'block'
        reason = ', '.join(why) if why else 'no signed cache-access or transit file'
        mark = f'{word} -> {want}' if want != word else f'{want} (unchanged)'
        report.append(f'  W{w} {team:<16} {mark:<18} {reason}')
        new_lines.append(m['head'] + want + m['tail'])
    new_ctext = '\n'.join(new_lines) + ('\n' if ctext.endswith('\n') else '')
    out.append('cache_access.txt:')
    out.extend(report or ['  (no partner lines)'])

    # signed.txt
    chosen = {}    # (world, as) -> (entry name, price micros, line, row, file)
    for (w, team), items in sorted(held.items()):
        transit = [(micros(r['price']) or 0, r['name'], r, f) for c, r, f in items if c in TRANSIT]
        if not transit:
            continue
        price, name, row, f = max(transit, key=lambda t: (t[0], t[1]))
        key = (w, row['as_id'])
        if key in hand:
            warn.append(f'W{w} {team}: {name} (#{f["id"]}) is signed but signed.txt already has the hand-written line '
                        f'{hand[key][0]!r} for that buyer: left out of the block (two lines fail the build). '
                        f'Remove the hand line and rerun if the sell file should replace it')
            continue
        if not (root / f'submission/sell/w{w}/{name}.rs').is_file():
            warn.append(f'W{w} {team}: submission/sell/w{w}/{name}.rs is missing, so the build would fail: left out')
            continue
        signed_p = term_price(f)
        if signed_p is not None and signed_p != price:
            warn.append(f'W{w} {team}: #{f["id"]} was signed at ${signed_p / 1e6:.2f}/Mb but the README says '
                        f'{row["price"]}: listed at the signed price')
            entry = f'w{w}:AS{row["as_id"]}'
            line = f'transit w{w} AS{row["as_id"]} ${signed_p / 1e6:.2f}/Mb'
            price = signed_p
        else:
            entry, line = name, name
        chosen[key] = (entry, price, f'{line:<44}# #{f["id"]} {team} AS{row["as_id"]}, {row["price"]}', row, f)

    listed = {k: (v[2], v[1]) for k, v in hand.items()}   # (w, as) -> (entry, price)
    listed.update({k: (v[0], v[1]) for k, v in chosen.items()})
    ok_lines = []
    for (w, as_id), (entry, price, _, row, f) in sorted(chosen.items()):
        if w not in (3, 4):
            continue
        other = 7 - w
        other_team = maps.get(other, {}).get(as_id)
        if other_team in (None, US):
            continue
        if (other, as_id) in listed:
            if listed[(other, as_id)][1] != price:
                # One policy row serves both worlds: two prices fail the build. Leave this one out.
                del chosen[(w, as_id)]
                listed.pop((w, as_id), None)
                warn.append(f'!!! SHARED SEAT: {entry} (W{w} {row["team"]}, #{f["id"]}) and W{other} '
                            f'{listed[(other, as_id)][0]} share seat (AS13, AS{as_id}) at different prices, which '
                            f'fails the build: {entry} is left OUT of signed.txt (the other line is checked on its '
                            f'own). A person may instead list both at one price by hand')
            continue
        if entry in hand_ok:
            continue
        deals = any_agreement(state, other, other_team, n)
        if not deals:
            ok_lines.append(f'shared-seat-ok {entry:<29}# W{other} AS{as_id} is {other_team}: '
                            f'no signed agreement with us for round {n}')
            out.append(f'Shared seat: added shared-seat-ok {entry} (W{other} AS{as_id} {other_team} has no '
                       f'agreement with us).')
        else:
            del chosen[(w, as_id)]
            listed.pop((w, as_id), None)
            warn.append(f'!!! SHARED SEAT: {entry} (W{w} {row["team"]}, #{f["id"]}) would also make W{other} AS{as_id} '
                        f'{other_team} a paying customer, and we hold {", ".join(deals)} with {other_team} there. '
                        f'Left OUT of signed.txt so the build passes ({row["team"]} still pays and keeps its '
                        f'cache_access.txt word, but gets no customer routes). To list it anyway (giving {other_team} our routes '
                        f'unpaid), add the line `shared-seat-ok {entry}` by hand outside the block and rerun')
    listed_names = {v[2] for v in hand.values()} | {v[0] for v in chosen.values()}
    for name in sorted(hand_ok - listed_names):
        warn.append(f'signed.txt has a hand-written `shared-seat-ok {name}` but {name} is not listed: the build '
                    f'fails until that line is removed')

    block = [f'{BEGIN}: written by tools/sync_sales.py from state as_of {state.get("as_of")}, round {n}.',
             '# Do not edit inside this block: rerun the script. Hand-written lines go above or below it.']
    block += [v[2] for _, v in sorted(chosen.items())] + ok_lines + [END]
    while before and not before[-1].strip():
        before = before[:-1]
    new_stext = '\n'.join(before + [''] + block + after) + '\n'
    out.append(f'signed.txt block ({len(chosen)} buyer line(s), {len(ok_lines)} shared-seat-ok):')
    for line in [v[2] for _, v in sorted(chosen.items())] + ok_lines:
        out.append('  ' + line)
    if not chosen and not ok_lines:
        out.append('  (empty)')

    if warn:
        out.append(f'WARNINGS ({len(warn)}):')
        out.extend('  ! ' + w for w in warn)
    else:
        out.append('No warnings.')
    writes = {cpath: new_ctext, spath: new_stext}
    manifest = root / 'submission/buy-r9/SHA256SUMS'
    table = spath.parent / 'src/refund_buys.generated.rs'
    if manifest.is_file():
        writes[table] = render_refund_buys(state, root)
        out.append(f'Refund-buy routes from the same agreement snapshot:\n{writes[table].strip()}')
    elif table.exists():
        raise Abort(f'missing {manifest}: cannot refresh the refund-buy table')
    return writes


def main(argv=None, out=None):
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--state', help='a saved `na4.py state` JSON instead of reading the API once')
    ap.add_argument('--dry-run', action='store_true', help='print what would change, write nothing')
    ap.add_argument('--root', default=str(ROOT), help=argparse.SUPPRESS)
    a = ap.parse_args(argv)
    root = Path(a.root)
    lines = []
    try:
        state = read_state(root, a.state)
        writes = sync(root, state, lines)
    except (Abort, ValueError, OSError) as e:
        print('\n'.join(lines + [f'sync_sales: ABORTED, nothing written: {e}']), file=out or sys.stdout)
        return 2
    changed = [p for p, text in writes.items() if not p.exists() or p.read_text() != text]
    if not a.dry_run:
        for p in changed:
            p.write_text(writes[p])
    verb = 'would change' if a.dry_run else 'changed'
    lines.append(f'Files {verb}: ' + (', '.join(str(p.relative_to(root)) for p in changed) or 'none'))
    lines.append('Next: make test && make program, then a person uploads submission/switch.wasm and checks the '
                 'dry run.')
    print('\n'.join(lines), file=out or sys.stdout)
    return 0


if __name__ == '__main__':
    sys.exit(main())
