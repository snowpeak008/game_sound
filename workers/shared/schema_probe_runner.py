from __future__ import annotations

import json
import pathlib
import sys

from generated.schema_probe import SchemaProbe


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("canonical fixture path is required")
    fixture = pathlib.Path(sys.argv[1])
    value = SchemaProbe.from_dict(json.loads(fixture.read_text(encoding="utf-8")))
    print(json.dumps(value.to_dict(), ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
