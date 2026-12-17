import contextlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import build_chat_tool_progress as progress


class ChatToolIndexTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.source = root / "source.csv"
        self.scope = root / "scope.csv"
        self.output = root / "output.csv"
        self.source.write_text(
            "test_id,implementation_state,evidence_level,live_runtime_state,visual_pair_state,source_pair_state\n"
            "PAR-0001,partial,reviewed,not_verified,not_paired,pending\n", encoding="utf-8")
        self.scope.write_text("source_test_ids\nPAR-0001\n", encoding="utf-8")
        for name, path in (("SOURCE", self.source), ("SCOPE", self.scope), ("OUTPUT", self.output)):
            patcher = patch.object(progress, name, path)
            patcher.start()
            self.addCleanup(patcher.stop)

    def run_index(self, *args):
        with patch("sys.argv", ["build_chat_tool_progress.py", *args]), contextlib.redirect_stdout(io.StringIO()):
            return progress.main()

    def test_check_never_creates_or_repairs_stale_output(self):
        with self.assertRaisesRegex(ValueError, "stale"):
            self.run_index("--check")
        self.assertFalse(self.output.exists())
        self.output.write_bytes(b"stale\n")
        with self.assertRaisesRegex(ValueError, "stale"):
            self.run_index("--check")
        self.assertEqual(self.output.read_bytes(), b"stale\n")

    def test_check_accepts_windows_line_endings(self):
        self.run_index()
        self.output.write_bytes(self.output.read_bytes().replace(b"\n", b"\r\n"))
        self.assertEqual(self.run_index("--check"), 0)

    def test_generated_output_passes_read_only_check(self):
        self.assertEqual(self.run_index(), 0)
        original = self.output.read_bytes()
        self.assertIn(b"PAR-0001", original)
        self.assertEqual(self.run_index("--check"), 0)
        self.assertEqual(self.output.read_bytes(), original)


if __name__ == "__main__":
    unittest.main()
