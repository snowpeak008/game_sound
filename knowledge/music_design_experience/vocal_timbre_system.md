# Vocal Timbre System

ACE-Step vocal identity is caption-driven; Timbre does not expose a discrete
voice-bank ID. These controlled fragments describe a requested vocal character
without promising a specific person or imitating a named singer.

Every non-instrumental template requires `lmThinking=true`. The fragments affect
caption and lyrics planning only; they never introduce model/runtime fields.

## Classification Dimensions

### Perceived voice / register

- `male_low`: low male/baritone character, grounded chest resonance.
- `male_high`: high male/tenor character, agile upper register.
- `female_low`: low female/alto character, rounded lower register.
- `female_high`: high female/soprano character, bright upper register.
- `child_light`: light youthful child vocal; use only when explicitly requested.
- `androgynous_mid`: neutral mid-register character without inferred gender.
- `mixed_choir`: blended group voices rather than a foreground individual.

These are prompt descriptors, not biometric or identity claims. When the request
does not specify gender/register, default to `androgynous_mid` or omit that axis.

### Delivery / style

- `natural_pop`: direct phrasing, clear diction, controlled vibrato.
- `intimate_folk`: close, unforced delivery with conversational phrasing.
- `classical_operatic`: supported classical tone and sustained vowels; only when
  opera/classical singing is explicit.
- `rhythmic_rap`: speech-rhythmic flow, precise consonants, stable pocket; actual
  words are required, so this is expert-mode only.
- `breathy_intimate`: restrained breath and soft attack, never inaudible whisper.
- `power_belt`: controlled strong chest/mix voice at the climax, not full-track
  shouting.
- `chant`: compact repeated phrases or vowels, collective rhythmic delivery.
- `wordless_choir`: blended `ah`/`ooh` lines serving the arrangement.

### Texture / emotion modifiers

- `warm`: rounded and affectionate.
- `clear`: focused diction and low masking.
- `raspy`: controlled grain; avoid harsh distortion.
- `airy`: light upper harmonics and spacious delivery.
- `resonant`: stable body and sustained tone.
- `fragile`: restrained, vulnerable, with expressive pauses.
- `determined`: firm onset and forward intent.
- `tearful_edge`: stronger chorus with a choked emotional edge while intelligible.

Use at most one register, one delivery, and two compatible modifiers. Do not
stack contradictory directions such as fragile whisper plus constant power belt.

## Reusable Template Table

`Lyrics fragment` is the safe wordless/simple-mode structure. Expert mode may
replace it with user-requested actual lyrics while preserving the timbre fragment.

| ID | Simple mode | Caption fragment | Lyrics fragment | Strong style matches |
|---|---:|---|---|---|
| `instrumental` | yes | `instrumental, no vocals, no choir` | Use the selected genre's instrumental tags | All instrumental playbooks |
| `choir_mixed` | yes | `resonant mixed wordless choir, blended ah and ooh vowels, controlled ensemble dynamics` | `[Intro][Build][Chorus]Ah ah[Climax]Ah ooh ah[Outro]Ooh` | Epic, ambient, film/game, anthem |
| `female_warm_mid` | yes | `warm intimate female mid-register lead vocal, natural phrasing, clear diction, affectionate rounded tone` | `[Intro]Mmm[Verse]Ah ah[Chorus]Oh ah oh[Outro]Mmm` | Pop, folk, jazz lounge |
| `female_breathy_fragile` | yes | `restrained breathy female lead vocal, intimate close delivery, fragile phrasing, clear intelligible tone` | `[Intro]Mmm[Verse]Ooh[Chorus]Ah oh ah[Outro]Ooh` | Breakup pop, lo-fi, ambient |
| `female_clear_high` | yes | `clear high female lead vocal, bright focused upper register, agile phrasing, controlled vibrato` | `[Intro][Verse]La la[Chorus]Ah la ah[Final Chorus]Ah ah la[Outro]Ooh` | Bright pop, electronic, anthem |
| `male_warm_low` | yes | `warm low male lead vocal, grounded baritone character, resonant chest tone, clear unforced diction` | `[Intro]Mmm[Verse]Oh oh[Chorus]Ah oh ah[Outro]Mmm` | Folk, rock, cinematic lament |
| `male_clear_high` | yes | `clear high male lead vocal, agile tenor character, focused upper register, direct natural phrasing` | `[Intro][Verse]Oh[Chorus]Oh ah oh[Final Chorus]Ah oh ah[Outro]Oh` | Pop, rock, anthem |
| `androgynous_airy` | yes | `airy androgynous mid-register lead vocal, neutral tone, soft clean attack, spacious restrained delivery` | `[Intro]Ooh[Drift]Mmm[Expansion]Ah ooh[Outro]Ooh` | Ambient, lo-fi, electronic |
| `power_belt` | yes | `powerful clear mid-register lead vocal, controlled belting reserved for the chorus, firm onset, intelligible emotional peak` | `[Intro][Verse]Oh[Build]Oh oh[Chorus]Ah oh ah[Climax]Ah ah oh[Outro]Oh` | Rock, epic anthem, stadium pop |
| `rhythmic_chant` | yes | `rhythmic group chant, precise unison attacks, compact repeated vowels, energetic call-and-response` | `[Intro]Hey[Build]Hey oh[Chorus]Hey hey oh[Break]Oh[Final Chorus]Hey oh hey` | EDM, rock, anthem, Chinese fusion |
| `rhythmic_rap` | no | `rhythmic rap lead, precise consonants, steady pocket, direct speech-like flow, minimal sung ornament` | Actual user-requested lyrics with `[Verse]`/`[Hook]`; no placeholder rap text | Hip-hop/electronic/pop fusion |
| `classical_operatic` | no | `supported classical operatic lead vocal, resonant sustained tone, controlled vibrato, formal dramatic phrasing` | Actual requested text or wordless `[Aria]Ah...`; expert review required | Orchestral, film score |
| `child_light` | no | `light youthful child vocal, clear simple phrasing, gentle unforced tone, no adult-style belting` | Explicitly requested short words/vowels; expert review required | Family/game, gentle folk |

## Mapping Rules

1. Honor an explicit register/delivery/texture request when dimensions are
   compatible.
2. If only a mood is given, do not infer gender. Use the style playbook's default
   match or `androgynous_mid`.
3. Map “沙哑” to controlled `raspy`, never distorted/noisy vocals. Map “气声/耳语”
   to `breathy_intimate` while retaining intelligibility.
4. Map “力量/爆发” to `power_belt` at chorus/climax only. Do not request constant
   belting.
5. Choir, chant, humming, rap, and wordless vowels are all vocal paths and must
   enable LM/thinking.
6. Never infer or emit a named singer, voice clone, speaker ID, model ID, or
   provider/runtime control.

## Known Evidence Boundary

Warm female, restrained breathy female, clear lead, group backing chant, and
mixed choir wording are anchored in local presets and source-stage recipes.
The remaining controlled combinations are conservative playbook projections and
must not be described as timbre-verified until a later human listening batch.
