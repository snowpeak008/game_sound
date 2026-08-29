from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "tools/sfx/finalize_model_generated_sfx_round_b_execution.py"


def test_batch86_combined_round_b_keeps_one_failure_in_fixed_denominator(tmp_path: Path) -> None:
    output = tmp_path / "combined"
    result = subprocess.run(
        [sys.executable, "-B", str(TOOL), "--output-root", str(output)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    value = json.loads((output / "execution-manifest.json").read_text(encoding="utf-8"))
    assert value["expectedSlotCount"] == value["observedSlotCount"] == 24
    assert value["technicalCompleteCount"] == 23
    assert value["failedNonRetryableCount"] == 1
    failed = [row for row in value["slots"] if row["status"] == "failed_non_retryable"]
    assert len(failed) == 1
    assert failed[0]["slotId"] == "slot_round_b_medium_dismiss_t4"
    assert failed[0]["humanHighQualityPass"] is False
    assert failed[0]["retryAllowed"] is False
    assert len({(row["taskId"], row["trialIndex"]) for row in value["slots"]}) == 24
