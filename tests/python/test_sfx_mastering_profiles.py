from __future__ import annotations

import copy
import json
from pathlib import Path
import sys
import unittest


ROOT = Path(__file__).resolve().parents[2]
SHARED = ROOT / "workers" / "shared"
sys.path.insert(0, str(SHARED))

import sfx_mastering as mastering  # noqa: E402


class SfxMasteringProfileContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.registry = mastering.load_profile_registry()

    def test_registry_contains_exactly_the_frozen_profile_set(self) -> None:
        self.assertEqual(self.registry["policy_version"], "timbre-sfx-mastering-v1")
        self.assertEqual(
            [profile["id"] for profile in self.registry["profiles"]],
            list(mastering.EXPECTED_PROFILE_IDS),
        )
        self.assertEqual(len({mastering.profile_by_id(profile_id)[2] for profile_id in mastering.EXPECTED_PROFILE_IDS}), 9)

    def test_profiles_are_attenuation_only_and_have_distinct_spectral_intent(self) -> None:
        profiles = {profile["id"]: profile for profile in self.registry["profiles"]}
        for profile in profiles.values():
            adaptive = profile["adaptive"]
            self.assertLessEqual(adaptive["resonance_gain_db_min"], 0)
            self.assertLessEqual(adaptive["resonance_gain_db_max"], 0)
            self.assertLessEqual(adaptive["presence_gain_db"], 0)
            self.assertLess(profile["base_highpass_hz"], profile["lowpass_hz"])
        self.assertLess(profiles["low_frequency_cinematic"]["base_highpass_hz"], profiles["ui_tonal_soft"]["base_highpass_hz"])
        self.assertGreater(profiles["material_bright"]["lowpass_hz"], profiles["ui_tonal_soft"]["lowpass_hz"])
        self.assertGreater(profiles["impact_heavy"]["thresholds"]["max_sub_bass_ratio"], profiles["ui_tonal_soft"]["thresholds"]["max_sub_bass_ratio"])
        self.assertGreater(profiles["ambience_natural"]["fade_in_ms"], profiles["impact_heavy"]["fade_in_ms"])
        self.assertEqual(profiles["general_transparent"]["adaptive"]["max_resonance_cuts"], 0)

    def test_unknown_profile_and_malformed_registry_fail_closed(self) -> None:
        with self.assertRaises(mastering.SfxMasteringError) as unknown:
            mastering.profile_by_id("auto_guess_from_prompt")
        self.assertEqual(unknown.exception.code, "SFX_MASTERING_PROFILE_UNKNOWN")

        malformed = copy.deepcopy(self.registry)
        malformed["profiles"][0]["adaptive"]["presence_gain_db"] = 2.0
        with self.assertRaises(mastering.SfxMasteringError) as invalid:
            mastering.validate_profile_registry(malformed)
        self.assertEqual(invalid.exception.code, "SFX_MASTERING_PROFILE_INVALID")

    def test_profile_registry_is_canonical_json_and_contains_no_external_paths(self) -> None:
        raw = mastering.PROFILE_REGISTRY_PATH.read_bytes()
        value = json.loads(raw)
        self.assertEqual(value, self.registry)
        text = raw.decode("utf-8").lower()
        for forbidden in ("http://", "https://", "c:\\", "../", "model-runtime-staging"):
            self.assertNotIn(forbidden, text)

    def test_canonical_json_matches_json_stringify_for_integral_floats(self) -> None:
        self.assertEqual(
            mastering.canonical_json({"z": [2.0, 2.5], "a": 1.0}),
            b'{"a":1,"z":[2,2.5]}',
        )


@unittest.skipUnless(
    (ROOT / "offline-cache" / "staging" / "stable-audio-3-runtime" / ".venv" / "Scripts" / "python.exe").is_file(),
    "local SA3 test Python is not installed",
)
class SfxMasteringDspTests(unittest.TestCase):
    def setUp(self) -> None:
        try:
            import torch
            import torchaudio.functional as audio_functional
        except ImportError as error:
            self.skipTest(f"torch/torchaudio unavailable: {error}")
        self.torch = torch
        self.audio_functional = audio_functional
        self.sample_rate = 48_000

    def signal(self, profile_id: str):
        torch = self.torch
        frames = self.sample_rate
        time = torch.arange(frames) / self.sample_rate
        generator = torch.Generator().manual_seed(20260813)
        noise = torch.randn(frames, generator=generator)
        signals = {
            "general_transparent": 0.12 * noise + 0.08 * torch.sin(2 * torch.pi * 400 * time),
            "ui_tonal_soft": 0.20 * torch.sin(2 * torch.pi * 700 * time) + 0.18 * torch.sin(2 * torch.pi * 1500 * time),
            "magic_energy": 0.18 * torch.sin(2 * torch.pi * 520 * time) + 0.10 * torch.sin(2 * torch.pi * 3400 * time) + 0.02 * noise,
            "projectile_whoosh": 0.08 * noise + 0.09 * torch.sin(2 * torch.pi * 450 * time),
            "impact_heavy": 0.48 * torch.exp(-time * 7) * torch.sin(2 * torch.pi * 80 * time) + 0.20 * torch.exp(-time * 18) * noise,
            "material_bright": 0.18 * torch.exp(-time * 3) * torch.sin(2 * torch.pi * 4200 * time) + 0.08 * torch.exp(-time * 8) * noise,
            "ambience_natural": 0.05 * noise + 0.07 * torch.sin(2 * torch.pi * 180 * time),
            "foley_natural": 0.18 * torch.exp(-time * 8) * noise + 0.10 * torch.exp(-time * 4) * torch.sin(2 * torch.pi * 500 * time),
            "low_frequency_cinematic": 0.28 * torch.sin(2 * torch.pi * 48 * time) + 0.09 * torch.sin(2 * torch.pi * 160 * time),
        }
        return signals[profile_id][None, :].repeat(2, 1)

    def test_all_profiles_process_representative_signals_and_emit_audit_actions(self) -> None:
        for profile_id in mastering.EXPECTED_PROFILE_IDS:
            with self.subTest(profile_id=profile_id):
                source = self.signal(profile_id)
                result = mastering.apply_mastering(
                    source,
                    self.sample_rate,
                    profile_id,
                    torch_module=self.torch,
                    audio_functional=self.audio_functional,
                )
                self.assertTrue(result.passed, result.failure_reasons)
                self.assertEqual(result.profile_id, profile_id)
                self.assertEqual(len(result.profile_fingerprint), 64)
                self.assertGreaterEqual(len(result.actions), 3)
                self.assertTrue(all(float(action.get("gain_db", 0)) <= 0 for action in result.actions))
                self.assertLessEqual(result.final_metrics["peak_dbfs"], -1.99)

    def test_ui_profile_cuts_resonance_but_heavy_profile_preserves_low_frequency(self) -> None:
        torch = self.torch
        time = torch.arange(self.sample_rate) / self.sample_rate
        ui = (0.55 * torch.sin(2 * torch.pi * 1600 * time))[None, :].repeat(2, 1)
        ui_result = mastering.apply_mastering(
            ui,
            self.sample_rate,
            "ui_tonal_soft",
            torch_module=torch,
            audio_functional=self.audio_functional,
        )
        self.assertTrue(any(action["type"] == "adaptive_resonance_cut" for action in ui_result.actions))

        low = (0.4 * torch.sin(2 * torch.pi * 80 * time))[None, :].repeat(2, 1)
        impact_result = mastering.apply_mastering(
            low,
            self.sample_rate,
            "impact_heavy",
            torch_module=torch,
            audio_functional=self.audio_functional,
        )
        self.assertTrue(impact_result.passed, impact_result.failure_reasons)
        self.assertGreater(impact_result.final_metrics["body_ratio"], 0.9)

    def test_invalid_audio_and_too_quiet_audio_fail_closed(self) -> None:
        torch = self.torch
        with self.assertRaises(mastering.SfxMasteringError):
            mastering.apply_mastering(
                torch.zeros((2, 100)),
                44_100,
                "ui_tonal_soft",
                torch_module=torch,
                audio_functional=self.audio_functional,
            )
        quiet = torch.full((2, self.sample_rate), 1e-8)
        result = mastering.apply_mastering(
            quiet,
            self.sample_rate,
            "ui_tonal_soft",
            torch_module=torch,
            audio_functional=self.audio_functional,
        )
        self.assertFalse(result.passed)
        self.assertIn("minimum_rms", result.failure_reasons)


if __name__ == "__main__":
    unittest.main()
