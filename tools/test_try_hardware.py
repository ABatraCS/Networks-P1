"""Tests for tools/try-hardware.py: west/east cache placement and the partner check."""
import importlib.util
import os
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
WORLD = os.path.join(HERE, '..', 'worlds', 'practice', 'full.toml')
FIXTURE = os.path.join(HERE, 'fixtures', 'try_hardware_cache_as1.toml')

spec = importlib.util.spec_from_file_location('try_hardware', os.path.join(HERE, 'try-hardware.py'))
th = importlib.util.module_from_spec(spec)
spec.loader.exec_module(th)

def read(path):
    with open(path) as f:
        return f.read()


TEXT = read(WORLD)


def cache_switches(text):
    return [int(th.field(ls, 'switch')) for h, ls in th.blocks(text)
            if h == 'app' and 64 <= int(th.field(ls, 'prefix').strip('"').split('.')[2]) < 128
            and th.field(ls, 'prefix').strip('"').startswith('10.1.')]


def cache_prefixes(text, a):
    return [th.field(ls, 'prefix').strip('"') for h, ls in th.blocks(text)
            if h == 'app' and th.field(ls, 'prefix').strip('"').startswith(f'10.{a}.')
            and 64 <= int(th.field(ls, 'prefix').strip('"').split('.')[2]) < 128]


def without_link(text, x, y):
    out = []
    for h, lines in th.blocks(text):
        if h == 'link' and {int(th.field(lines, 'a')), int(th.field(lines, 'b'))} == {x, y}:
            continue
        out.extend(lines)
    return '\n'.join(out) + '\n'


def with_link(text, x, y):
    return text + f'\n[[link]]\na = {x}\nb = {y}\ncapacity_mbps = 100\nlatency_us = 1000\n'


class PlacementTests(unittest.TestCase):
    def test_default_output_unchanged(self):
        self.assertEqual(th.add_cache(TEXT, 1, 0.5), read(FIXTURE))

    def test_east_cache_goes_on_10a_plus_4(self):
        out = th.add_cache(TEXT, 1, 0.5, side='east')
        self.assertTrue(set(cache_switches(out)) == {14})

    def test_west_partner_from_previous_sector_ok(self):
        th.add_cache(TEXT, 1, 0.5, [29], side='west')

    def test_west_refuses_next_sector_partner(self):
        with self.assertRaises(ValueError) as ctx:
            th.add_cache(TEXT, 1, 0.5, [5], side='west')
        msg = str(ctx.exception)
        for needle in ('5', 'sector 1', 'IXPs 1 and 2'):
            self.assertIn(needle, msg)

    def test_east_accepts_next_sector_partner(self):
        th.add_cache(TEXT, 1, 0.5, [5], side='east')

    def test_ring_wraps(self):
        th.add_cache(TEXT, 29, 0.5, [1], side='east')

    def test_west_and_east_prefixes_differ(self):
        out = th.add_cache(th.add_cache(TEXT, 1, 0.5, side='west'), 1, 0.5, side='east')
        prefixes = cache_prefixes(out, 1)
        self.assertEqual(len(prefixes), 4)
        self.assertEqual(len(set(prefixes)), 4)

    def test_shared_cache_empty_partners_east(self):
        shared = th.add_cache(TEXT, 1, 0.7, [], side='east')
        plain = th.add_cache(TEXT, 1, 0.5, side='east')
        self.assertEqual(set(cache_switches(shared)), {14})
        self.assertNotEqual(shared, plain)
        self.assertEqual(cache_prefixes(shared, 1), cache_prefixes(plain, 1))

    def test_unknown_partner_is_refused_by_name(self):
        with self.assertRaisesRegex(ValueError, '999'):
            th.add_cache(TEXT, 1, 0.5, [999])


class IxpHubTests(unittest.TestCase):
    def test_hubs_on_the_unmodified_world(self):
        self.assertEqual(th.ixp_hub(TEXT, 1, 'west'), 11)
        self.assertEqual(th.ixp_hub(TEXT, 1, 'east'), 12)

    def test_missing_ixp_link_names_the_as_and_hub(self):
        with self.assertRaises(ValueError) as ctx:
            th.ixp_hub(without_link(TEXT, 11, 292), 1, 'west')
        self.assertIn('AS 1', str(ctx.exception))
        self.assertIn('292', str(ctx.exception))

    def test_extra_ixp_link_is_named(self):
        with self.assertRaises(ValueError) as ctx:
            th.ixp_hub(with_link(TEXT, 12, 21), 1, 'east')
        self.assertIn('AS 1', str(ctx.exception))
        self.assertIn('21', str(ctx.exception))

    def test_crossing_link_is_not_ixp_evidence(self):
        th.ixp_hub(without_link(TEXT, 11, 12), 1, 'west')

    def test_add_cache_never_places_on_a_mismatched_hub(self):
        with self.assertRaisesRegex(ValueError, 'AS 1'):
            th.add_cache(without_link(TEXT, 11, 292), 1, 0.5)


class SectorTests(unittest.TestCase):
    def test_sectors_and_ixps(self):
        s = th.sectors(TEXT)
        self.assertEqual((s[1], s[5], s[29], s[32]), (0, 1, 7, 7))
        self.assertEqual(th.ixp_of(7, 'east', 8), 0)
        self.assertEqual(th.ixp_of(3, 'west', 8), 3)
        self.assertTrue(th.at_ixp(7, 0, 8))
        self.assertFalse(th.at_ixp(1, 0, 8))


class CliTests(unittest.TestCase):
    def run_main(self, *items):
        with tempfile.TemporaryDirectory() as tmp:
            out = os.path.join(tmp, 'out.toml')
            argv = ['try-hardware.py', WORLD, out, '--as', '1', *items]
            with mock.patch.object(sys, 'argv', argv), mock.patch('builtins.print'):
                th.main()
            return read(out)

    def test_cli_parses_side_and_partners(self):
        self.assertEqual(set(cache_switches(self.run_main('shared-cache@east=5'))), {14})

    def test_cli_bare_cache_is_west(self):
        self.assertEqual(set(cache_switches(self.run_main('cache'))), {13})

    def test_cli_unknown_side_exits(self):
        with self.assertRaises(SystemExit):
            self.run_main('cache@north')


if __name__ == '__main__':
    unittest.main()
