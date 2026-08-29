"""Private, test-only adapters for the Batch 4A intake core.

Nothing in the production package initializer imports this module.  It exists
solely so tiny self-made archives can exercise the exact production stream,
inspection, rights, validation, and promotion core under a system temp root.
"""

from __future__ import annotations

import time
import threading
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable, Mapping

from .intake import (
    MATERIAL_CODES,
    MaterialIntakeError,
    _intake_core,
    _recover_owned_staging_core,
)


@dataclass(frozen=True)
class _MemoryArchiveStreamAdapter:
    archives_by_source_id: Mapping[str, bytes]
    chunk_size: int = 97

    def iter_archive_chunks(
        self,
        source_id: str,
        *,
        deadline_monotonic: float,
        cancel_event: threading.Event,
    ) -> Iterable[bytes]:
        try:
            archive = self.archives_by_source_id[source_id]
        except KeyError as error:
            raise MaterialIntakeError(
                MATERIAL_CODES["SOURCE_NOT_ALLOWLISTED"],
                "source_id",
                "Use a source ID present in the private fixture registry.",
            ) from error
        if not isinstance(self.chunk_size, int) or self.chunk_size < 1:
            raise ValueError("test chunk_size must be positive")
        for offset in range(0, len(archive), self.chunk_size):
            if cancel_event.is_set() or time.monotonic() >= deadline_monotonic:
                # The core owns stable error mapping; stop promptly at the
                # adapter boundary and let its adjacent abort check classify.
                break
            yield archive[offset:offset + self.chunk_size]


def _intake_for_test(
    *,
    registry,
    source_id: str,
    adapter,
    vendor_root: Path,
    obtained_at: str,
    cancel_event: threading.Event | None = None,
    deadline_monotonic: float | None = None,
):
    return _intake_core(
        registry=registry,
        source_id=source_id,
        adapter=adapter,
        vendor_root=vendor_root,
        obtained_at=obtained_at,
        operator_kind="local_fixture",
        cancel_event=cancel_event if cancel_event is not None else threading.Event(),
        deadline_monotonic=deadline_monotonic if deadline_monotonic is not None else time.monotonic() + 30.0,
    )


def _recover_for_test(*, registry, vendor_root: Path):
    return _recover_owned_staging_core(registry=registry, vendor_root=vendor_root)
