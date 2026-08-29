from __future__ import annotations

import copy
import importlib.util
from pathlib import Path
import sys
import unittest


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "sfx"))


def load_tool(module_name: str, filename: str):
    path = ROOT / "tools" / "sfx" / filename
    spec = importlib.util.spec_from_file_location(module_name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


runner = load_tool("run_sfx_stage_a_qualification", "run_sfx_stage_a_qualification.py")
blind = load_tool("build_sfx_stage_a_blind_review", "build_sfx_stage_a_blind_review.py")
finalize = load_tool("finalize_sfx_stage_a_review", "finalize_sfx_stage_a_review.py")


class SfxStageAExecutionTests(unittest.TestCase):
    def test_runner_freezes_production_profile_without_sampler_override(self) -> None:
        self.assertEqual(runner.RUNTIME_PROFILE_ID, "sa3-small-sfx-posttrained-standard-8step")
        self.assertEqual(
            runner.RUNTIME_PROFILE_SHA256,
            "04e5e1a89c40d304ec65b37548d81e38c57a1cccf624c92f71073325dae354f2",
        )
        source = (ROOT / "tools" / "sfx" / "run_sfx_stage_a_qualification.py").read_text(
            encoding="utf-8"
        )
        self.assertIn('or plan["steps"] != 8', source)
        self.assertNotIn("sampler_type=", source)
        self.assertNotIn("allow-seed-extension", source)

    def test_blind_pair_order_is_deterministic_and_contains_both_strategies(self) -> None:
        pair = [
            {
                "scenario_id": "ui-confirm-rising-pair",
                "seed": 104729,
                "prompt_strategy": "official_caption_short",
            },
            {
                "scenario_id": "ui-confirm-rising-pair",
                "seed": 104729,
                "prompt_strategy": "structured_physical_event",
            },
        ]
        first = blind.blind_order(pair)
        second = blind.blind_order(copy.deepcopy(pair))
        self.assertEqual(first, second)
        self.assertEqual({case["prompt_strategy"] for case in first}, set(blind.STRATEGIES))

    def test_review_html_emits_valid_escaped_json_download_newline(self) -> None:
        manifest = {
            "package_sha256": finalize.EXPECTED_PACKAGE_SHA256,
            "pairs": [
                {
                    "pair_id": "stage-a-pair-01",
                    "ordinal": 1,
                    "category_label": "界面提示音",
                    "scenario_id": "ui-confirm-rising-pair",
                    "target": {
                        "source": "source",
                        "action": "action",
                        "object": "object",
                        "recognition_cues": ["cue"],
                        "forbidden_artifacts": ["speech"],
                    },
                    "loop_expected": False,
                    "variants": [
                        {"audio": "audio/A.wav"},
                        {"audio": "audio/B.wav"},
                    ],
                }
            ],
        }
        rendered = blind.build_html(manifest)
        self.assertIn("JSON.stringify(response,null,2)+'\\n'", rendered)
        self.assertNotIn("JSON.stringify(response,null,2)+'\n'", rendered)

    def test_strict_review_contract_accepts_complete_human_review(self) -> None:
        public, review = valid_public_and_review()
        finalize.validate_review(review, public)

    def test_strict_review_contract_rejects_identity_and_value_mutations(self) -> None:
        public, review = valid_public_and_review()
        mutations = []
        wrong_hash = copy.deepcopy(review)
        wrong_hash["package_sha256"] = "0" * 64
        mutations.append(wrong_hash)
        missing = copy.deepcopy(review)
        del missing["decisions"][0]["notes"]
        mutations.append(missing)
        null_score = copy.deepcopy(review)
        null_score["decisions"][0]["audio_quality_a_1_to_5"] = None
        mutations.append(null_score)
        boolean_score = copy.deepcopy(review)
        boolean_score["decisions"][0]["audio_quality_a_1_to_5"] = True
        mutations.append(boolean_score)
        casing = copy.deepcopy(review)
        casing["decisions"][0]["preference"] = "Neither"
        mutations.append(casing)
        no_notes = copy.deepcopy(review)
        no_notes["decisions"][0]["notes"] = " "
        mutations.append(no_notes)
        future = copy.deepcopy(review)
        future["future"] = True
        mutations.append(future)
        for mutation in mutations:
            with self.subTest(mutation=mutation):
                with self.assertRaises(finalize.ReviewFinalizeError):
                    finalize.validate_review(mutation, public)

    def test_stage_a_tools_have_no_network_or_child_process_surface(self) -> None:
        for filename in (
            "run_sfx_stage_a_qualification.py",
            "build_sfx_stage_a_blind_review.py",
            "finalize_sfx_stage_a_review.py",
        ):
            source = (ROOT / "tools" / "sfx" / filename).read_text(encoding="utf-8").lower()
            for forbidden in (
                "requests.",
                "urllib",
                "http://",
                "https://",
                "subprocess",
                "powershell",
                "cmd.exe",
            ):
                self.assertNotIn(forbidden, source, filename)


def valid_public_and_review():
    public = {
        "package_id": "sfx-stage-a-blind-review-v1",
        "package_sha256": finalize.EXPECTED_PACKAGE_SHA256,
        "pairs": [
            {"pair_id": f"stage-a-pair-{ordinal:02d}"}
            for ordinal in range(1, finalize.EXPECTED_PAIR_COUNT + 1)
        ],
    }
    review = {
        "schema_version": "1.0.0",
        "package_id": public["package_id"],
        "package_sha256": public["package_sha256"],
        "reviewer": {
            "kind": "human",
            "display_name": "",
            "reviewed_at_utc": "2026-08-15T11:39:27.056Z",
        },
        "decisions": [
            {
                "pair_id": pair["pair_id"],
                "preference": "neither",
                "target_match_a_1_to_5": 1,
                "target_match_b_1_to_5": 1,
                "audio_quality_a_1_to_5": 1,
                "audio_quality_b_1_to_5": 1,
                "unwanted_artifact_a": True,
                "unwanted_artifact_b": True,
                "notes": "不合格",
            }
            for pair in public["pairs"]
        ],
        "human_review_complete": True,
        "qualification_granted": False,
    }
    return public, review


if __name__ == "__main__":
    unittest.main()
