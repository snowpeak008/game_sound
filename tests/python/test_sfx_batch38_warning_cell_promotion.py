from __future__ import annotations

from pathlib import Path
import shutil
import sys

import pytest


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.sfx.verify_system_interaction_warning_cell_promotion import (  # noqa: E402
    EXPECTED_AUDIO_SHA256,
    EXPECTED_SCOPE_SHA256,
    RUN_A,
    RUN_B,
    verify,
)


def test_warning_production_is_byte_exact_to_the_single_reviewed_candidate() -> None:
    report = verify()
    assert report == {
        "schema_version": "1.0.0",
        "status": "passed",
        "event_id": "warning",
        "style_id": "neutral_clear--balanced",
        "audio_sha256": EXPECTED_AUDIO_SHA256,
        "cross_style_semantic_scope_payload_sha256": EXPECTED_SCOPE_SHA256,
        "byte_stable": True,
        "reviewed_candidate_exact": True,
        "qualified_style_count": 1,
        "unlisted_warning_styles_qualified": False,
        "machine_scores_can_promote": False,
        "qualification_granted": True,
    }


def test_warning_promotion_rejects_production_audio_tamper(tmp_path: Path) -> None:
    run_a = tmp_path / "run-a"
    run_b = tmp_path / "run-b"
    shutil.copytree(RUN_A, run_a)
    shutil.copytree(RUN_B, run_b)
    target = run_b / "01-warning-neutral.wav"
    payload = bytearray(target.read_bytes())
    payload[-1] ^= 1
    target.write_bytes(payload)
    with pytest.raises(ValueError, match="production bytes differ"):
        verify(run_a, run_b)
