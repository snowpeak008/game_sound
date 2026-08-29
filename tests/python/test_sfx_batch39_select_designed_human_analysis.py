from __future__ import annotations

import importlib.util
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[2]
PATH = ROOT / "tools/sfx/analyze_system_interaction_select_designed_review.py"
SPEC = importlib.util.spec_from_file_location("batch39_human", PATH)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class Batch39HumanAnalysisTests(unittest.TestCase):
    def test_exact_candidate_only_and_no_generalization(self) -> None:
        report = MODULE.analyze()
        self.assertEqual(report["summary"]["strict_human_gate_pass_count"], 1)
        self.assertEqual(report["summary"]["selected_candidate_id"], "select-candidate-a")
        self.assertEqual(report["summary"]["freehand_sound_expression_hit_rate"], "1_of_3")
        self.assertFalse(report["summary"]["generalization_proven"])
        self.assertFalse(report["summary"]["additional_human_candidates_permitted"])
        self.assertFalse(report["qualification_granted"])


if __name__ == "__main__":
    unittest.main()
