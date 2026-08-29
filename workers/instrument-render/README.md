# SFZ Instrument Render Wrapper

This directory contains the standalone instrument-track palette and renderer.
It remains outside Tauri and the product generation infrastructure.

## Boundary

- Input: an `instrument_id` from `instrument-map.csv` plus a MIDI file.
- Output: one 48 kHz stem WAV through `sfizz_render`.
- Allowed purpose: group, bed, layer, or mixed accent in a larger arrangement.
- Forbidden purpose: exposed sustained solo performance.
- Every active mapping has a matching approved library row in
  `license-inventory.csv`; empty or unknown license data blocks activation.
- Downloaded vendor data is ignored by Git. Each vendor directory retains its
  upstream `LICENSE` and/or license-bearing README.
- SSO is restricted to the Mixed Chorus patch and its sample closure.
- The official VCSL SFZ branch has no guitar patch, so guitar remains pending;
  no similar instrument or unclear-license substitute is used.

## Catalogs

`instrument-map.csv` columns:

- `instrument_id`: stable CLI/product-facing ID.
- `instrument_family`: keyboard, plucked, strings_section, brass_section, etc.
- `library_name`: exact local library name.
- `sfz_path`: absolute path or a path relative to the CSV file.
- `intended_role`: one of `group`, `bed`, `layer`, `mixed_accent`.

`license-inventory.csv` columns are the W1-required instrument family, library
name, license, and source. Empty or unknown license data must block catalog
activation; the wrapper never infers rights.

## Usage

List the currently mapped instruments:

```powershell
python workers/instrument-render/sfizz_render.py --list-instruments
```

After an approved mapping is populated:

```powershell
python workers/instrument-render/sfizz_render.py `
  --instrument-id strings-section `
  --midi D:\path\arrangement.mid `
  --output D:\path\stems\strings-section.wav
```

Use `--dry-run` to inspect the argv without invoking sfizz. Existing outputs are
not replaced unless `--force` is explicit. Rendering uses a temporary adjacent
WAV, verifies its RIFF/WAVE header and non-empty payload, then atomically promotes
it to the requested output.

Build the deterministic group/bed demo MIDI files and render the complete
catalog at 48 kHz:

```powershell
python workers/instrument-render/render_demos.py
```

The resulting `demos/manifest.json` binds every mapped instrument to its MIDI,
WAV, render log, support context, byte count, and SHA-256. The clips are chord
beds, repeated dyad textures, rhythm layers, or transition swells; none contains
an exposed solo melody.

## Batch 6 Enriched Presentation Demos

Render the fuller arrangement and ensemble comparison set with the existing
catalog only:

```powershell
python workers/instrument-render/render_enriched_demos.py
```

Use `--force` only when intentionally rebuilding the same generated set. The
renderer creates:

- `demos-v2/`: 16 mapped instruments, each with enriched MIDI, a stereo PCM24
  dry WAV, a matched wet WAV, an sfizz log, and a manifest with arrangement,
  velocity/layer, stereo, reverb, metrics, hashes, and v1 comparison data.
- `ensemble-demos/`: warm, epic, and atmospheric layered scenes. Each scene
  retains its dedicated MIDI and mix-ready dry stems plus a balanced stereo dry
  mix and a shared-space wet mix.

Post-processing uses `pedalboard.Reverb` 0.9.24's algorithmic FreeVerb-style
reverb. It uses no convolution IR. Stereo widening preserves the mono sum and
caps side energy when a source sample is already unusually wide. The renderer
does not access AceStep/GPU, product infrastructure/DTOs, vocal workers, or the
network.

## Current Runtime Default

The wrapper defaults to the retained extracted spike runtime at
`spike/instrument-track-v2/vendor/sfizz-1.2.3-win64/bin/Release/sfizz_render.exe`.
`--sfizz` may point to another already-approved local executable. It does not
download or install one.
