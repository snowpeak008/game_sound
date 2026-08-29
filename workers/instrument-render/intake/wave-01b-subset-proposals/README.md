# Wave 01B archive inspection proposals

This directory is the closed output set of the Batch 4A Wave 01B offline,
read-only archive inspector. It is not a vendor directory, an acquisition
receipt, or an approval to use any material.

The managed-directory contract is deliberately closed:

- this exact-case `README.md` is required and has a frozen byte identity;
- it must remain a regular, non-link, non-reparse file;
- every other entry must be one canonical proposal for one of the six frozen
  source IDs;
- each frozen source may have at most one current proposal identity;
- unknown, case-variant, duplicate, stage, directory, link, reparse, special,
  missing, or modified entries block publication and idempotence.

The README is never created, repaired, replaced, or deleted by the production
writer. A missing or changed README blocks publication before any owned stage
or final proposal is written. Precommit and closed-directory rescans enforce
the same condition.

Every proposal is a deterministic record for one frozen source ID and its
exact SHA-named quarantine ZIP. It records only streaming inspection facts:
directory metadata, entry classification, bounded SFZ/WAV closure facts,
license evidence, ancillary metadata, unsupported runtime dependencies, and
blockers. No ZIP member is extracted, no source is admitted, and no audio,
worker, renderer, model, or network action is performed.

Repair-03 keeps unsupported non-WAV relations in two closed evidence layers.
Parser-verified relations remain distinct from bounded raw lexical evidence.
Raw evidence may retain only strict static literals and exact, fixed-base
include-context proofs; it is evidence-only and never widens the runtime SFZ
parser or makes FLAC runtime-ready. Raw, accepted, and rejected ZIP central
directory facts remain separately counted and semantically closed.

The Repair-03 lexer supplies one bounded physical/logical-line token stream to
both include-context and raw-sample evidence. Comments, scripts, directives,
quoted values, escapes, continuations, LF, CRLF, and bare CR share one state
machine and fail closed when their boundary is uncertain. Parser relations,
patches, evidence, raw root layout, canonical status/next-step priority, and
the complete managed output directory remain bidirectionally validated.
Proposal publication uses an owned verified stage, atomic no-replace commit,
source-pin rechecks, and closed-directory rescan.

The optional GUI-sidecar representation is deliberately canonical:

- A source with one or more accepted `Resources/pictures/*.txt` GUI sidecars
  contains a non-empty `excluded_ancillary.gui_sidecar_txt` array and its paired
  `unpaired_gui_sidecar_count`.
- A source with no such sidecars omits both fields. An empty array is invalid;
  it is not equivalent to omission.

Only Swirly has the paired non-empty sidecar fields. All six current proposals
must remain blocked and carry explicit non-claims. A separate independent
reviewer must evaluate them before any later task can consider pinning or
promotion.
