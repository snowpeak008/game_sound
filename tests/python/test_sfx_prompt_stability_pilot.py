from __future__ import annotations

import importlib.util
from pathlib import Path
import sys
import unittest


ROOT = Path(__file__).resolve().parents[2]
TOOLS = ROOT / "tools" / "sfx"
sys.path.insert(0, str(TOOLS))
TOOL_PATH = TOOLS / "run_sfx_prompt_stability_pilot.py"
SPEC = importlib.util.spec_from_file_location("run_sfx_prompt_stability_pilot", TOOL_PATH)
assert SPEC is not None and SPEC.loader is not None
pilot = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(pilot)


class SfxPromptStabilityPilotTests(unittest.TestCase):
    def test_plan_has_frozen_pilot_generalization_and_decomposition_scenarios(self) -> None:
        pilot.validate_plan()
        self.assertEqual(len(pilot.PILOT_SCENARIO_IDS), 5)
        self.assertEqual(len(pilot.GENERALIZATION_SCENARIO_IDS), 3)
        self.assertEqual(len(pilot.FIREBALL_PRIMITIVE_SCENARIO_IDS), 3)
        self.assertEqual(len(pilot.SCENARIOS), 11)
        self.assertEqual(len(pilot.PROMPT_TEMPLATE_IDS), 3)
        self.assertEqual(len(pilot.SHARED_SEEDS), 4)
        self.assertEqual(len(pilot.PILOT_SCENARIO_IDS) * len(pilot.PROMPT_TEMPLATE_IDS) * len(pilot.SHARED_SEEDS), 60)
        for scenario in pilot.SCENARIOS.values():
            self.assertEqual(tuple(scenario["prompts"]), pilot.PROMPT_TEMPLATE_IDS)

    def test_fireball_decomposition_is_three_single_physical_primitives_and_four_fresh_seeds(self) -> None:
        self.assertEqual(len(pilot.DECOMPOSITION_SEEDS), 4)
        self.assertEqual(len(set(pilot.DECOMPOSITION_SEEDS)), 4)
        self.assertTrue(set(pilot.DECOMPOSITION_SEEDS).isdisjoint(pilot.SHARED_SEEDS))
        self.assertTrue(set(pilot.DECOMPOSITION_SEEDS).isdisjoint(pilot.CONFIRMATION_SEEDS))
        for scenario_id in pilot.FIREBALL_PRIMITIVE_SCENARIO_IDS:
            scenario = pilot.SCENARIOS[scenario_id]
            prompt = scenario["prompts"]["minimal_objective"].lower()
            self.assertIn("one isolated", prompt)
            self.assertNotIn("fireball", prompt)
            self.assertTrue(scenario["negative_prompt"])
        self.assertEqual(
            len(pilot.FIREBALL_PRIMITIVE_SCENARIO_IDS) * len(pilot.DECOMPOSITION_SEEDS),
            12,
        )

    def test_foley_generalization_prompts_remain_single_event_and_concrete(self) -> None:
        for scenario_id in pilot.GENERALIZATION_SCENARIO_IDS:
            scenario = pilot.SCENARIOS[scenario_id]
            prompt = scenario["prompts"]["minimal_objective"].lower()
            self.assertIn("one isolated", prompt)
            self.assertTrue(scenario["negative_prompt"])
            self.assertEqual(scenario["profile"], "foley_natural")

    def test_confirmation_uses_eight_fresh_frozen_seeds(self) -> None:
        pilot.validate_plan()
        self.assertEqual(len(pilot.CONFIRMATION_SEEDS), 8)
        self.assertEqual(len(set(pilot.CONFIRMATION_SEEDS)), 8)
        self.assertTrue(set(pilot.CONFIRMATION_SEEDS).isdisjoint(pilot.SHARED_SEEDS))
        self.assertTrue(all(1 <= seed <= 2_147_483_647 for seed in pilot.CONFIRMATION_SEEDS))

    def test_prompt_variants_hold_non_prompt_controls_constant(self) -> None:
        for scenario_id, scenario in pilot.SCENARIOS.items():
            with self.subTest(scenario_id=scenario_id):
                self.assertEqual(len(set(scenario["prompts"].values())), 3)
                self.assertIn(scenario["profile"], pilot.calibration.EXPECTED_PROFILE_IDS)
                self.assertGreaterEqual(scenario["duration_seconds"], 1.0)
                self.assertTrue(scenario["negative_prompt"])
        self.assertEqual(pilot.calibration.CALIBRATION_STEPS, 50)
        self.assertEqual(pilot.calibration.CFG_SCALE, 1.0)
        self.assertEqual(pilot.calibration.SAMPLER_TYPE, "pingpong")
        self.assertTrue(all(scenario["duration_seconds"] >= 2.0 for scenario in pilot.SCENARIOS.values()))

    def test_fireball_prompts_explicitly_exclude_terminal_impact(self) -> None:
        scenario = pilot.SCENARIOS["fireball-launch"]
        self.assertIn("impact", scenario["negative_prompt"].lower())
        for prompt in scenario["prompts"].values():
            self.assertTrue("no impact" in prompt.lower() or "no terminal impact" in prompt.lower() or "no hit" in prompt.lower())

    def test_ui_prompts_remove_the_previous_glass_trigger(self) -> None:
        scenario = pilot.SCENARIOS["system-ui-enter"]
        self.assertEqual(scenario["duration_seconds"], 2.0)
        self.assertIn("glass", scenario["negative_prompt"].lower())
        self.assertTrue(all("glass" not in prompt.lower() or "no glass" in prompt.lower() for prompt in scenario["prompts"].values()))

    def test_tool_has_no_network_process_or_automatic_approval_surface(self) -> None:
        source = TOOL_PATH.read_text(encoding="utf-8").lower()
        for forbidden in ("requests.", "urllib", "http://", "https://", "subprocess", "cmd.exe", "powershell"):
            self.assertNotIn(forbidden, source)
        self.assertIn('"automatic_approval": false', source)
        self.assertIn('"quality_gate": "human_only"', source)
        self.assertIn('"non_finite_waveform"', source)
        self.assertIn('"state": "runtime_rejected"', source)
        self.assertNotIn("torch.zeros", source)


if __name__ == "__main__":
    unittest.main()
