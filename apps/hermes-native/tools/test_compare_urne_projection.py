import json
import tempfile
import unittest
from pathlib import Path

from compare_urne_projection import (
    ProjectionError,
    atomic_update_baseline,
    atomic_write_json,
    compare_projections,
    make_baseline_envelope,
    validate_baseline,
    validate_projection,
)


OLD_REVISION = "197d1ffdcc18b8667aafbf64718fdc1b94276253"
NEW_REVISION = "7db517938841b55216a5f4fab669d21667cf7c48"


def projection(nodes=None, edges=None):
    return {
        "version": 2,
        "nodes": nodes or [],
        "edges": edges or [],
        "diagnostics": [],
        "sources": {},
    }


def node(identity, label):
    return {"id": identity, "type": "capability", "label": label}


def edge(source, target, label):
    return {"source": source, "target": target, "type": "supports", "metadata": {"label": label}}


class CompareUrneProjectionTests(unittest.TestCase):
    def baseline(self, old):
        return make_baseline_envelope(old, OLD_REVISION)

    def test_no_change_is_deterministic(self):
        current = projection([node("n1", "One")], [edge("n1", "n1", "same")])
        result = compare_projections(self.baseline(current), current, NEW_REVISION)
        self.assertFalse(result["changed"])
        self.assertEqual(result["baseline_projection_sha256"], result["candidate_projection_sha256"])
        self.assertEqual(result["nodes"], {"added": [], "removed": [], "changed": []})
        self.assertEqual(result["edges"], {"added": [], "removed": [], "changed": []})
        self.assertEqual(result, compare_projections(self.baseline(current), current, NEW_REVISION))

    def test_changed_added_and_removed_nodes_and_edges(self):
        old = projection(
            [node("keep", "old"), node("gone", "gone")],
            [edge("keep", "gone", "old"), edge("gone", "gone", "gone")],
        )
        new = projection(
            [node("keep", "new"), node("added", "new")],
            [edge("keep", "gone", "new"), edge("added", "keep", "added")],
        )
        result = compare_projections(self.baseline(old), new, NEW_REVISION)
        self.assertTrue(result["changed"])
        self.assertEqual(result["nodes"], {"added": ["added"], "removed": ["gone"], "changed": ["keep"]})
        self.assertEqual(result["edges"]["added"], [{"source": "added", "target": "keep", "type": "supports"}])
        self.assertEqual(result["edges"]["removed"], [{"source": "gone", "target": "gone", "type": "supports"}])
        self.assertEqual(result["edges"]["changed"], [{"source": "keep", "target": "gone", "type": "supports"}])
        self.assertEqual(result["baseline_revision"], OLD_REVISION)
        self.assertEqual(result["candidate_revision"], NEW_REVISION)

    def test_duplicate_node_and_edge_identities_rejected(self):
        with self.assertRaisesRegex(ProjectionError, "duplicate node identity"):
            validate_projection(projection([node("same", "a"), node("same", "b")]))
        repeated = edge("a", "b", "first")
        with self.assertRaisesRegex(ProjectionError, "duplicate edge identity"):
            validate_projection(projection(edges=[repeated, edge("a", "b", "second")]))

    def test_invalid_shapes_and_baseline_hash_rejected(self):
        for invalid in (None, [], {"version": 3, "nodes": [], "edges": [], "diagnostics": [], "sources": []},
                        projection(nodes=[{"type": "missing-id"}]),
                        projection(edges=[{"source": "a", "target": "b"}]),
                        {**projection(), "sources": []}):
            with self.subTest(invalid=invalid), self.assertRaises(ProjectionError):
                validate_projection(invalid)
        envelope = self.baseline(projection())
        envelope["projection_sha256"] = "0" * 64
        with self.assertRaisesRegex(ProjectionError, "does not match"):
            validate_baseline(envelope)

    def test_atomic_update_replaces_valid_file_and_cleans_temporary(self):
        old = projection([node("old", "old")])
        new = projection([node("new", "new")])
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "baseline.json"
            path.write_text(json.dumps(self.baseline(old)), encoding="utf-8")
            expected = make_baseline_envelope(new, NEW_REVISION)
            returned = atomic_update_baseline(path, new, NEW_REVISION)
            self.assertEqual(returned, expected)
            self.assertEqual(validate_baseline(json.loads(path.read_text(encoding="utf-8"))), expected)
            self.assertEqual(list(Path(temporary).glob(".baseline.json.*.tmp")), [])

    def test_atomic_report_write_round_trips_and_cleans_temporary(self):
        report = {"changed": True, "nodes": {"added": ["new"]}}
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "report.json"
            atomic_write_json(path, report)
            self.assertEqual(json.loads(path.read_text(encoding="utf-8")), report)
            self.assertEqual(list(Path(temporary).glob(".report.json.*.tmp")), [])

    def test_atomic_update_validation_failure_preserves_previous_file(self):
        good = projection([node("old", "old")])
        invalid = projection(nodes=[node("dup", "one"), node("dup", "two")])
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "baseline.json"
            original = json.dumps(self.baseline(good))
            path.write_text(original, encoding="utf-8")
            with self.assertRaises(ProjectionError):
                atomic_update_baseline(path, invalid, NEW_REVISION)
            self.assertEqual(path.read_text(encoding="utf-8"), original)
            self.assertEqual(list(Path(temporary).glob(".baseline.json.*.tmp")), [])


if __name__ == "__main__":
    unittest.main()
