# Future Product Integration Design (Not Implemented)

The first batch stops at a standalone wrapper. A later product integration may
expose an optional “real instrument layer” after the existing model-generated
music job succeeds.

## Proposed Flow

```text
validated music design / MIDI role
-> approved instrument_id
-> standalone sfizz render job
-> validate 48 kHz stem
-> align by integer sample frame
-> mix under the ACE-Step electronic/orchestral bed
-> normal render/export validation
```

## Mode Projection

- Simple mode: a preset may request an optional supported layer such as piano,
  plucked color, or a section ensemble. It never selects a path directly.
- Expert mode: natural language maps to an allowlisted `instrument_id` and a
  group/bed/layer role. The translator cannot emit filesystem paths.
- Music-director mode: `MusicDesignPlan` may describe a logical real-instrument
  support role. A later application service resolves that role through the same
  catalog and license gate.

## Required Gates Before Wiring

1. Every mapping has an approved license/source row and local hash/provenance.
2. Catalog and wrapper get a versioned schema/DTO boundary.
3. Tauri/application code passes an instrument ID, MIDI input, staging directory,
   and cancellation token; it never passes a user-built command string.
4. Output validation checks WAV format, 48 kHz sample rate, duration/alignment,
   cancellation cleanup, and atomic promotion.
5. Mix policy caps the layer as support and rejects exposed solo arrangements.

Selection/download and group-context demo rendering are intentionally left to
the second batch. No Tauri, infrastructure, provider, or runtime field is changed
here.
