# Wave 01 pin proposals

This directory contains only machine-generated, schema-valid **pin proposals**
for the frozen six official CC0 GitHub release candidates.  A proposal records
what a controlled probe observed; it never changes
`material-source-registry.v1.json`, never marks a source acquired or ready,
and is not a license, compatibility, audio-quality, role, or redistribution
approval.

Downloaded ZIP files live only below the ignored
`offline-cache/material-intake/quarantine/` tree.  Proposal names derive from
the closed source ID and archive SHA-256.  A changed archive for the same
source/tag is retained as a conflict proposal rather than overwriting the
previous observation.  Signed GitHub asset-query strings are deliberately not
written here: the proposal stores the final origin/path and a SHA-256 of the
exact URL, so temporary signed URLs cannot be reused from source control.
