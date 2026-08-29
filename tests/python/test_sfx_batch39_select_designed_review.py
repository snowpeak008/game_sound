from __future__ import annotations

import importlib.util
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[2]
MODULE_PATH = ROOT / "tools/sfx/build_system_interaction_select_designed_review.py"
SPEC = importlib.util.spec_from_file_location("batch39_select_review", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class Batch39SelectDesignedReviewTests(unittest.TestCase):
    def test_automatic_gate_is_fixed_deterministic_and_non_promoting(self) -> None:
        report = MODULE.analyze()
        self.assertEqual(report["candidate_count"], 3)
        self.assertTrue(report["summary"]["automatic_gate_passed"])
        self.assertFalse(report["summary"]["semantic_identity_machine_proven"])
        self.assertFalse(report["summary"]["timbre_quality_machine_proven"])
        self.assertFalse(report["qualification_granted"])
        self.assertEqual(len(report["pairwise_differences"]), 3)
        self.assertTrue(all(row["architecture_dimension_differences"] >= 3 for row in report["pairwise_differences"]))

    def test_review_page_is_bounded_and_project_saved(self) -> None:
        html = (MODULE.RUN_A / "review.html").read_text(encoding="utf-8")
        self.assertEqual(html.count("<audio controls"), 3)
        self.assertIn("三条都可以判失败", html)
        self.assertIn("不会自动追加候选", html)
        self.assertIn("fetch('/submit'", html)
        self.assertNotIn("qualification_granted:true", html)


if __name__ == "__main__":
    unittest.main()
