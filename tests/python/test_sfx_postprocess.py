from __future__ import annotations

import hashlib
import json
import math
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "workers" / "sfx" / "postprocess.py"


class SfxOfflinePostprocessTests(unittest.TestCase):
    def test_entry_is_model_independent_and_rejects_implicit_profile(self) -> None:
        source = SCRIPT.read_text(encoding="utf-8")
        for forbidden in ("StableAudio", "from_pretrained", "model_root", "checkpoint", "torch.cuda"):
            self.assertNotIn(forbidden, source)
        completed = subprocess.run(
            [sys.executable, str(SCRIPT), "--job", "-"],
            input=json.dumps(
                {
                    "schema_version": "1.0.0",
                    "operation_id": "postprocess-invalid-01",
                    "source_path": str((ROOT / "missing.wav").resolve()),
                    "output_path": str((ROOT / "missing-output.wav").resolve()),
                    "profile": "auto",
                }
            ).encode("utf-8"),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
        self.assertNotEqual(completed.returncode, 0)

    def test_existing_pcm24_source_is_preserved_and_profile_audit_is_closed(self) -> None:
        try:
            import numpy as np
            import soundfile as sf
            import torch  # noqa: F401
            import torchaudio  # noqa: F401
        except ImportError as error:
            self.skipTest(f"offline mastering dependencies unavailable: {error}")
        with tempfile.TemporaryDirectory(prefix="timbre-sfx-postprocess-") as temporary:
            root = Path(temporary)
            source = root / "source.wav"
            output = root / "mastered.wav"
            sample_rate = 48_000
            generator = random.Random(20260815)
            samples = np.array(
                [
                    0.12 * generator.uniform(-1.0, 1.0)
                    + 0.08 * math.sin(2.0 * math.pi * 400.0 * frame / sample_rate)
                    for frame in range(sample_rate)
                ],
                dtype=np.float32,
            )
            sf.write(source, samples, sample_rate, format="WAV", subtype="PCM_24")
            original = source.read_bytes()
            job = {
                "schema_version": "1.0.0",
                "operation_id": "postprocess-general-01",
                "source_path": str(source.resolve()),
                "output_path": str(output.resolve()),
                "profile": "general_transparent",
            }
            completed = subprocess.run(
                [sys.executable, str(SCRIPT), "--job", "-"],
                input=json.dumps(job).encode("utf-8"),
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
                timeout=120,
            )
            self.assertEqual(completed.returncode, 0, completed.stderr.decode("utf-8", errors="replace"))
            result = json.loads(completed.stdout)
            raw = Path(result["rawPath"])
            audit_path = Path(result["auditPath"])
            self.assertEqual(source.read_bytes(), original)
            self.assertEqual(raw.read_bytes(), original)
            self.assertEqual(result["rawSha256"], hashlib.sha256(original).hexdigest())
            self.assertEqual(result["profile"], "general_transparent")
            self.assertTrue(result["passed"])
            self.assertGreaterEqual(result["actionCount"], 3)
            audit = json.loads(audit_path.read_text(encoding="utf-8"))
            self.assertEqual(audit["engine"], "timbre_offline_postprocess")
            self.assertEqual(audit["model_revision"], "not_applicable")
            self.assertEqual(audit["raw_sha256"], result["rawSha256"])
            self.assertEqual(audit["mastered_sha256"], result["masteredSha256"])
            self.assertEqual(hashlib.sha256(audit_path.read_bytes()).hexdigest(), result["auditSha256"])


if __name__ == "__main__":
    unittest.main()
