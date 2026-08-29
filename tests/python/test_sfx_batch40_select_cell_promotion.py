from __future__ import annotations

import importlib.util
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[2]
PATH = ROOT / "tools/sfx/verify_system_interaction_select_cell_promotion.py"
SPEC = importlib.util.spec_from_file_location("batch40_select_promotion", PATH)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class Batch40SelectPromotionTests(unittest.TestCase):
    def test_production_is_exact_and_non_generalizing(self) -> None:
        report = MODULE.verify()
        self.assertTrue(report["reviewed_candidate_exact"])
        self.assertTrue(report["byte_stable"])
        self.assertEqual(report["qualified_style_count"], 1)
        self.assertFalse(report["unlisted_select_styles_qualified"])
        self.assertEqual(report["ai_role"], "classification_only")
        self.assertTrue(report["qualification_granted"])


if __name__ == "__main__":
    unittest.main()
