"""Tests for tools/sync_sales.py on a small made-up state (no API read).

    python3 -m unittest tools.test_sync_sales
"""
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools import sync_sales

ROWS = [  # world, team, AS, name, kind, price
    (1, '123455', 3, 'w1_123455_cache_access', 'cache access', '$0.75/Mb up to 120 Mb'),
    (1, '123455', 3, 'w1_123455_near_transit', 'transit', '$0.50/Mb'),
    (1, 'Bmobile', 6, 'w1_bmobile_cache_access', 'cache access', '$0.75/Mb up to 120 Mb'),
    (2, 'spatulameow', 3, 'w2_spatulameow_cache_access', 'cache access', '$0.75/Mb up to 120 Mb'),
    (2, 'GPT 2', 25, 'w2_gpt_2_near_transit', 'transit', '$0.50/Mb'),
    (2, 'Rapid Otters', 26, 'w2_rapid_otters_cache_access', 'cache access', '$0.75/Mb up to 120 Mb'),
    (2, 'Rapid Otters', 26, 'w2_rapid_otters_near_transit', 'transit', '$0.50/Mb'),
    (2, 'Rapid Otters', 26, 'w2_rapid_otters_full_transit', 'transit', '$0.90/Mb'),
    (2, 'network', 28, 'w2_network_peer', 'peer', 'free'),
    (3, 'Claude 2', 9, 'w3_claude_2_near_transit', 'transit', '$0.50/Mb'),
    (3, 'Lucky Comets', 18, 'w3_lucky_comets_near_transit', 'transit', '$0.50/Mb'),
    (4, 'Bmobile', 10, 'w4_bmobile_cache_access', 'cache access', '$0.75/Mb up to 120 Mb'),
]
SHA = {name: f'{i:064x}' for i, (_, _, _, name, _, _) in enumerate(ROWS, 1)}

CACHE = """# header comment: keep me
#   allow  ...
#   block  ...

w1 123455          allow
w1 Bmobile         allow   # #1234, read 17:00

w2 Rapid Otters    allow
w2 spatulameow     allow

w4 Bmobile         allow
"""

SIGNED = """# Signed transit buyers (hand-written header).

transit w2 AS25 $0.50/Mb    # GPT 2, #894, hand-written
"""

MAPS = {  # world -> {as: team}
    1: {3: '123455', 5: 'JalebiStreet', 6: 'Bmobile'},
    2: {3: 'spatulameow', 25: 'GPT 2', 26: 'Rapid Otters', 28: 'network', 29: 'JalebiStreet'},
    3: {9: 'Claude 2', 13: 'JalebiStreet', 18: 'Lucky Comets'},
    4: {9: 'GPT 2', 10: 'Bmobile', 13: 'JalebiStreet', 18: 'Rapid Otters'},
}


def f(i, world, team, name, status='signed', in_force=(5, 5), by_sha=True, declined=None, we_signed=True,
      they_signed=True, links=None, price=None):
    return dict(id=i, world=world, status=status, file=name + '.wasm',
                sha256=SHA[name] if by_sha and name in SHA else f'{i:064x}'[::-1],
                parties=[{'team': team, 'signed': they_signed}, {'team': 'JalebiStreet', 'signed': we_signed}],
                parties_as_written=[team, 'JalebiStreet'], links=links or [],
                in_force=list(in_force) if in_force else None, renewal_declined_by=declined,
                terms=[['price', '$/Mb', str(price / 1e6), price]] if price else [])


def files():
    return [
        f(1, 1, 'Bmobile', 'w1_bmobile_cache_access'),                         # cache-only signer
        f(2, 2, 'Rapid Otters', 'w2_rapid_otters_near_transit', by_sha=False,   # transit, matched by name
          in_force=(4, 4)),                                                     # ran Round 4, renews
        f(3, 2, 'Rapid Otters', 'w2_rapid_otters_full_transit', in_force=None),  # near AND full
        f(4, 1, '123455', 'w1_123455_cache_access'),                            # cache AND transit
        f(5, 1, '123455', 'w1_123455_near_transit', price=500_000),
        f(6, 2, 'spatulameow', 'w2_spatulameow_cache_access', status='open',    # our open offer
          they_signed=False, in_force=None),
        f(7, 2, 'GPT 2', 'w2_gpt_2_near_transit'),                              # hand line covers it
        f(8, 3, 'Lucky Comets', 'w3_lucky_comets_near_transit'),                # W4 AS18: no deal
        f(9, 3, 'Claude 2', 'w3_claude_2_near_transit'),                        # W4 AS9 GPT 2: peer
        f(10, 4, 'GPT 2', 'w4_peer_gpt_2', in_force=(4, 6)),
        f(11, 4, 'Bmobile', 'w4_bmobile_cache_access', in_force=(4, 4), declined='Bmobile'),  # not renewed
        f(12, 2, 'network', 'w2_network_peer'),                                 # peers are ignored
    ]


def state(fs=None, team='JalebiStreet'):
    return dict(team=team, as_of='2026-11-30T21:45:00Z', next_round=dict(n=5, cutoff='2026-12-01T04:00:00Z'),
                worlds={str(w): dict(map=[dict(as_id=a, team=t) for a, t in m.items()]) for w, m in MAPS.items()},
                agreements=[], agreement_files=files() if fs is None else fs)


class SyncSales(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = root = Path(self.tmp.name)
        sell = root / 'submission/sell'
        table = ['| World | Team | AS | Where | File | Kind | Price | Cap | Flags |', '|---|---|---|---|---|---|---|---|---|']
        for w, team, a, name, kind, price in ROWS:
            table.append(f'| {w} | {team} | {a} | adjacent | `w{w}/{name}.wasm` | {kind} | {price} | $100 |  |')
            (sell / f'w{w}').mkdir(parents=True, exist_ok=True)
            (sell / f'w{w}/{name}.rs').write_text('// fixture\n')
        (sell / 'README.md').write_text('# Files\n\n' + '\n'.join(table) + '\n')
        (sell / 'SHA256SUMS').write_text(''.join(f'{SHA[n]}  w{w}/{n}.wasm\n' for w, _, _, n, _, _ in ROWS))
        sw = root / 'examples/a4_switch'
        sw.mkdir(parents=True)
        (sw / 'cache_access.txt').write_text(CACHE)
        (sw / 'signed.txt').write_text(SIGNED)

    def tearDown(self):
        self.tmp.cleanup()

    def run_sync(self, st=None, *extra):
        p = self.root / 'state.json'
        p.write_text(json.dumps(state() if st is None else st))
        out = io.StringIO()
        code = sync_sales.main(['--root', str(self.root), '--state', str(p), *extra], out=out)
        return code, out.getvalue()

    def cache(self):
        return (self.root / 'examples/a4_switch/cache_access.txt').read_text()

    def signed(self):
        return (self.root / 'examples/a4_switch/signed.txt').read_text()

    def word(self, world, team):
        for line in self.cache().splitlines():
            m = sync_sales.CACHE_LINE.match(line)
            if m and int(m['w']) == world and m['team'] == team:
                return m['word']
        raise AssertionError(f'no line for W{world} {team}')

    def block(self):
        lines = self.signed().splitlines()
        b = next(i for i, l in enumerate(lines) if l.startswith(sync_sales.BEGIN))
        e = next(i for i, l in enumerate(lines) if l.startswith(sync_sales.END))
        return [l.split('#')[0].strip() for l in lines[b + 1:e] if l.split('#')[0].strip()]

    def test_cache_access_words(self):
        code, out = self.run_sync()
        self.assertEqual(code, 0, out)
        self.assertEqual(self.word(1, 'Bmobile'), 'allow')        # cache-only signer
        self.assertEqual(self.word(2, 'Rapid Otters'), 'allow')   # transit signer who is a partner
        self.assertEqual(self.word(1, '123455'), 'allow')
        self.assertEqual(self.word(2, 'spatulameow'), 'block')    # offer still open: not signed
        self.assertEqual(self.word(4, 'Bmobile'), 'block')        # renewal declined: ends after Round 4
        # Only the last word changes: header, comments, spacing stay.
        self.assertEqual(self.cache(), CACHE.replace('w2 spatulameow     allow', 'w2 spatulameow     block')
                         .replace('w4 Bmobile         allow', 'w4 Bmobile         block'))
        self.assertIn('allow -> block', out)
        self.assertTrue(out.rstrip().splitlines()[-1].startswith('Next: make test && make program'))

    def test_any_paying_transit_buyer_keeps_the_cache(self):
        # [user] Paying for transit must never get a partner blocked, even when the file
        # is not one of our sell files (plain upload) or is an old-form template agreement.
        fs = [f(20, 2, 'spatulameow', 'w2_old_plain_upload', by_sha=False, price=500_000,
                links=[['link', 'JalebiStreet', 'transit']])]
        st = state(fs)
        st['agreements'] = [dict(id=21, world=4, kind='transit', a='Bmobile', b='JalebiStreet', rounds=[5, 5],
                                 declined=False, terms={'price': 0.5}, max=100.0),
                            dict(id=22, world=1, kind='transit', a='JalebiStreet', b='Bmobile', rounds=[5, 5],
                                 declined=False, terms={'price': 0.5}, max=100.0)]   # we buy: no
        code, out = self.run_sync(st)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.word(2, 'spatulameow'), 'allow')
        self.assertEqual(self.word(4, 'Bmobile'), 'allow')
        self.assertEqual(self.word(1, 'Bmobile'), 'block')
        self.assertEqual(self.word(2, 'Rapid Otters'), 'block')

    def test_missing_next_round_aborts(self):
        st = state()
        del st['next_round']
        code, out = self.run_sync(st)
        self.assertEqual(code, 2, out)
        self.assertEqual(self.cache(), CACHE)

    def test_verified_cache_rider_survives_end_of_separate_cache_file(self):
        buy = f(30, 4, 'Bmobile', 'w4_jal_buys_from_bmobile', by_sha=False,
                links=[['JalebiStreet', 'Bmobile', 'transit']])
        with patch.object(sync_sales, 'verified_terms', return_value={'cache_price': 750000, 'cache_mb': 120000000}):
            code, out = self.run_sync(state([buy]))
            self.assertEqual(code, 0, out)
            self.assertEqual(self.word(4, 'Bmobile'), 'allow')
            self.assertIn('#30 cache access in transit buy', out)
            buy['parties'][0]['signed'] = False
            code, out = self.run_sync(state([buy]))
            self.assertEqual(code, 0, out)
            self.assertEqual(self.word(4, 'Bmobile'), 'block')

    def test_signed_block_and_hand_line(self):
        self.run_sync()
        text = self.signed()
        self.assertTrue(text.startswith(SIGNED.rstrip('\n')), 'hand-written lines are untouched')
        self.assertEqual(text.count('transit w2 AS25 $0.50/Mb'), 1)
        self.assertEqual(self.block(), [
            'w1_123455_near_transit',
            'w2_rapid_otters_full_transit',      # near and full signed: the higher price
            'w3_lucky_comets_near_transit',
            'shared-seat-ok w3_lucky_comets_near_transit',
        ])

    def test_warnings(self):
        _, out = self.run_sync()
        warnings = out.split('WARNINGS')[1]
        self.assertIn('W1 123455 signed transit AND cache access', warnings)
        self.assertIn('W2 Rapid Otters signed more than one transit file', warnings)
        self.assertIn('open offer of ours, unsigned by spatulameow: #6', warnings)
        self.assertIn('already has the hand-written line', warnings)    # GPT 2 W2
        self.assertIn('matched w2_rapid_otters_near_transit by name only', warnings)
        self.assertIn('!!! SHARED SEAT: w3_claude_2_near_transit', warnings)
        self.assertNotIn('w2_network_peer', warnings)

    def test_shared_seat(self):
        _, out = self.run_sync()
        self.assertIn('added shared-seat-ok w3_lucky_comets_near_transit', out)
        self.assertNotIn('w3_claude_2_near_transit', self.block())       # W4 AS9 GPT 2 holds #10 with us
        # A person accepts it by hand: then it is listed, and no ok line is generated for it.
        (self.root / 'examples/a4_switch/signed.txt').write_text(SIGNED + 'shared-seat-ok w3_claude_2_near_transit\n')
        _, out = self.run_sync()
        self.assertIn('w3_claude_2_near_transit', self.block())
        self.assertNotIn('shared-seat-ok w3_claude_2_near_transit', self.block())
        self.assertNotIn('SHARED SEAT', out)

    def test_idempotent_rerun(self):
        self.run_sync()
        cache, signed = self.cache(), self.signed()
        code, out = self.run_sync()
        self.assertEqual(code, 0)
        self.assertEqual((self.cache(), self.signed()), (cache, signed))
        self.assertIn('Files changed: none', out)
        self.assertEqual(signed.count(sync_sales.BEGIN), 1)

    def test_block_replaced_with_hand_lines_after_it(self):
        self.run_sync()
        (self.root / 'examples/a4_switch/signed.txt').write_text(self.signed() + '# a hand note after the block\n')
        self.run_sync()
        text = self.signed()
        self.assertTrue(text.rstrip().endswith('# a hand note after the block'))
        self.assertEqual(text.count(sync_sales.BEGIN), 1)

    def test_nothing_signed_blocks_all_and_empties_block(self):
        self.run_sync()
        only_open = [x for x in files() if x['status'] == 'open']
        self.run_sync(state(only_open))
        for w, team in [(1, '123455'), (1, 'Bmobile'), (2, 'Rapid Otters'), (2, 'spatulameow'), (4, 'Bmobile')]:
            self.assertEqual(self.word(w, team), 'block')
        self.assertEqual(self.block(), [])
        self.assertTrue(self.signed().startswith(SIGNED.rstrip('\n')))

    def test_dry_run_writes_nothing(self):
        code, out = self.run_sync(None, '--dry-run')
        self.assertEqual(code, 0)
        self.assertEqual((self.cache(), self.signed()), (CACHE, SIGNED))
        self.assertIn('Files would change', out)

    def test_bad_reads_abort_without_writing(self):
        for bad in (state(team='Someone'), state([])):
            code, out = self.run_sync(bad)
            self.assertEqual(code, 2, out)
            self.assertIn('ABORTED', out)
            self.assertEqual((self.cache(), self.signed()), (CACHE, SIGNED))

    def test_shared_seat_at_two_prices_is_left_out(self):
        # W3 and W4 buyers at AS18 at different prices would fail the build.
        extra = (4, 'Rapid Otters', 18, 'w4_rapid_otters_full_transit', 'transit', '$0.90/Mb')
        (self.root / 'submission/sell/w4/w4_rapid_otters_full_transit.rs').write_text('// fixture\n')
        readme = self.root / 'submission/sell/README.md'
        readme.write_text(readme.read_text() + f'| 4 | Rapid Otters | 18 | adjacent | '
                          f'`w4/w4_rapid_otters_full_transit.wasm` | transit | $0.90/Mb | $300 |  |\n')
        fs = [f(8, 3, 'Lucky Comets', 'w3_lucky_comets_near_transit'),
              f(20, 4, 'Rapid Otters', extra[3], by_sha=False)]
        _, out = self.run_sync(state(fs))
        self.assertIn('at different prices', out)
        self.assertNotIn('w3_lucky_comets_near_transit', self.block())
        self.assertNotIn('w4_rapid_otters_full_transit', self.block())   # W3 AS18 Lucky Comets holds #8

    def test_no_state_flag_reads_na4_once(self):
        calls = []

        class Done:
            returncode, stderr = 0, ''
            stdout = json.dumps(state())

        def fake_run(cmd, **kw):
            calls.append(cmd)
            return Done()

        real = sync_sales.subprocess.run
        sync_sales.subprocess.run = fake_run
        try:
            out = io.StringIO()
            code = sync_sales.main(['--root', str(self.root), '--dry-run'], out=out)
            self.assertEqual(code, 0, out.getvalue())
            self.assertEqual(len(calls), 1)
            self.assertEqual(calls[0][1:], [str(self.root / 'harness/tools/na4.py'), 'state'])
            Done.returncode, Done.stderr, Done.stdout = 1, 'NA4_KEY is not set', ''
            out = io.StringIO()
            self.assertEqual(sync_sales.main(['--root', str(self.root)], out=out), 2)
            self.assertIn('ABORTED', out.getvalue())
            Done.returncode, Done.stdout = 0, '<html>not json'
            out = io.StringIO()
            self.assertEqual(sync_sales.main(['--root', str(self.root)], out=out), 2)
            self.assertIn('ABORTED', out.getvalue())
        finally:
            sync_sales.subprocess.run = real
        self.assertEqual((self.cache(), self.signed()), (CACHE, SIGNED))

    def test_missing_state_file_aborts(self):
        out = io.StringIO()
        code = sync_sales.main(['--root', str(self.root), '--state', str(self.root / 'nope.json')], out=out)
        self.assertEqual(code, 2)
        self.assertIn('ABORTED', out.getvalue())

    def test_coverage_rule(self):
        covers = lambda term, declined=None: sync_sales.covers(dict(in_force=term, renewal_declined_by=declined), 5)[0]
        self.assertTrue(covers(None))
        self.assertTrue(covers([5, 7]))
        self.assertTrue(covers([4, 4]))                 # renews
        self.assertTrue(covers([4, 5], 'X'))            # declined, still in term
        self.assertFalse(covers([4, 4], 'X'))           # declined, ended
        self.assertFalse(covers([2, 3]))
        self.assertFalse(covers([6, 6]))
        unsigned = f(1, 1, 'Bmobile', 'w1_bmobile_cache_access', they_signed=False)
        self.assertFalse(sync_sales.signed_for(unsigned, 5))


if __name__ == '__main__':
    unittest.main()
