from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
SHARED = ROOT / "workers" / "shared"
sys.path.insert(0, str(SHARED))


def load_worker():
    spec = importlib.util.spec_from_file_location("timbre_sfx_worker", ROOT / "workers" / "sfx" / "worker.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class SfxWorkerMasteringContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.worker = load_worker()

    def model_root(self, root: Path) -> Path:
        model_root = root / "model"
        (model_root / "t5gemma-b-b-ul2").mkdir(parents=True, exist_ok=True)
        for path in (
            model_root / "model_config.json",
            model_root / "model.safetensors",
            model_root / "t5gemma-b-b-ul2" / "model.safetensors",
        ):
            path.write_bytes(b"{}")
        return model_root

    def job(self, root: Path, *, profile: str = "ui_tonal_soft") -> dict:
        return {
            "schema_version": "1.0.0",
            "job_id": "sfx-worker-contract",
            "engine": "stable_audio_3",
            "output_path": str((root / "result.wav").resolve()),
            "runtime": {"model_root": str(self.model_root(root).resolve()), "verify_model_hashes": False},
            "parameters": {
                "prompt": "short clean UI confirmation",
                "negative_prompt": "speech, music",
                "duration_seconds": 1.0,
                "seed": 61003,
                "steps": 8,
                "cfg_scale": 1.0,
                "mastering_profile": profile,
            },
        }

    def test_worker_requires_and_normalizes_explicit_profile(self) -> None:
        with tempfile.TemporaryDirectory(prefix="timbre-sfx-worker-mastering-") as directory:
            root = Path(directory)
            _, _, _, parameters, identity = self.worker.validate_job(
                self.job(root, profile="material_bright")
            )
            self.assertEqual(parameters["mastering_profile"], "material_bright")
            self.assertEqual(identity["model_variant"], "small-sfx")

    def test_worker_rejects_missing_unknown_and_extra_profile_fields_before_model_import(self) -> None:
        for mutation in ("missing", "unknown", "extra"):
            with self.subTest(mutation=mutation), tempfile.TemporaryDirectory(prefix="timbre-sfx-worker-mastering-") as directory:
                root = Path(directory)
                job = self.job(root)
                if mutation == "missing":
                    del job["parameters"]["mastering_profile"]
                elif mutation == "unknown":
                    job["parameters"]["mastering_profile"] = "infer_from_prompt"
                else:
                    job["parameters"]["eq_gain_db"] = 6
                with self.assertRaises(Exception):
                    self.worker.validate_job(job)

    def test_medium_provider_job_requires_manifest_bound_identity_and_exact_settings(self) -> None:
        with tempfile.TemporaryDirectory(prefix="timbre-sfx-medium-worker-") as directory:
            root = Path(directory)
            model_root = self.model_root(root)
            identity = {
                "schema_version": "1.0.0",
                "model_variant": "medium",
                "model_revision": "medium-fixture-revision",
                "runtime_revision": "runtime-fixture-revision",
                "model_sha256": "a" * 64,
                "text_encoder_sha256": "b" * 64,
            }
            (model_root / "timbre-model-identity.v1.json").write_text(
                json.dumps(identity), encoding="utf-8"
            )
            job = self.job(root, profile="magic_energy")
            job["engine"] = "sfx_provider"
            job["runtime"] = {
                "model_root": str(model_root.resolve()),
                "verify_model_hashes": False,
                "verified_pack_manifest_sha256": "c" * 64,
            }
            del job["parameters"]["steps"]
            del job["parameters"]["cfg_scale"]
            job["settings"] = {
                "provider_engine": "stable-audio-3",
                "model_variant": "medium",
                "steps": 30,
                "cfg_milli": 4500,
            }

            _, _, runtime, parameters, observed = self.worker.validate_job(job)
            self.assertEqual(runtime["verified_pack_manifest_sha256"], "c" * 64)
            self.assertEqual(parameters["steps"], 30)
            self.assertEqual(parameters["cfg_scale"], 4.5)
            self.assertEqual(observed["model_revision"], "medium-fixture-revision")
            self.assertEqual(observed["engine"], "sfx_provider")

            for mutation in ("missing_variant", "wrong_variant", "extra_setting", "bad_manifest"):
                changed = json.loads(json.dumps(job))
                if mutation == "missing_variant":
                    del changed["settings"]["model_variant"]
                elif mutation == "wrong_variant":
                    changed["settings"]["model_variant"] = "small-sfx"
                elif mutation == "extra_setting":
                    changed["settings"]["attention_backend"] = "automatic"
                else:
                    changed["runtime"]["verified_pack_manifest_sha256"] = "not-a-hash"
                with self.subTest(mutation=mutation), self.assertRaises(Exception):
                    self.worker.validate_job(changed)

    def test_worker_source_preserves_raw_and_audit_sidecars_and_has_no_network_path(self) -> None:
        source = (ROOT / "workers" / "sfx" / "worker.py").read_text(encoding="utf-8")
        self.assertIn(".raw.wav", source)
        self.assertIn(".mastering.json", source)
        self.assertIn("published_paths", source)
        self.assertIn("request_fingerprint", source)
        for forbidden in ("requests.", "urllib", "subprocess", "shell=True", "os.system"):
            self.assertNotIn(forbidden, source)

    def test_metric_wire_is_exact_camel_case(self) -> None:
        metrics = {
            "peak_dbfs": -4.0,
            "rms_dbfs": -20.0,
            "clip_sample_count": 0,
            "sub_bass_ratio": 0.1,
            "body_ratio": 0.5,
            "presence_ratio": 0.2,
            "harsh_band_ratio": 0.18,
            "harsh_center_hz": 1500.0,
            "dominant_frequency_hz": 700.0,
        }
        wire = self.worker._metrics_wire(metrics)
        self.assertEqual(
            set(wire),
            {
                "peakDbfs",
                "rmsDbfs",
                "clipSampleCount",
                "subBassRatio",
                "bodyRatio",
                "presenceRatio",
                "harshBandRatio",
                "harshCenterHz",
                "dominantFrequencyHz",
            },
        )
        self.assertEqual(json.dumps(wire, sort_keys=True).count("dbfs"), 0)


if __name__ == "__main__":
    unittest.main()
