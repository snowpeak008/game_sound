# Generation Layer Playbook Contract

This contract defines how simple presets, expert translation, and a future local
music director may consume the playbooks. The Markdown remains human-readable;
the stable identifiers and projection rules are the interface.

## Selection

1. Normalize the user request without adding a named artist, protected song, or
   unsupported instrument promise.
2. Select exactly one primary playbook ID from the catalog in `INDEX.md`.
3. Optionally select one secondary playbook only for a requested fusion. The
   primary playbook owns form and rhythm; the secondary contributes at most
   instrumentation color or production character.
4. Record whether the requested combination is evidence `A` or `B`. Evidence `B`
   must remain a candidate needing human listening; generation cannot promote it
   to quality-approved.

## Projection

The consumer derives an existing `MusicGenerationParams` projection:

| Input decision | Projection |
|---|---|
| Style, ensemble, texture, emotion, vocal timbre, mix | Concise English `prompt` under 512 characters |
| Form and phrase roles | Bracketed `lyrics` section tags, plus requested words/vocalises |
| Vocal absent | `instrumental=true`, `lmThinking=false` |
| Any vocal/choir/chant/humming/rap/lyrics | `instrumental=false`, `lmThinking=true` |
| Tempo/key suggestion | Existing `bpm` and `key` fields |
| Quality baseline | Existing `steps=64`, `guidance=8` |

The generation layer must not add a second DTO or bypass `validate()`. Unknown
fields remain rejected by the existing `deny_unknown_fields` boundary.

## Caption Assembly

Assemble comma-separated fragments in this order:

```text
genre/subgenre,
core instruments and texture,
rhythm/tempo feel,
emotion and section arc,
vocal timbre when requested,
production/mix constraints
```

- Prefer one precise term per role over adjective piles.
- Keep the finished caption under 512 Unicode characters.
- Add a vocal fragment from `vocal_timbre_system.md` only when the request calls
  for a vocal path.
- Never place lyrics, system commands, runtime parameters, filesystem paths, or
  provider/model names in the caption.

## Lyrics / Structure Assembly

- Instrumental requests use contiguous bracketed section tags; descriptions stay
  inside the tags.
- Actual songs preserve the requested language, theme, viewpoint, and supplied
  wording. The system does not silently translate lyrics.
- Wordless vocal requests use short vowel/phoneme lines under suitable tags.
- Section count and lyric line count must fit tempo, phrase length, and duration.
- Tags define musical roles, not exact second-level model control. Exact assembly
  boundaries belong to `MusicDesignPlan` and integer sample frames.

## Runtime And Safety Boundary

- Music is sft-only; turbo is never selected.
- Vocal paths require LM/thinking; instrumental paths do not.
- GPU VAE is enforced below this layer.
- The consumer must never emit or accept model/provider/device, DiT, turbo, VAE,
  offload, quantization, or filesystem controls from playbook text.
- A future SFZ render can add only a group/bed/mix layer. It cannot turn any
  playbook's melody role into an exposed real-instrument solo.

## Deterministic Fallback

If no playbook matches cleanly, do not invent a new style contract. Choose the
closest primary playbook, record the mismatch as evidence `B`, keep the user's
explicit constraints, and require a listening pass. If two playbooks conflict
on form or rhythm, stop and ask for a primary style rather than merging both.
