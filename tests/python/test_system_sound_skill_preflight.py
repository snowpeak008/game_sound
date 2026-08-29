from __future__ import annotations

import hashlib
import importlib.util
import json
import math
import struct
import subprocess
import sys
import tempfile
import unittest
import wave
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / ".codex/skills/timbre-system-sound-design/scripts/preflight_native_expansion.py"
SPEC = importlib.util.spec_from_file_location("system_sound_preflight", SCRIPT)
assert SPEC and SPEC.loader
PREFLIGHT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PREFLIGHT)
SCORES = ROOT / ".codex/skills/timbre-system-sound-design/references/event-scores"
BATCH54 = ROOT / "outputs/sfx-batch54/theme-native-expansion-v1"


def _codes(report: dict[str, object]) -> set[str]:
    return {item["code"] for item in report["errors"]}


def _write_pcm24(path: Path) -> None:
    frames = bytearray()
    for index in range(24_000):
        age = index / 48_000
        envelope = min(1.0, age / 0.012) * math.exp(-5.0 * age)
        sample = 0.18 * envelope * math.sin(math.tau * (360.0 + 80.0 * age) * age)
        integer = round(sample * 8_388_607)
        if integer < 0:
            integer += 1 << 24
        encoded = struct.pack("<I", integer)[:3]
        frames.extend(encoded)
        frames.extend(encoded)
    with wave.open(str(path), "wb") as wav:
        wav.setnchannels(2)
        wav.setsampwidth(3)
        wav.setframerate(48_000)
        wav.writeframes(frames)


class SystemSoundSkillPreflightTests(unittest.TestCase):
    def test_batch54_renderer_stops_before_manifest_or_listening_page(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "blocked-pack"
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / ".codex/skills/timbre-system-sound-design/scripts/render_theme_native_expansion.py"),
                    "--output",
                    str(output),
                ],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("architectural preflight failed", result.stderr)
            self.assertTrue((output / "preflight-clean_digital.json").is_file())
            self.assertTrue((output / "preflight-dry_tactile.json").is_file())
            self.assertFalse((output / "manifest.json").exists())
            self.assertFalse((output / "review.html").exists())

    def test_batch54_clean_candidate_is_blocked_for_anchor_topology_reuse(self) -> None:
        report = PREFLIGHT.preflight(
            SCORES / "clean-digital-data-sync-completed.anchor.v1.json",
            SCORES / "clean-digital-credential-verified.rejected.v1.json",
            BATCH54 / "anchor-clean-digital-data-sync-completed.wav",
            BATCH54 / "01-clean_digital-credential_verified.wav",
            ROOT / ".codex/skills/timbre-system-sound-design/scripts/theme_engines_v3/clean_digital_credential.py",
        )
        self.assertFalse(report["passed"])
        self.assertIn("candidate_reuses_anchor_audible_topology", _codes(report))
        self.assertIn("declared_topology_change_not_real", _codes(report))
        self.assertEqual(
            report["diagnostics"]["engine_source"]["declared_phase_helpers"],
            ["_fm_action", "_stable_seal"],
        )

    def test_batch54_dry_candidate_is_blocked_for_noise_and_disconnected_mechanics(self) -> None:
        report = PREFLIGHT.preflight(
            SCORES / "dry-tactile-item-docked.anchor.v1.json",
            SCORES / "dry-tactile-toggle-engaged.rejected.v1.json",
            BATCH54 / "anchor-dry-tactile-item-docked.wav",
            BATCH54 / "02-dry_tactile-toggle_engaged.wav",
            ROOT / ".codex/skills/timbre-system-sound-design/scripts/theme_engines_v3/dry_tactile_toggle.py",
        )
        self.assertFalse(report["passed"])
        self.assertTrue(
            {
                "sustained_primary_causal_body_uses_noise",
                "filtered_noise_masquerades_as_material",
                "mechanical_energy_disconnected",
            }.issubset(_codes(report))
        )
        self.assertEqual(
            report["diagnostics"]["engine_source"]["observed_noise_weight_milli_by_helper"],
            {"_detent": 1000, "_polymer_flex": 700},
        )

    def test_distinct_truthfully_bound_single_action_can_pass(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            engine = directory / "candidate_engine.py"
            engine.write_text(
                "def _state_body(channel):\n"
                "    return channel\n\n"
                "def render_candidate():\n"
                "    channel = []\n"
                "    return _state_body(channel)\n",
                encoding="utf-8",
            )
            candidate_wav = directory / "candidate.wav"
            _write_pcm24(candidate_wav)
            candidate_score = {
                "contract": "timbre_system_sound_event_score_v1",
                "theme_id": "clean_digital",
                "event_id": "verified_state_lock",
                "anchor_event_id": "data_sync_completed",
                "engine_render_function": "render_candidate",
                "engine_source_sha256": hashlib.sha256(engine.read_bytes()).hexdigest(),
                "phase_topology": "single_continuous_action",
                "phases": [
                    {
                        "phase_id": "state_lock",
                        "causal_role": "lock",
                        "source_kind": "mass_spring_state",
                        "source_role": "primary_causal_body",
                        "entry_behavior": "onset",
                        "material_motion": "continuous_locking_motion",
                        "state_model_id": "digital_lock_state",
                        "start_ms": 0,
                        "duration_ms": 500,
                        "noise_weight_milli": 0,
                        "render_functions": ["_state_body"],
                    }
                ],
                "transitions": [],
                "declared_topology_change_dimensions": [
                    "phase_count",
                    "phase_topology",
                    "source_mechanism",
                    "energy_transfer",
                    "material_motion",
                ],
                "frozen_noise_seed": None,
            }
            candidate_score_path = directory / "candidate-score.json"
            candidate_score_path.write_text(json.dumps(candidate_score), encoding="utf-8")
            report = PREFLIGHT.preflight(
                SCORES / "clean-digital-data-sync-completed.anchor.v1.json",
                candidate_score_path,
                BATCH54 / "anchor-clean-digital-data-sync-completed.wav",
                candidate_wav,
                engine,
            )
            self.assertTrue(report["passed"], report["errors"])
            self.assertEqual(report["errors"], [])

    def test_score_unknown_field_fails_closed(self) -> None:
        score = json.loads(
            (SCORES / "clean-digital-credential-verified.rejected.v1.json").read_text(encoding="utf-8")
        )
        score["future_field"] = True
        with self.assertRaisesRegex(PREFLIGHT.ScoreError, "unknown=\\['future_field'\\]"):
            PREFLIGHT.validate_score(score)


if __name__ == "__main__":
    unittest.main()
