from __future__ import annotations

import json
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / ".project-evidence" / "qualification" / "SFX-BATCH6C-automated-gate-v1"


class SfxBatch6CAutomatedGateTests(unittest.TestCase):
    def test_native_prompt_manifest_freezes_three_profiles_without_authority(self) -> None:
        manifest = load_json(EVIDENCE / "native-prompt-candidates.json")
        self.assertEqual(len(manifest["scenarios"]), 8)
        self.assertFalse(manifest["qualification_granted"])
        expected = [
            "metadata_sfx_tagged",
            "natural_sfx_caption",
            "concise_event_caption",
        ]
        forbidden = ("play", "designed as", "recognizable by", "involving", "forbidden", "must not")
        for scenario in manifest["scenarios"]:
            self.assertEqual([item["profile"] for item in scenario["candidates"]], expected)
            for candidate in scenario["candidates"]:
                caption = candidate["generation_caption"].lower()
                self.assertTrue(candidate["local_tokenizer_validation_required"])
                self.assertFalse(candidate["diagnostic_candidate_passed"])
                self.assertFalse(candidate["qualification_granted"])
                self.assertFalse(any(phrase in caption for phrase in forbidden))

    def test_calibration_uses_negative_only_scenario_holdout_and_reproduces_human_boundary(self) -> None:
        report = load_json(EVIDENCE / "perceptual-calibration-report.json")
        threshold = report["selected_threshold"]
        self.assertEqual(threshold["selection_method"], "scenario_disjoint_negative_only_boundary_v1")
        self.assertFalse(threshold["threshold_selection_used_positive_labels"])
        self.assertEqual(threshold["negative_selection_item_count"], 42)
        self.assertEqual(threshold["positive_holdout_item_count"], 6)
        self.assertEqual(threshold["false_accept_count"], 0)
        self.assertEqual(threshold["true_accept_count"], 6)
        self.assertTrue(threshold["scenario_grouped_holdout_valid"])
        self.assertTrue(threshold["calibration_gate_passed"])
        self.assertFalse(threshold["positive_generalization_estimated"])
        self.assertFalse(report["new_audio_generated"])
        self.assertFalse(report["user_listening_required"])
        self.assertFalse(report["qualification_granted"])

    def test_prompt_search_fails_closed_without_requesting_user_listening(self) -> None:
        report = load_json(EVIDENCE / "prompt-search-score-report.json")
        self.assertEqual(report["trial_count"], 180)
        self.assertEqual(report["runtime_failure_count"], 0)
        self.assertEqual(report["signal_qa_pass_count"], 144)
        self.assertEqual(report["automatic_gate_accept_count"], 27)
        self.assertFalse(report["automatic_prompt_search_passed"])
        self.assertFalse(report["user_listening_required"])
        self.assertEqual(report["maximum_future_human_pairs"], 0)
        self.assertFalse(report["qualification_granted"])
        self.assertTrue(all(not item["passed_all_categories"] for item in report["profile_results"]))
        self.assertTrue(all(not item["passed"] for item in report["category_results"]))

    def test_evaluator_tools_force_offline_loading_and_never_grant_qualification(self) -> None:
        for filename in (
            "calibrate_sfx_perceptual_gate.py",
            "run_sfx_batch6c_prompt_search.py",
            "score_sfx_batch6c_prompt_search.py",
        ):
            source = (ROOT / "tools" / "sfx" / filename).read_text(encoding="utf-8")
            self.assertIn('"qualification_granted": False', source, filename)
        calibration = (ROOT / "tools" / "sfx" / "calibrate_sfx_perceptual_gate.py").read_text(
            encoding="utf-8"
        )
        self.assertIn('os.environ.setdefault("HF_HUB_OFFLINE", "1")', calibration)
        self.assertIn('os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")', calibration)
        self.assertIn("local_files_only=True", calibration)


def load_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
