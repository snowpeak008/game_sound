# Batch 4A material intake registry

`material-source-registry.v1.json` is a versioned, closed allowlist of research
metadata. It is not a downloader. Every real entry is deliberately
`candidate_only`, `not_acquired`, and `inspection_only`; every acquisition
policy is disabled because no archive hash, archive root layout, or local
license snapshot has been pinned. CC-BY research rows also retain incomplete,
explicitly non-authorizing attribution metadata; no author fact was invented.

The registry includes CC0/CC-BY research candidates plus blocked negative
records for NC, GPL, share-alike, custom, and unknown-rights sources. A future,
separately authorized intake batch must add a fixed archive receipt, SHA-256,
root layout, local license snapshot, and rights review before an entry can be
enabled. Intake v1 narrows auditable sample containers to WAV; FLAC/OGG require
a later separately reviewed parser extension. This directory must never contain
samples or downloaded archives.

The offline implementation is in `tools/music/material_intake/`. It only
accepts a registry-selected chunk stream and promotes only to the fixed ignored
`workers/instrument-render/vendor/` tree after inspection. It does not expose a
CLI URL, credentials, headers, proxy, raw archive bytes, output root, archive
script, or network implementation. The stream boundary receives the tool-owned
hard overall deadline and cancellation callback, and the core enforces a
128-KiB chunk ceiling plus the per-source total byte ceiling while hashing.

The strict registry schema makes CC0 obligations explicitly false, CC-BY
obligations explicitly true, blocked/unknown rows non-enabled, and any enabled
CC-BY row dependent on complete structured attribution. All current CC-BY rows
remain incomplete and disabled, so these research facts authorize nothing.
