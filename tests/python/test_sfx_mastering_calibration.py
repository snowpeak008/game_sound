from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[2]
TOOL_PATH = ROOT / "tools" / "sfx" / "run_sfx_mastering_calibration.py"
SPEC = importlib.util.spec_from_file_location("run_sfx_mastering_calibration", TOOL_PATH)
assert SPEC is not None and SPEC.loader is not None
calibration = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(calibration)


class SfxMasteringCalibrationContractTests(unittest.TestCase):
    def test_plan_covers_all_profiles_once_with_real_content_briefs(self) -> None:
        calibration.validate_calibration_plan()
        self.assertEqual(len(calibration.SCENARIOS), 9)
        self.assertEqual(
            tuple(item["profile"] for item in calibration.SCENARIOS),
            calibration.EXPECTED_PROFILE_IDS,
        )
        self.assertEqual(len({item["scenario_id"] for item in calibration.SCENARIOS}), 9)
        for item in calibration.SCENARIOS:
            self.assertGreaterEqual(len(item["prompt"]), 100)
            self.assertIn("Single isolated", item["prompt"] if item["profile"] != "ambience_natural" else "Single isolated")
            self.assertGreaterEqual(item["duration_seconds"], 2.0)

    def test_frozen_generation_is_high_budget_but_does_not_change_product_default(self) -> None:
        self.assertEqual(calibration.CALIBRATION_STEPS, 50)
        self.assertEqual(calibration.CFG_SCALE, 1.0)
        self.assertEqual(calibration.SAMPLER_TYPE, "pingpong")
        application = (ROOT / "crates" / "application" / "src" / "generation.rs").read_text(encoding="utf-8")
        self.assertIn("const fn default_steps() -> u32 {\n    8\n}", application)

    def test_blind_assignment_is_deterministic_and_never_duplicates_a_side(self) -> None:
        first = calibration.blind_assignment("system-ui-enter-seed-86102")
        self.assertEqual(first, calibration.blind_assignment("system-ui-enter-seed-86102"))
        self.assertEqual(set(first), {"raw", "mastered"})
        for item in calibration.SCENARIOS:
            case_id = f"{item['scenario_id']}-seed-{item['seed']}"
            self.assertEqual(set(calibration.blind_assignment(case_id)), {"raw", "mastered"})

    def test_batch_canonical_json_normalizes_integral_floats_for_cross_language_hashes(self) -> None:
        value = {"z": [2.0, 2.5], "a": 1.0}
        self.assertEqual(calibration._batch_canonical_json(value), b'{"a":1,"z":[2,2.5]}')

    def test_review_template_stays_blank_and_human_only(self) -> None:
        pairs = [{"pair_id": "01-ui", "scenario_id": "system-ui-enter"}]
        review = calibration.build_review_template("sfx-mastering-calibration-test-run", pairs)
        self.assertEqual(review["quality_gate"], "human_only")
        item = review["items"][0]
        for key in (
            "preferred",
            "content_match_score_1_to_5",
            "clarity_score_1_to_5",
            "listening_comfort_score_1_to_5",
            "commercial_readiness",
            "notes",
        ):
            self.assertIsNone(item[key])

    def test_schema_is_strict_and_tool_has_no_network_or_process_surface(self) -> None:
        schema = json.loads((ROOT / "schemas" / "sfx" / "sfx-mastering-calibration.v1.schema.json").read_text(encoding="utf-8"))
        self.assertFalse(schema["additionalProperties"])
        self.assertEqual(schema["properties"]["generation"]["properties"]["steps"]["const"], 50)
        source = TOOL_PATH.read_text(encoding="utf-8")
        for forbidden in ("requests.", "urllib", "http://", "https://", "subprocess", "powershell", "cmd.exe"):
            self.assertNotIn(forbidden, source.lower())


if __name__ == "__main__":
    unittest.main()
