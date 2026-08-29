# Genre And Arrangement Playbooks

These playbooks turn a style request into an executable caption, lyrics/section
map, and parameter baseline. They describe musical families rather than named
artists or protected songs. They are planning knowledge, not a claim that every
combination has passed human listening.

## Shared Execution Contract

- Music generation uses the approved **sft** profile. Turbo is never selected.
- Start from `steps=64` and `guidance=8`; keep the caption below 512 characters.
- Instrumental: `instrumental=true`, `lmThinking=false`, and structure tags only.
- Any singing, choir, chant, rap, humming, or vocal texture:
  `instrumental=false` and `lmThinking=true`.
- GPU VAE is a runtime invariant. Playbooks and translators must not emit VAE,
  model, device, offload, DiT, or provider fields.
- A real SFZ layer is optional support only: piano, plucked color, or section
  ensemble inside a mix. Never expose a free-SFZ instrument as a sustained solo.
- Evidence `A` means wording or structure comes directly from a local generated
  or source-stage recipe. Evidence `B` means a conservative combination of
  existing local recipes/notes and still needs a listening pass.

## 1. Orchestral / Epic

- **Evidence:** A — `epic-war-symphony`, the PX-081/PX-082 diagnostic lessons,
  and the existing cinematic-war playbook.
- **Use / target:** battle, sacrifice, heroic pressure, large-scale climax.
- **Ensemble / texture:** low-string ostinato and low brass establish pressure;
  marching snare and timpani add density; horn/trumpet and string sections widen
  the climax. A release keeps a quiet bed instead of dropping to silence.
- **Structure:** `[Intro - distant pressure][Build - ostinato and snare][Release - quiet bed remains][Rebuild - denser brass and drums][Climax - tragic heroic weight][Outro - exhausted resolve]`.
- **Caption recipe (<512):** `Epic cinematic orchestral battle score, low string ostinato, low brass and rising horn sections, marching snare, timpani and bass drum, tragic heroic pressure, two-stage escalation with a quiet but continuous release, wide dynamics, clear orchestral separation, powerful clean film-score mix`.
- **Parameters:** 76-118 BPM, minor/modal center, 4/4; baseline 64 steps,
  guidance 8, sft.
- **Instrumental / vocal:** default instrumental. For anthem or lament, add a
  mixed wordless choir or clear lead only at structural peaks and enable
  thinking.
- **Real layer:** good fit for piano punctuation, pizzicato pulse, and string or
  brass sections under the model mix; no cello, horn, or violin solo layer.
- **Vocal match:** resonant mixed choir, powerful clear mid-register lead, or
  grounded low male lead for solemn material.
- **Reject / repair:** reject long near-silence, one-drone forms, sudden impacts
  after silence, and climaxes created only by gain.

## 2. Pop

- **Evidence:** A — `party-reunion-60s-zh`, `love-after-separation-60s-zh`,
  `tonight-all-together-60s-zh`, and `umbrella-not-folded-60s-zh`.
- **Use / target:** direct hook, clear verse-to-chorus lift, approachable emotion.
- **Ensemble / texture:** drums, bass, piano/acoustic guitar or restrained synth
  bed occupy separate roles; verse stays intimate; chorus adds width, backing
  responses, and a memorable melodic hook.
- **Structure:** `[Intro - hook hint][Verse 1 - close and sparse][Pre-Chorus - lift][Chorus - full hook][Verse 2 - variation][Bridge - contrast][Final Chorus - widest return][Outro - hook tag]`.
- **Caption recipe (<512):** `Polished modern pop, tight drums and clean bass groove, warm piano and acoustic guitar support, intimate verse opening into a wide memorable chorus, direct emotional hook, natural phrasing, vocal clearly in front, controlled backing responses, clean non-muddy production`.
- **Parameters:** 70-126 BPM according to ballad vs upbeat intent, 4/4,
  major/minor matched to mood; baseline 64/8, sft.
- **Instrumental / vocal:** instrumental pop needs a lead motif in place of the
  lyric hook. Vocal pop uses actual sectioned lyrics and thinking; never ask the
  caption to invent runtime controls.
- **Real layer:** piano, clean plucked guitar, or light string section may reinforce
  the chorus inside the mix; never expose them alone for a long passage.
- **Vocal match:** warm mid female/male for intimate pop, clear high female/male
  for bright hooks, restrained breathy female for breakup ballads.
- **Reject / repair:** reject blurred consonants, low-mid crowding, a chorus no
  larger than the verse, or backing vocals masking the lead.

## 3. Folk / Acoustic

- **Evidence:** B — derived from the locally used warm acoustic-guitar/piano
  arrangement in `tonight-all-together` and the game-town instrumental recipe.
- **Use / target:** close storytelling, home, travel, memory, modest warmth.
- **Ensemble / texture:** acoustic guitar or piano pulse, warm bass, brushed/light
  percussion, optional restrained strings; preserve space around the lyric.
- **Structure:** `[Intro - acoustic motif][Verse 1 - story setup][Verse 2 - detail][Chorus - shared phrase][Bridge - reflective turn][Final Chorus - warm return][Outro - motif alone in mix]`.
- **Caption recipe (<512):** `Intimate contemporary folk, clean acoustic guitar and warm piano, light brushed percussion, gentle bass, restrained string bed, natural unhurried phrasing, close human storytelling, memorable simple refrain, warm room-like space, clear organic mix without dense low mids`.
- **Parameters:** 72-108 BPM, 3/4, 6/8, or relaxed 4/4; baseline 64/8, sft.
- **Instrumental / vocal:** instrumental uses a short recurring acoustic motif;
  sung storytelling uses thinking and lyrics with concrete images.
- **Real layer:** strong fit for quiet piano or plucked-guitar reinforcement and
  a soft string section, always underneath the whole arrangement.
- **Vocal match:** warm low male, warm mid female, neutral mid-register, or light
  breathy lead; avoid operatic weight unless explicitly requested.
- **Reject / repair:** reject arena-scale drums, excessive reverb, synthetic harsh
  leads, or busy fills that compete with the narrative.

## 4. Electronic / EDM

- **Evidence:** A — `heartbreak-electronic-60s-zh` and the Chinese stadium
  pop/EDM/rock recipe.
- **Use / target:** club propulsion, electronic emotion, a defined build/drop arc.
- **Ensemble / texture:** kick and bass relationship anchors the mix; crisp drums,
  pulsing analog bass, sidechained pads, and one hook synth each have clear space.
- **Structure:** `[Intro - filtered motif][Verse - restrained pulse][Build - rising density][Drop/Chorus - full hook][Break - emotional reset, no silence][Final Drop - variation][Outro - filtered release]`.
- **Caption recipe (<512):** `Modern electronic pop and EDM, strong clean kick-bass foundation, pulsing analog synth bass, soft sidechained pads, crisp drums, focused melodic hook, controlled build into an emotional drop, spacious but vocal-safe stereo image, no harsh noise, no muddy ambience, polished clean master`.
- **Parameters:** 112-132 BPM for dance/pop, slower only when requested; 4/4;
  baseline 64/8, sft.
- **Instrumental / vocal:** instrumental drop must carry a melodic identity, not
  only impact. Vocal version keeps the lead forward and uses thinking for every
  lyric/chant path.
- **Real layer:** optional piano chord attacks, plucked accents, or string-section
  lift; keep them blended behind the electronic foundation.
- **Vocal match:** clear high female/male for bright hooks, intimate breathy lead
  for melancholic electronic pop, rhythmic chant for festival responses.
- **Reject / repair:** reject distorted noise, cheerful production against grief,
  a silent break, or bright synths masking the vocal.

## 5. Lo-fi

- **Evidence:** B — combines the locally preferred sparse felt-piano/pizzicato
  clarity direction with the proven warm game-town loop structure.
- **Use / target:** study, quiet town, memory, low-distraction looping.
- **Ensemble / texture:** sparse felt piano or clean pluck, warm bass, soft dry
  drums, restrained pad; a small motif repeats with subtle voicing changes.
- **Structure:** `[Intro - filtered motif][A - settled groove][B - one new color][A2 - motif variation][Loop Exit - bar-aligned tail]`.
- **Caption recipe (<512):** `Warm lo-fi instrumental, sparse felt piano motif, clean muted pluck, soft dry drums, warm controlled bass, restrained tape-like texture, relaxed steady groove, subtle harmonic variation, cozy reflective mood, clear loop-friendly arrangement, no harsh hiss, no muddy low mids`.
- **Parameters:** 64-92 BPM, 4/4, compact phrase loops; baseline 64/8, sft.
- **Instrumental / vocal:** default instrumental. If the user explicitly requests
  humming or a soft topline, enable thinking and keep the vocal as a quiet layer.
- **Real layer:** excellent fit for piano or clean plucked reinforcement; use
  short ensemble phrases, never an exposed long performance.
- **Vocal match:** breathy intimate female/male, neutral soft mid-register, or
  quiet wordless humming.
- **Reject / repair:** reject constant vinyl noise, smeared attacks, over-busy
  percussion, or a loop boundary that exposes a hard tail cut.

## 6. Ambient

- **Evidence:** A/B — the shipped `ethereal-dreamscape` preset plus local lessons
  that quiet releases must not become broken near-silence.
- **Use / target:** exploration, dream, meditation, environmental underscore.
- **Ensemble / texture:** slowly evolving pads, glassy piano fragments, soft bowed
  sections, distant low bed, and sparse organic pulses; changes are timbral and
  harmonic rather than drum-led.
- **Structure:** `[Intro - establish air][Drift - slow color change][Expansion - widen register][Stillness - quiet bed remains][Return - motif reappears][Outro - seamless fade]`.
- **Caption recipe (<512):** `Ethereal cinematic ambient soundscape, slowly evolving synth pads, glassy piano fragments, soft bowed ensemble, distant low texture, sparse organic pulses, dreamlike suspended harmony, deep controlled space, continuous quiet bed, seamless transitions, immersive unobtrusive clean mix`.
- **Parameters:** 50-82 BPM or pulse-free phrasing, modal/ambiguous harmony;
  baseline 64/8, sft.
- **Instrumental / vocal:** default instrumental. A vocal version uses wordless
  airy choir/chant, thinking, and very sparse phrases rather than full pop lyrics.
- **Real layer:** piano fragments or soft string section can add definition under
  the soundscape; never place a dry solo against an empty bed.
- **Vocal match:** airy high female, neutral breathy voice, or mixed wordless choir.
- **Reject / repair:** reject multi-second accidental silence, piercing glass
  transients, constant undifferentiated pad, or reverb that destroys the motif.

## 7. Rock

- **Evidence:** B — constrained from the generated stadium EDM-rock arrangement
  and local pop hook/clarity rules; standalone rock still needs listening proof.
- **Use / target:** forward drive, rebellion, sports energy, band-scale climax.
- **Ensemble / texture:** drums and bass lead the pocket; rhythm guitars provide
  width; a compact melodic guitar figure answers the vocal without becoming an
  exposed long solo; chorus adds group responses.
- **Structure:** `[Intro - riff cue][Verse - tight band][Pre-Chorus - rising drums][Chorus - open guitars and hook][Bridge - half-time contrast][Final Chorus - group response][Outro - riff resolution]`.
- **Caption recipe (<512):** `Energetic modern rock, tight live-feel drums, punchy bass, wide rhythm guitars, compact melodic guitar hook, restrained verse building into an open singable chorus, determined emotional drive, clear vocal center, controlled cymbals, polished band mix without harsh distortion`.
- **Parameters:** 96-148 BPM, 4/4; baseline 64/8, sft.
- **Instrumental / vocal:** instrumental needs riff development and section
  contrast. Vocal rock uses thinking; belt only when the request calls for power.
- **Real layer:** piano accents or grouped string/brass support may reinforce a
  cinematic chorus; no exposed SFZ guitar or orchestral solo.
- **Vocal match:** raspy warm male/female for grit, clear high lead for anthem,
  controlled powerful belt for the final chorus.
- **Reject / repair:** reject fizzy distortion, cymbal wash over the hook, bass and
  guitars occupying one blurred band, or an unearned full-volume opening.

## 8. Chinese Fusion / Guofeng

- **Evidence:** A/B — Chinese World Cup anthem recipe (Chinese drums, dizi/suona
  accents) and its existing anti-imitation rules; quieter guofeng is derived and
  still requires audition.
- **Use / target:** Chinese cultural color in a modern song, game, or cinematic
  setting without presenting a museum-style imitation.
- **Ensemble / texture:** modern rhythm/harmony stays legible; Chinese percussion
  and plucked or wind colors appear as hooks/accents; ensemble strings or pads
  connect them to the production.
- **Structure:** `[Intro - plucked color and space][Verse - modern restrained bed][Pre-Chorus - percussion lift][Chorus - broad fusion hook][Bridge - call and response][Final Chorus - fullest ensemble][Outro - color motif]`.
- **Caption recipe (<512):** `Modern Chinese fusion, clear contemporary rhythm section, Chinese big drums, bright plucked-string colors, dizi-like hook accents, restrained suona-like impact color, warm ensemble strings, memorable pentatonic-leaning motif without quotation, emotional forward arc, spacious polished clean mix`.
- **Parameters:** 72-132 BPM by ballad/anthem intent, 4/4 or 6/8; baseline
  64/8, sft.
- **Instrumental / vocal:** instrumental emphasizes motif and timbral dialogue.
  Vocal version preserves requested Chinese language and uses thinking.
- **Real layer:** good fit for grouped plucked accents, piano support, or string
  section. Never expose a free-SFZ dizi/erhu-like instrument as a solo substitute.
- **Vocal match:** clear warm Mandarin lead, bright high anthem lead, or resonant
  mixed choir/chant for collective sections.
- **Reject / repair:** reject famous-melody imitation, named-artist targeting,
  token cultural sounds pasted over an unrelated mix, or wind accents masking lyrics.

## 9. Jazz / Lounge

- **Evidence:** B — derived from the locally generated cocktail/pop-funk recipe
  using clean bass groove, piano stabs, brushed/light drums, and tasteful brass.
- **Use / target:** cocktail gathering, understated city night, relaxed social
  sophistication.
- **Ensemble / texture:** upright/electric bass and brushed kit hold a readable
  pocket; piano comping and restrained brass responses leave space for melody.
- **Structure:** `[Intro - piano voicing][A - melody statement][A2 - light variation][B - harmonic contrast][A3 - ensemble return][Outro - compact tag]`.
- **Caption recipe (<512):** `Elegant modern jazz lounge, warm upright bass, brushed drums, clean piano comping, restrained brass responses, relaxed syncopated pocket, compact memorable melody, intimate cocktail-room warmth, tasteful harmonic color, natural dynamics, spacious clear mix without busy soloing`.
- **Parameters:** 78-126 BPM, swing or relaxed straight feel stated explicitly;
  baseline 64/8, sft.
- **Instrumental / vocal:** instrumental asks for an ensemble melody and response,
  not a long exposed solo. Vocal lounge uses thinking and economical lyric lines.
- **Real layer:** strong fit for piano comping, grouped brass color, or short
  plucked reinforcement under the model mix; no exposed SFZ improvisation.
- **Vocal match:** warm low female/male, intimate breathy mid-register, or clear
  restrained lead with natural phrasing.
- **Reject / repair:** reject busy soloing, over-quantized swing, loud brass that
  collapses intimacy, or low-mid mud around piano and bass.

## 10. Film / Game Score

- **Evidence:** A — cinematic presets, adaptive game translation notes, and the
  PX-081/PX-082 structure/assembly diagnostics.
- **Use / target:** scene arc, gameplay state, trailer shape, emotional underscore.
- **Ensemble / texture:** every layer has a dramatic role; motifs, register,
  density, percussion, and space change by section rather than volume alone.
- **Structure:** `[Setup - scene identity][Development - motif gains motion][Turn - new dramatic fact][Escalation - wider register and density][Payoff - emotional target][Tail - transition-safe release]`. For adaptive music, also define bar-aligned horizontal segments and vertical intensity roles.
- **Caption recipe (<512):** `Cinematic film and game score, clear recurring motif, role-separated orchestral and electronic layers, scene-led tension and release, section changes in rhythm register harmony and timbre, continuous quiet bed through transitions, wide controlled dynamics, bar-aligned transition-friendly ending, polished clean soundtrack mix`.
- **Parameters:** tempo/meter follow cue function; compute section lengths from
  bars and phrases; baseline 64/8, sft.
- **Instrumental / vocal:** default instrumental. Add vocal/choir only when it has
  a story function; any such path uses thinking.
- **Real layer:** piano, plucked accents, and orchestral sections are useful
  optional stems under an existing model score; no exposed solo stem.
- **Vocal match:** mixed choir for scale, airy voice for mystery, grounded low lead
  for lament, or powerful clear lead for title/anthem cues.
- **Reject / repair:** reject fake stems, arbitrary timestamp prose, flat intensity,
  hard gaps, and transitions that miss bar/phrase boundaries.

## Adaptive Translation Shared By All Styles

- **Horizontal:** short sections can resequence by game state.
- **Vertical:** store arrangement roles or intensity variants; do not call them
  isolated stems unless they are truly isolated audio.
- **Sync:** land transitions on explicit bars, phrases, or cue markers.
- **Export:** preserve section markers and transition notes for Unity MusicGraph.
