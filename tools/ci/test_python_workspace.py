from __future__ import annotations

import pathlib
import tomllib
import unittest


ROOT = pathlib.Path(__file__).resolve().parents[2]
WORKERS = ("planner", "music", "sfx", "tts")


class PythonWorkspaceTest(unittest.TestCase):
    def test_worker_manifests_pin_python_and_remain_unbundled(self) -> None:
        for worker in WORKERS:
            manifest = ROOT / "workers" / worker / "pyproject.toml"
            with manifest.open("rb") as stream:
                document = tomllib.load(stream)
            self.assertEqual(document["project"]["requires-python"], "==3.11.15")
            self.assertFalse(document["tool"]["uv"]["package"])


if __name__ == "__main__":
    unittest.main()
