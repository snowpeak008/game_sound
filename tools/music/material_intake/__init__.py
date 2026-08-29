"""Offline Batch 4A material-intake framework.

This package intentionally exposes no network client, shell command, or public
output-path CLI. See :mod:`tools.music.material_intake.intake`.
"""

from .intake import (
    ArchiveStreamAdapter,
    MATERIAL_CODES,
    MaterialIntakeError,
    intake_source,
    load_registry,
    recover_owned_staging,
    validate_registry,
)

__all__ = [
    "ArchiveStreamAdapter",
    "MATERIAL_CODES",
    "MaterialIntakeError",
    "intake_source",
    "load_registry",
    "recover_owned_staging",
    "validate_registry",
]
