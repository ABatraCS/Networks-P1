"""Conservative Tier-1 cost-drop inference from the program actually in a replay.

The reviewed pipeline fingerprint below is the four-stage program in
examples/a4_switch/src/router.rs, with tier1.rs's route FLAG / class-drop KEY.
The fixture preserves that exact decoded program for review and regression tests.
Unknown programs fail closed: their Policy drops remain visible.

PacketSnapshotW omits DSCP. Only ordinary customer packets (kind 0, protocol 0)
whose source and destination agree under the supplied A4 class-address schema
are eligible. This infers class; it does NOT infer an outgoing port from a drop.
The caller also requires a same-switch, same-timestamp Policy drop after ingress,
matching src/sim.rs::handle_switch_ingress's immediate pipeline-drop behavior.
"""
import hashlib
import json

from tools.traffic.replay import endpoint

PROGRAM_SHA256 = '828837319a163d3db585d16548f191c8854bd817d71474d6f298a49ab7cf1403'
# The same program with the shared-cache gate (examples/a4_switch/src/cache_gate.rs;
# fixture tier1-cache-gate-program.json). Its Tier-1 lookup still runs before the
# gate, so the inference below holds; gate drops stay visible as Policy drops.
CACHE_GATE_PROGRAM_SHA256 = 'df40777a7df255bc12f5fabbc2134f85ecffa052f76aec85246a171e0267fe88'
PROGRAMS_SHA256 = frozenset({PROGRAM_SHA256, CACHE_GATE_PROGRAM_SHA256})
FLAG = 1 << 32
KEY = 1 << 33
DSCP = {'Web': 1, 'Video': 2, 'Calls': 3, 'Trading': 4}


def program_digest(program):
    return hashlib.sha256(json.dumps(program, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


class CostDropClassifier:
    def __init__(self):
        self.programs = {}
        self.tables = {}

    def update(self, kind, event):
        switch = event['switch']
        if kind == 'ProgramInstalled':
            self.programs[switch] = program_digest(event['program']) in PROGRAMS_SHA256
            self.tables[switch] = {t['table_id']: {'kind': t['kind'], 'entries': list(t['entries'])}
                                   for t in event['tables']}
        elif kind in ('TableEntryInstalled', 'TableEntryDeleted'):
            table = self.tables.get(switch, {}).get(event['table'])
            if table is None:
                return
            if kind == 'TableEntryInstalled':
                # Simulator tables append entries, then stable-sort; same-ID replacement
                # requires an explicit deletion event and must not be assumed here.
                table['entries'].append(event['entry'])
            else:
                table['entries'] = [e for e in table['entries'] if e['id'] != event['entry_id']]

    def lookup(self, switch, table_id, key, expected_kind):
        table = self.tables.get(switch, {}).get(table_id)
        if not table or table['kind'] != expected_kind:
            raise ValueError('Missing or incompatible replay table')
        entries = sorted(table['entries'], key=lambda e: (-e['prefix_len'], -e['priority'])
                         if expected_kind == 'Lpm' else (-e['priority'],))
        for entry in entries:
            bits = min(32, entry['prefix_len'])
            mask = (0xffffffff << (32 - bits)) & 0xffffffff if bits else 0
            if (entry['key'] == key if expected_kind == 'Exact' else (entry['key'] & mask) == (key & mask)):
                return entry
        return None

    def candidate(self, event):
        """Class name only when the recorded pipeline would reach its Tier-1 rule."""
        switch, packet = event['switch'], event['packet']
        if not self.programs.get(switch) or packet.get('kind') != 0 or packet.get('ip_proto') != 0:
            return None
        source, target = endpoint(packet.get('ip_src', 0)), endpoint(packet.get('ip_dst', 0))
        if not source or not target or source[1] != target[1] or packet.get('ip_ttl', 0) <= 0:
            return None
        class_name = source[1]
        dscp = DSCP[class_name]
        try:
            # A protocol-table action could drop/punt or bypass the normal route path.
            if self.lookup(switch, 3, event['port'] << 8, 'Exact') is not None:
                return None
            route = self.lookup(switch, 1, packet['ip_dst'], 'Lpm')
            if not route or not route['id'] & FLAG or not isinstance(route['action'], dict) or 'SetEgress' not in route['action']:
                return None
            queue = self.lookup(switch, 2, dscp, 'Exact')
            if not queue or not isinstance(queue['action'], dict) or 'SetQueue' not in queue['action']:
                return None
            sample = self.lookup(switch, 4, FLAG | (event['port'] << 8) | dscp, 'Exact')
            if sample and sample['action'] != {'SetMeta': {'key': 13, 'value': 1}}:
                return None  # An earlier sample-table Drop is a different cause.
            drop = self.lookup(switch, 4, KEY | dscp, 'Exact')
            if drop and drop['action'] == 'Drop':
                return class_name
        except (KeyError, TypeError, ValueError):
            return None
        return None
