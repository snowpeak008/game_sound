# Music Director Contract

This contract defines what the LLM music director must produce before the audio
model is called.

## Output Object

```json
{
  "schema_version": "music_design_plan.v1",
  "title": "working title",
  "user_intent": {
    "summary": "short normalized request",
    "target_duration_range_seconds": [240, 360],
    "strict_duration": false,
    "lyrics_required": false,
    "instrumental": true
  },
  "duration_decision": {
    "natural_duration_seconds": 318,
    "reason": "chosen from phrase count, escalation curve, and final release length"
  },
  "global_music": {
    "style_family": "cinematic war score",
    "bpm_plan": [{"section_id": "intro", "bpm": 76}],
    "meter": "4/4",
    "key_plan": [{"section_id": "intro", "key": "D minor"}],
    "core_motif": "short description of interval/rhythm contour",
    "negative_constraints": ["no long silence", "no single-instrument drone-only output"]
  },
  "sections": [
    {
      "id": "intro",
      "function": "exposition",
      "duration_seconds": 42,
      "bar_count": 16,
      "intensity": 0.22,
      "emotional_target": "distant threat",
      "arrangement_targets": ["low strings", "soft frame drum", "distant brass"],
      "must_change_from_previous": [],
      "model_prompt": "ACE-Step-ready section prompt",
      "model_negative_prompt": "distortion, clipping, empty silence",
      "candidate_count": 4
    }
  ],
  "assembly": {
    "route": "model_sections_manual_assembly",
    "transition_policy": "bar-aligned crossfade or model repaint",
    "crossfade_seconds": 1.5,
    "preserve_markers": true
  },
  "repair_policy": {
    "enable_model_repaint": true,
    "repaint_window_seconds": [3, 90],
    "repair_triggers": ["near_silence_gap", "broken_transition", "distorted_transient"]
  },
  "screening": {
    "objective_reject": ["near_silence_gap_gt_3s", "digital_clipping", "wrong_mode"],
    "rank_hints": ["section_contrast", "spectral_diversity", "onset_density_curve"]
  },
  "human_listening_checklist": [
    "Does the first minute establish a clear musical idea?",
    "Does each section change more than volume?",
    "Does the ending satisfy the emotional target?"
  ]
}
```

## Rules

- Keep the plan executable by the current provider; do not request unsupported
  stems, instruments, or edit modes unless they are behind a capability probe.
- Treat duration as musically derived. When user duration is approximate, record
  why the selected duration is shorter or longer.
- Use bar/phrase math for section lengths. Avoid arbitrary second counts when a
  phrase boundary is available.
- Make section differences concrete: rhythm density, register, harmony,
  timbre, melody, percussion and space.
- For instrumental music, do not rely on lyrics as the only structure anchor.
  Use explicit section functions and arrangement targets.
- For vocal music, lyric sections must fit phrase count and vocal language.
- The planner must emit model prompts and negative prompts per section.
- The planner must state when Route B repaint is required after assembly.
- The planner never approves quality. It only prepares candidates and review
  criteria.

## Why A Local Planner Model Still Matters

Codex can design plans during development, but Codex is not embedded in the
offline desktop app. The shipped/source app needs a local planner for repeatable
offline use. A local Qwen3 or ACE-Step LM is therefore not chosen because it is
"better" than Codex; it is chosen because it can run on the user's machine,
inside the offline product boundary, without a network/API dependency.
