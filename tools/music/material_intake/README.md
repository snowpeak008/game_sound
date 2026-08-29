# Offline material intake v1

This Batch 4A tool only processes a chunk stream selected by `source_id` from
the checked-in registry in `workers/instrument-render/intake/`. The production
entry derives exactly `workers/instrument-render/vendor/` from this managed
source workspace; it accepts no registry path, URL, archive path, raw archive
bytes, headers, credentials, proxy, command, or output root. It has no network
implementation and never executes archive content.

`ArchiveStreamAdapter.iter_archive_chunks` receives only the allowlisted
`source_id`, the tool-owned absolute monotonic deadline, and an exact
standard-library `threading.Event`. Arbitrary cancellation callbacks are not
accepted. A production adapter must apply that deadline to connect and each
blocking read. The core isolates adapter iteration in one daemon reader that
can publish at most one bounded chunk to `Queue(maxsize=1)`; only the main
thread owns the staging file. The main thread polls within the remaining
deadline, rejects empty or larger-than-128-KiB chunks, and hashes and counts
bytes directly into its marker-owned temporary file. A blocked adapter can at
most leave a daemon that holds no project file resource. The public entry uses
a fixed 300-second overall ceiling; callers cannot disable or extend it.

The first version supports ZIP only. Registry entries explicitly declare
`archive_format: "zip"`; tar, RAR, 7z, and unknown formats are rejected rather
than treated as compatible. The tool validates entry metadata before extraction,
uses a unique marker-owned staging directory, streams the archive to a newly
created bounded file, checks hashes and a local license snapshot, inspects a
strict static SFZ subset and every WAV with exact RIFF/RF64 closure, generates a
deterministic NOTICE draft, validates all seven JSON artifacts directly against
the checked-in schemas, then atomically promotes on the same volume. The same
mandatory deadline/cancel context is checked through ZIP extraction, SFZ and
WAV traversal, every file and canonical-JSON hash chunk, NOTICE/rights closure,
artifact serialization, existing-target verification, and immediately before
promotion.

The successful same-volume `os.rename(staging, destination)` is the promotion
commit point. The core performs its mandatory abort check immediately before
that call. Once rename succeeds, it returns `promoted=true`; a cancellation or
deadline first observed after commit cannot retroactively turn the committed,
complete target into an error. Existing-target idempotency checks remain
abortible because they create no new commit.

Production recovery is report-only. Error, cancellation, timeout, artifact
failure, and exact idempotent-retry paths retain marker-owned staging and report
only its relative name plus `cleanup_required`; malformed, foreign, linked, or
unknown directories are reported separately as `retained_unknown`. This module
contains no recursive deletion path. Automatic cleanup may return only after a
separate review approves a native handle/file-ID-bound implementation that
cannot swap the verified directory object before deletion.

The v1 WAV subset is uncompressed integer PCM with a 16-byte `fmt ` chunk and
8/16/24/32-bit aligned frames. Float, extensible, codec-compressed, or otherwise
ambiguous WAV subtypes fail closed for a later parser review.

The registry schema and the Python validator share those checked-in schemas as
their source of bounds. CC0, CC-BY, and blocked/unknown policy combinations are
conditional schema constraints; enabled CC-BY rows additionally require every
structured attribution field. Registry-entry SHA-256 covers all source,
acquisition, license, attribution, obligation, layout, limit, format, and pin
fields and is closed through every generated receipt/report/lock. A changed
current entry is therefore a conflict, never an idempotent retry.

Temporary-root and in-memory-byte support lives only in the private
`_test_support.py` harness and is not exported by the production package.
The formal zero-test-safe Python entry is:

```powershell
python tools/music/material_intake/run_batch4a_tests.py
```

It performs the repository discovery equivalent to
`python -m unittest discover -s tests/python -p "test_material_intake_batch4a.py"`
but explicitly exits nonzero if `countTestCases()` is zero. Both commands must
report a nonzero test count. The future ProjectDocument
mapping contract is documented in `PROJECT_DOCUMENT_RIGHTS_BRIDGE.md`; this
batch does not write a ProjectDocument or claim that bridge ran.

All real registry candidates remain `not_acquired` and `inspection_only`. The
Python test uses a self-made in-memory ZIP only to verify safety and atomicity;
it does not make any candidate ready or change runtime readiness.

## Wave 01 official CC0 release probes

`acquisition_wave01.py` is a separate Phase A tool for exactly six frozen
GitHub release candidates.  Its checked-in
`workers/instrument-render/intake/material-acquisition-wave-01.v1.json`
contains the only accepted source IDs, owner/repository/tag/commit prefix and
exact release asset name.  Its public operations accept only a source ID; they
do not accept a URL, archive path, output root, headers, credentials, token,
proxy, or timeout override.

The metadata client only permits `api.github.com`; the initial download URL
only permits `github.com`; redirects are limited to five and use a closed list
of GitHub release-asset hosts.  It uses standard-library direct HTTPS with
certificate validation, no proxy configuration, no cookies and no auth.  The
only immutable request headers are the GitHub-required tool `User-Agent` and,
for metadata, its documented JSON `Accept` value; callers cannot add headers.
A bounded daemon reader lets the core stop at its overall deadline even if a
network read blocks.  Candidate ZIP bytes only enter ignored
`offline-cache/material-intake/quarantine/<source_id>/<sha256>.zip` through a
same-volume no-overwrite atomic publish.  Failed bytes remain as explicitly
non-final, never-resumed `.partial` files; the tool never recursively deletes
them or treats them as archives.  Final archives and retained partials both
consume the same fixed 12 GiB isolation budget.  A fixed, marker-checked
cross-process budget lock serializes that budget check with streaming, so
parallel CLI invocations cannot independently reserve the same capacity; a
stale or malformed lock is retained and fails closed.

Successful Phase A checks generate a strict, review-only pin proposal under
`workers/instrument-render/intake/wave-01-proposals/`.  It records archive
hash/bytes, central-directory facts, root and license proposals, but makes no
license, compatibility, quality, role or readiness claim.  Signed final
release URLs are not written to source control: their origin/path and a digest
of the exact URL are retained so temporary query credentials are not exposed.
The proposal remains `requires_independent_review`; Wave 01 never changes the
source registry's `enabled`, `acquired`, `ready`, or pin fields.
