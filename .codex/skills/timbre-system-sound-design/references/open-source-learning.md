# Open-source learning record

No external audio asset or implementation code is copied into this skill. The workflow was independently implemented after studying these sources.

## UI Sound Design Skill

Source: https://github.com/dannyjpwilliams/ui-sound-design-skill — MIT.

Adopted: describe/generate/listen/refine loop, reference WAV analysis dimensions, explicit Web Audio safety rules, immediate preview pages.

Rejected as universal truth: success always uses an ascending major third, warning always uses double pulses, “professional” means quiet sine, and adjectives can be implemented only through pitch/cutoff/duration. Those shortcuts cause cross-theme homogeneity.

## Creating Godot Procedural Audio

Source: https://github.com/abagames/agentic-gamedev-skills/tree/main/.agents/skills/creating-godot-procedural-audio.

Adopted: semantic lock within one product, cross-theme variation, causal event-to-timbre mapping, deterministic cached one-shots, bounded variation, explicit lifecycle for continuous audio, restraint and eyes-closed event clarity.

Adaptation: Godot/GDScript implementation details were replaced with project-native Python development prototypes and planned Rust production engines.

## Local Sound Effects Skill

Source: https://github.com/puntorigen/skills/tree/main/sound-effects.

Adopted for model-generated non-system SFX only: source + material + action + space prompt structure, one idea per clip, explicit duration, bounded candidate count, deterministic seed, negative musical drift instruction.

Rejected for system themes: diffusion as the default UI renderer and generate-until-user-picks. Its MLX runtime is Apple-Silicon-only and is not used on this Windows/CUDA project.

## Supporting DSP and analysis projects

- FAUST: https://github.com/grame-cncm/faust — independent compiled DSP graphs and portable engine prototyping.
- Csound: https://github.com/csound/csound — mature FM, modal, granular and physical-model reference implementations.
- pyloudnorm: https://github.com/csteinmetz1/pyloudnorm — BS.1770 loudness analysis.
- librosa: https://github.com/librosa/librosa — transient, spectral and similarity analysis.

These are candidate tools or technical references. Inclusion in this learning record does not automatically authorize adding them as runtime dependencies; dependency and license review remains separate.
