# Music Design Experience Pack

Last updated: 2026-08-06

This package is the local music-design knowledge base for model-led music
generation. It is not a replacement for ACE-Step or any future audio model.
Its job is to help an LLM turn a user's rough intent into a structured score
brief, then let the audio model generate the actual sound.

## Package Map

- `genre_playbooks.md`: ten unified style playbooks with arrangement, form,
  caption, lyrics tags, parameters, real-instrument layering, and vocal matches.
- `vocal_timbre_system.md`: controlled vocal-timbre dimensions and reusable
  caption/lyrics fragments for simple and expert modes.
- `generation_layer_contract.md`: rules for selecting and projecting a playbook
  into generation inputs without bypassing DTO validation.
- `music_director_contract.md`: structured planning object required before model
  generation and assembly.

## Playbook Catalog

| ID | Style family | Local evidence basis |
|---|---|---|
| `orchestral_epic` | Orchestral / epic | Direct epic/war presets and diagnostics |
| `pop` | Pop | Direct reunion and breakup vocal recipes |
| `folk_acoustic` | Folk / acoustic | Conservative combination of local acoustic recipes |
| `electronic_edm` | Electronic / EDM | Direct heartbreak electronic and stadium recipes |
| `lofi` | Lo-fi | Sparse-piano clarity and warm-loop recipes |
| `ambient` | Ambient | Existing dreamscape preset and continuity lessons |
| `rock` | Rock | Stadium EDM-rock plus local pop clarity rules |
| `chinese_fusion` | Chinese fusion / guofeng | Direct Chinese stadium color recipe |
| `jazz_lounge` | Jazz / lounge | Cocktail pop-funk instrumentation, conservatively narrowed |
| `film_game_score` | Film / game score | Cinematic presets and adaptive/assembly diagnostics |

Evidence labels in the playbook prevent untested combinations from being
presented as listening-proven. `A` is directly anchored in a local generated or
source-stage recipe; `B` is a conservative derivation that still needs audition.

## Source Policy

- Use open educational and official technical sources as learning material.
- Store concise original summaries, not copied book chapters or long excerpts.
- Prefer source links and short derived heuristics over verbatim quotations.
- Do not train, fine-tune, or ship a model on copyrighted books or commercial
  course material unless rights are separately approved.

Initial public sources reviewed:

- Open Music Theory: open-source interactive college-level theory textbook,
  CC BY-SA 4.0.
- Music Theory for the 21st-Century Classroom: open theory textbook covering
  rhythm, harmonic function, popular music form, phrases, texture, contrast,
  modulation, and related fundamentals.
- Audiokinetic Wwise documentation: interactive music segments, tracks,
  vertical and horizontal project structures, transitions and sync points.
- FMOD Studio documentation: transition regions, transition timelines,
  trigger conditions, quantization, referenced events, routing and buses.
- Local ACE-Step 1.5 documentation and code: text2music, repaint, cover,
  base-only lego/complete/extract, LM thinking, 8 GB model guidance.

## Core Decision

Future music quality work must be model-led:

1. The LLM designs a structured `MusicDesignPlan`.
2. ACE-Step generates the sound for sections, songs, or repair regions.
3. The app assembles, screens, compares, and repairs candidates.
4. Manual DSP synthesis is allowed only for diagnostic references, metronome
   guides, fades, gain, resampling, and technical edits. It must not be used as
   the final high-quality music source.

## Duration Rule

User duration is a range, not a hard artistic endpoint, unless the request
explicitly says strict timing is required.

The planner should derive the natural duration from:

- tempo and meter;
- phrase length;
- section count and repetition;
- tension/release curve;
- lyrics, if present;
- model capability limits and repair strategy.

Example: if the user says "about 5 minutes", the plan may choose 4:20, 5:10,
or 5:45 when that better serves the musical arc. The reason must be recorded.

## Two Generation Routes

### Route A: Model Sections + Manual Assembly

Use this first when the model can create good 30-90 second sections but fails
on long one-pass structure.

Flow:

```text
User intent
-> MusicDesignPlan
-> SectionModelCall[]
-> generate candidates per section
-> objective screening
-> selected sections
-> sample-frame assembly with crossfades
-> listening pack
```

### Route B: Model Sections + Assembly + Model Repaint

Use this when assembly is musically promising but transitions, gaps, or a
specific section still sound broken.

Flow:

```text
Route A assembly
-> detect bad region or transition
-> ACE-Step repaint/continuation with source audio context
-> replace only the failed region
-> re-check alignment and objective metrics
-> listening pack
```

This route must preserve alignment. Repaint can only promote a derived revision
when the repaired WAV keeps sample-rate, frame count, marker positions, and
section boundaries consistent with the plan.

## Planner Responsibilities

The LLM planner must output structured decisions, not only prose:

- natural duration and user-range handling;
- form and section map;
- tension/intensity curve;
- tempo, meter and key plan;
- melody/motif targets;
- harmonic palette;
- arrangement roles by section;
- target instruments/timbres;
- negative constraints;
- model-call plan;
- repair plan;
- objective screening expectations;
- human listening checklist.

See `music_director_contract.md` for the required shape.

## Current Generation Invariants

- Music always uses the approved **sft** profile; turbo is prohibited.
- Every vocal path, including choir, chant, humming, rap, and sung lyrics, uses
  LM/thinking. Instrumental generation does not request thinking.
- VAE execution remains on GPU. This is a runtime invariant, not a playbook or
  translation output field.
- Presets and expert translation may emit only validated application DTO fields.
  They never emit model/provider/device/DiT/turbo/VAE/offload controls.
- Real SFZ instruments are support layers inside a mix: piano, plucked color, or
  section ensemble. They are never exposed as sustained solo tracks.

Historical capability probes remain in `knowledge/ai_memory/`; they do not
override these current product constraints.
