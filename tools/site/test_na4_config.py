import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from harness.tools import na4


class KeyConfigTest(unittest.TestCase):
    def read(self, content):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {}, clear=True):
            path = Path(tmp) / '.env'
            path.write_text(content)
            return na4.api_key(path)

    def test_quotes_export_comments_and_legacy_name(self):
        self.assertEqual(self.read('export NA4_KEY="na4_fixture" # note\n'), 'na4_fixture')
        self.assertEqual(self.read("AGENT_KEY='na4_legacy'\n"), 'na4_legacy')
        self.assertEqual(self.read('AGENT_KEY=na4_legacy\nNA4_KEY=na4_primary\n'), 'na4_primary')

    def test_environment_wins_without_reading_file(self):
        with patch.dict(os.environ, {'NA4_KEY': 'na4_environment'}), patch.object(Path, 'read_text') as read:
            self.assertEqual(na4.api_key(), 'na4_environment')
            read.assert_not_called()

    def test_file_content_is_literal_not_executed(self):
        self.assertEqual(self.read("NA4_KEY='$(do-not-execute)'\n"), '$(do-not-execute)')
        self.assertEqual(self.read("UNRELATED='malformed\nAGENT_KEY=na4_fixture\n"), 'na4_fixture')

    def test_invalid_assignment_does_not_echo_contents(self):
        with self.assertRaises(SystemExit) as error:
            self.read("NA4_KEY='PRIVATE_FIXTURE\n")
        self.assertNotIn('PRIVATE_FIXTURE', str(error.exception))

    def test_missing_file_is_empty(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {}, clear=True):
            self.assertEqual(na4.api_key(Path(tmp) / 'missing'), '')


if __name__ == '__main__':
    unittest.main()
