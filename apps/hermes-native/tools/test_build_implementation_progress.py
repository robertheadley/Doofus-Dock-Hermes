import unittest

from build_implementation_progress import live_runtime_state


class LiveRuntimeEvidenceTests(unittest.TestCase):
    def test_runtime_receipt_verifies_live_behavior_without_source_acceptance(self):
        self.assertEqual(
            live_runtime_state({"backend_receipt": ""}, {"runtime_evidence": "receipt.json#outcome"}),
            "verified",
        )

    def test_absent_runtime_receipt_stays_unverified(self):
        self.assertEqual(live_runtime_state({"backend_receipt": ""}, {"refs": []}), "not_verified")

    def test_formal_backend_receipt_stays_review_pending_without_runtime_proof(self):
        self.assertEqual(
            live_runtime_state({"backend_receipt": "accepted-source-pair"}, {"refs": []}),
            "evidence_present_review_pending",
        )


if __name__ == "__main__":
    unittest.main()
