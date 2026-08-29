# Material rights to ProjectDocument bridge contract

This Batch 4A artifact freezes a future mapping contract only. Intake does not
open, mutate, or claim to have registered anything in a ProjectDocument.

Material identity and ProjectDocument identity are deliberately separate:

- `material-rights-<hash>` is a content-derived material rights record ID. It
  is never written into a ProjectDocument UUID field.
- `project_document.asset_id` and `project_document.rights_record_id` are lowercase
  RFC 4122 UUIDv5 values generated later by the local application layer inside
  the same atomic ProjectDocument transaction.
- The mapping must preserve the material rights record ID and SHA-256, canonical
  source SHA-256, registry-entry SHA-256, and file-manifest SHA-256. None may be
  replaced by only a UUID.

The frozen derivation is:

- asset namespace `7d362f8a-4282-5c98-9b15-266fb08e22f4`, name
  `material-asset:{canonical_source_sha256}`;
- rights namespace `b4b8a413-90b8-58bf-a7e5-44c4ed8875bd`, name
  `material-rights:{rights_record_sha256}`;
- algorithm RFC 4122 UUIDv5/SHA-1, mapping version
  `material-project-rights-bridge-v1`.

The future bridge must fail closed on any material, registry, or manifest hash
mismatch; malformed or incorrectly derived UUID; conflicting prior mapping;
unsupported ProjectDocument schema; or non-atomic ProjectDocument write. Its
typed shape is `schemas/music/material-project-rights-bridge.v1.schema.json`.
`mapping_status=proposed_not_applied` is the only status used by this batch's
contract fixture; no bridge execution or runtime readiness is implied.

The concrete mapping target is
`ProjectDocument.assets[asset_id].rights_record_id`. A complete minimal asset
must also satisfy the real ProjectDocument media hash, relative path, 48 kHz
sample rate, channel count, and frame-count contract. Batch 4A validates that
composition in Ajv but never opens or writes a ProjectDocument.

JSON Schema validates the typed UUID/hash shape but cannot prove a UUIDv5
digest relationship. Before changing a mapping to `application_mapped`, the
future application-layer bridge must recompute both UUIDs from the frozen
namespaces and exact hash-bearing names above, compare them byte-for-byte, and
perform the mapping and ProjectDocument write in one atomic transaction. A
schema-valid but incorrectly derived UUID therefore still fails closed.
