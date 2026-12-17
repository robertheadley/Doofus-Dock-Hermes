import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

from measure_native_process import measure, publish


class ProcessMetricsTests(unittest.TestCase):
    def test_publish_validates_and_does_not_overwrite(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "receipt.json"
            publish(path, {"sample": 1})
            with self.assertRaises(ValueError):
                publish(path, {"sample": 2})
            self.assertEqual(json.loads(path.read_text(encoding="utf-8")), {"sample": 1})
            self.assertEqual(list(Path(directory).iterdir()), [path])

    def test_rejects_invalid_inputs(self):
        if os.name == "nt":
            with self.assertRaises(ValueError):
                measure([], 0.5, "fixture")
            with self.assertRaises(ValueError):
                measure([sys.executable], 0.01, "fixture")
        else:
            with self.assertRaises(RuntimeError):
                measure([sys.executable], 0.5, "fixture")

    @unittest.skipUnless(os.name == "nt", "Windows process counters required")
    def test_counters_and_nonzero_exit_are_recorded_without_arguments(self):
        result = measure([sys.executable, "-c", "import time; time.sleep(0.25); raise SystemExit(7)"],
                         0.05, "fixture")
        self.assertEqual(result["exit_code"], 7)
        self.assertGreaterEqual(len(result["samples"]), 2)
        self.assertGreater(result["samples"][0]["working_set_bytes"], 0)
        self.assertGreaterEqual(result["samples"][-1]["cpu_seconds"], result["samples"][0]["cpu_seconds"])
        self.assertNotIn("arguments", result)
        self.assertNotIn("environment", result)


if __name__ == "__main__":
    unittest.main()
