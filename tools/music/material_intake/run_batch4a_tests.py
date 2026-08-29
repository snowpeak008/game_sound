"""Zero-test-safe runner for the offline Batch 4A intake regression suite."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path


def main() -> int:
    workspace_root = Path(__file__).absolute().parents[3]
    sys.path.insert(0, str(workspace_root))
    suite = unittest.defaultTestLoader.discover(
        start_dir=str(workspace_root / "tests" / "python"),
        pattern="test_material_intake_batch4a.py",
    )
    count = suite.countTestCases()
    if count < 1:
        print("ERROR: Batch 4A intake discovery found 0 tests", file=sys.stderr)
        return 2
    print(f"Batch 4A intake discovery found {count} tests", file=sys.stderr)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
