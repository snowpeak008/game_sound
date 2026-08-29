# P0-020 B1 commit manifest

> 生成日期：2026-08-01
> 输入：`git -c core.quotepath=false status --porcelain=v1`
> 阶段约束：仅盘点与分类；未执行任何 `git add` / `git commit`，未修改 plan 或 `.project-evidence/` 既有产物。

## 快照口径

首次快照共 **431 个 porcelain 条目**。其中 `.ccpanes/`、`_trash/`、`baselines/` 三个应跳过目录当时未被 `.gitignore` 覆盖；按执行 plan 补上三条忽略规则后，它们不再出现在普通 status 中。下面的分类仍保留这三个首次快照条目，因此四类计数合计保持 431。

porcelain 默认会把全未跟踪目录折叠成一个条目。对两个 COMMIT 类的文件数和体积统计已把这些目录展开为实际 leaf files；清单正文则保持 porcelain 原始条目粒度，便于和约 431 项工作树直接对照。

| 分类 | Porcelain 条目 | 实际 leaf files | 总体积 |
|---|---:|---:|---:|
| COMMIT-源码 | 360 | 652 | 9,580,033 bytes（9.136 MiB） |
| COMMIT-文档 | 63 | 497 | 3,056,389 bytes（2.915 MiB） |
| SKIP-证据/缓存 | 3 | 未纳入 COMMIT 统计 | 未纳入 COMMIT 统计 |
| SKIP-疑似垃圾/待定 | 5 | 未纳入 COMMIT 统计 | 未纳入 COMMIT 统计 |
| **合计** | **431** | **1,149 个拟提交 leaf files** | **12,636,422 bytes（12.051 MiB）** |

两个 COMMIT 类中 **没有大于 5 MiB 的单文件**。最大单文件是 `sound_unity_editor/sound/Assets/Settings/Lit2DSceneTemplate.scenetemplate`，3,942,809 bytes（3.760 MiB），低于阈值但建议 B2 暂存复核时单独关注。

## .gitignore 覆盖核验

- 已有规则覆盖：`.project-evidence/`、`offline-cache/`。
- B1 新增规则覆盖：`/baselines/`、`/.ccpanes/`、`/_trash/`。
- `git check-ignore -v` 已对五类代表路径逐一返回命中。
- `.gitignore` 在本轮前已有 `sound_unity_editor/sound/Assets/GameAudioGenerated/` 的未提交改动；B1 只追加上述三条规则，没有覆盖原改动。
- `.project-evidence/` 与 `offline-cache/` 因本来就被忽略，不计入 431 个 status 条目；模型权重、生成音频和大缓存不在拟提交清单内。

## COMMIT-源码（360 个 porcelain 条目）

范围包括应用/桌面源码、Rust crates、schema/package、测试、工具脚本、Unity 工程与 UPM 源码、workers，以及应随源码提交的 `.gitignore` 配置。

```text
 M .gitignore
 M apps/desktop/src-tauri/capabilities/default.json
 M apps/desktop/src-tauri/tauri.conf.json
 M apps/desktop/src/App.tsx
 M apps/desktop/src/i18n/index.ts
 M apps/desktop/src/i18n/zh-CN.json
 M apps/desktop/src/styles.css
 M apps/desktop/src/theme/dark-neutral.json
 M apps/desktop/src/theme/index.ts
 M crates/application/src/lib.rs
 M crates/domain/src/lib.rs
 M crates/infrastructure/src/audio_render.rs
 M crates/infrastructure/src/lib.rs
 M crates/job-object-probe/src/main.rs
 M crates/render-probe/src/main.rs
 M tests/csharp/SchemaProbeRoundTrip/Program.cs
 M tests/csharp/SchemaProbeRoundTrip/SchemaProbeRoundTrip.csproj
 M tools/schema/Test-SchemaRoundTrip.ps1
 M tools/schema/generate-contracts.mjs
 M tools/toolchain/Get-EnvironmentReport.ps1
 M tools/workers/Test-JobObject.ps1
 M unity/com.vendor.game-audio/Runtime/Generated/SchemaProbe.g.cs
 M workers/shared/job_tree_helper.py
 M workers/tts/en_worker.py
 M workers/tts/zh_worker.py
?? apps/desktop/src/audio/
?? apps/desktop/src/candidates/
?? apps/desktop/src/dialogue/
?? apps/desktop/src/timeline/
?? crates/application/src/edit.rs
?? crates/domain/src/audio.rs
?? crates/domain/src/error.rs
?? crates/domain/src/ids.rs
?? crates/domain/src/time.rs
?? crates/infrastructure/src/audio_render_runner.rs
?? packages/schema/src/raw-json-roundtrip.ts
?? schemas/dialogue/
?? schemas/export/
?? schemas/music/
?? schemas/planner/audio-brief.v1.schema.json
?? schemas/provider/
?? schemas/sfx/
?? schemas/ui/
?? schemas/unity/
?? sound_unity_editor/
?? tests/fixtures/bundle/
?? tests/fixtures/dialogue/
?? tests/fixtures/music/
?? tests/fixtures/planner/audio-brief-bgm.v1.json
?? tests/fixtures/planner/audio-brief-conflict.v1.json
?? tests/fixtures/planner/audio-brief-malicious.v1.json
?? tests/fixtures/planner/audio-brief-sfx.v1.json
?? tests/fixtures/sfx/sfx-model-comparison-scenarios.v1.json
?? tests/fixtures/sfx/sound-design-spec.adversarial.v1.json
?? tests/fixtures/sfx/sound-design-spec.malformed.v1.json
?? tests/fixtures/sfx/sound-design-spec.valid.v1.json
?? tests/js/acestep-advanced-plan-px-085.test.mjs
?? tests/js/acestep-generation-recovery-pack-px-070.test.mjs
?? tests/js/acestep-lyrics-encoding-pack-px-071.test.mjs
?? tests/js/acestep-modelpack-intake-px-093.test.mjs
?? tests/js/acestep-provider-admission-pack-px-068.test.mjs
?? tests/js/acestep-source-development-gate-pack-px-069.test.mjs
?? tests/js/acestep-source-pack-provider-px-049.test.mjs
?? tests/js/audio-brief-p2-001.test.mjs
?? tests/js/audio-brief-repair-p2-003.test.mjs
?? tests/js/audio-preview-progress-px-005.test.mjs
?? tests/js/audio-preview-session-px-003.test.mjs
?? tests/js/audio-preview-summary-px-007.test.mjs
?? tests/js/audio-preview-target-link-px-006.test.mjs
?? tests/js/audio-quality-audit-pack-px-057.test.mjs
?? tests/js/audio-transport-p1-015.test.mjs
?? tests/js/baseline-p0-030.test.mjs
?? tests/js/blob-store-p1-012.test.mjs
?? tests/js/candidate-audition-compare-px-008.test.mjs
?? tests/js/candidate-audition-feedback-px-010.test.mjs
?? tests/js/candidate-audition-feedback-remediation-px-012.test.mjs
?? tests/js/candidate-audition-feedback-triage-px-011.test.mjs
?? tests/js/candidate-audition-quality-scorecard-px-028.test.mjs
?? tests/js/candidate-audition-remediation-compare-px-014.test.mjs
?? tests/js/candidate-audition-remediation-draft-px-015.test.mjs
?? tests/js/candidate-audition-remediation-iteration-compare-px-024.test.mjs
?? tests/js/candidate-audition-remediation-iteration-handoff-px-026.test.mjs
?? tests/js/candidate-audition-remediation-iteration-preview-px-023.test.mjs
?? tests/js/candidate-audition-remediation-iteration-px-022.test.mjs
?? tests/js/candidate-audition-remediation-iteration-review-px-025.test.mjs
?? tests/js/candidate-audition-remediation-listening-notes-px-021.test.mjs
?? tests/js/candidate-audition-remediation-listening-session-px-020.test.mjs
?? tests/js/candidate-audition-remediation-metrics-px-016.test.mjs
?? tests/js/candidate-audition-remediation-preview-px-013.test.mjs
?? tests/js/candidate-audition-remediation-readiness-px-017.test.mjs
?? tests/js/candidate-audition-remediation-variant-scorecard-px-019.test.mjs
?? tests/js/candidate-audition-remediation-variants-px-018.test.mjs
?? tests/js/candidate-review-p2-020.test.mjs
?? tests/js/character-voice-assignment-p3-002.test.mjs
?? tests/js/clean-machine-smoke-readiness-p5-018.test.mjs
?? tests/js/clip-parameters-p1-019.test.mjs
?? tests/js/desktop-core-e2e-p1-024.test.mjs
?? tests/js/dialogue-bank-builder-p3-015.test.mjs
?? tests/js/dialogue-bank-index-p3-016.test.mjs
?? tests/js/dialogue-batch-generation-p3-011.test.mjs
?? tests/js/dialogue-consistency-check-p3-014.test.mjs
?? tests/js/dialogue-corpus-p3-001.test.mjs
?? tests/js/dialogue-import-preview-p3-003.test.mjs
?? tests/js/dialogue-listening-review-pack-p3-020.test.mjs
?? tests/js/dialogue-postprocess-batch-p3-013.test.mjs
?? tests/js/dialogue-read-model-p3-004.test.mjs
?? tests/js/dialogue-security-license-review-p3-022.test.mjs
?? tests/js/dialogue-take-generation-p3-010.test.mjs
?? tests/js/dialogue-take-review-p3-012.test.mjs
?? tests/js/dialogue-workbench-p3-017.test.mjs
?? tests/js/en-g2p-oov-p3-007.test.mjs
?? tests/js/export-profile-p1-022.test.mjs
?? tests/js/fault-injection-p5-008.test.mjs
?? tests/js/ffmpeg-release-review-p5-003.test.mjs
?? tests/js/fuzz-hardening-p5-005.test.mjs
?? tests/js/generated-asset-intake-pack-px-058.test.mjs
?? tests/js/generation-job-ledger-p2-006.test.mjs
?? tests/js/hardware-p0-026.test.mjs
?? tests/js/i18n-registry-p1-002.test.mjs
?? tests/js/install-uninstall-policy-p5-014.test.mjs
?? tests/js/installer-data-isolation-p5-013.test.mjs
?? tests/js/instrumental-loop-repair-pack-px-059.test.mjs
?? tests/js/instrumental-presets-px-045.test.mjs
?? tests/js/instrumental-quality-batch-px-050.test.mjs
?? tests/js/listening-review-pack-p2-024.test.mjs
?? tests/js/lyrics-quality-pack-px-089.test.mjs
?? tests/js/modelpack-registry-p2-004.test.mjs
?? tests/js/monorepo-boundaries-p1-001.test.mjs
?? tests/js/moss-sfx-deployment-pack-px-078.test.mjs
?? tests/js/music-brief-parser-p2-014.test.mjs
?? tests/js/music-candidate-workflow-p2-015.test.mjs
?? tests/js/music-design-plan-px-084.test.mjs
?? tests/js/music-generation-dry-run-px-091.test.mjs
?? tests/js/music-graph-bundle-p2-019.test.mjs
?? tests/js/music-listening-review-recorder-px-074.test.mjs
?? tests/js/music-loop-metrics-p2-017.test.mjs
?? tests/js/music-marker-editor-p2-016.test.mjs
?? tests/js/music-plan-quality-report-px-086.test.mjs
?? tests/js/music-provider-p2-013.test.mjs
?? tests/js/music-quality-contracts-px-088.test.mjs
?? tests/js/music-quality-iteration-px-043.test.mjs
?? tests/js/music-quality-planning-px-090.test.mjs
?? tests/js/music-quality-review-pack-px-092.test.mjs
?? tests/js/music-representative-quality-pack-px-073.test.mjs
?? tests/js/music-source-internal-baseline-preflight-px-075.test.mjs
?? tests/js/music-stem-alignment-p2-018.test.mjs
?? tests/js/music-structure-contract-px-046.test.mjs
?? tests/js/music-structure-postprocess-pack-px-052.test.mjs
?? tests/js/network-deny-p5-009.test.mjs
?? tests/js/offline-runtime-profile-p5-012.test.mjs
?? tests/js/offline-upgrade-readiness-p5-015.test.mjs
?? tests/js/peak-cache-p1-014.test.mjs
?? tests/js/performance-regression-p5-010.test.mjs
?? tests/js/phase0-bundle.test.mjs
?? tests/js/phase0-review-p0-029.test.mjs
?? tests/js/phase1-baseline-p1-027.test.mjs
?? tests/js/phase1-regression-gate-p1-025.test.mjs
?? tests/js/phase1-traceability-p1-026.test.mjs
?? tests/js/phase2-failure-injection-p2-022.test.mjs
?? tests/js/phase2-gate-p2-025.test.mjs
?? tests/js/phase2-performance-gate-p2-023.test.mjs
?? tests/js/phase2-sfx-bgm-e2e-p2-021.test.mjs
?? tests/js/phase3-baseline-p3-024.test.mjs
?? tests/js/phase3-dialogue-bank-e2e-p3-018.test.mjs
?? tests/js/phase3-dialogue-failure-injection-p3-019.test.mjs
?? tests/js/phase3-traceability-p3-023.test.mjs
?? tests/js/planner-provider-p2-002.test.mjs
?? tests/js/preview-ghost-p1-017.test.mjs
?? tests/js/procedural-best-short-pack-px-040.test.mjs
?? tests/js/procedural-bgm-renderer-px-001.test.mjs
?? tests/js/procedural-longform-listening-pack-px-039.test.mjs
?? tests/js/procedural-melodic-groove-pack-px-041.test.mjs
?? tests/js/procedural-preview-cohesive-palette-px-036.test.mjs
?? tests/js/procedural-preview-consonant-palette-px-037.test.mjs
?? tests/js/procedural-preview-focused-palette-px-035.test.mjs
?? tests/js/procedural-preview-masking-px-032.test.mjs
?? tests/js/procedural-preview-natural-palette-px-031.test.mjs
?? tests/js/procedural-preview-open-consonant-palette-px-038.test.mjs
?? tests/js/procedural-preview-open-palette-px-033.test.mjs
?? tests/js/procedural-preview-profiles-px-009.test.mjs
?? tests/js/procedural-preview-px-004.test.mjs
?? tests/js/procedural-preview-quality-v4-px-027.test.mjs
?? tests/js/procedural-preview-quality-v5-px-029.test.mjs
?? tests/js/procedural-preview-roughness-px-030.test.mjs
?? tests/js/procedural-preview-separated-palette-px-034.test.mjs
?? tests/js/project-derived-db-p1-010.test.mjs
?? tests/js/project-derived-index-p1-011.test.mjs
?? tests/js/project-document-codec-p1-008.test.mjs
?? tests/js/project-document-store-p1-009.test.mjs
?? tests/js/pronunciation-overrides-p3-008.test.mjs
?? tests/js/provider-decisions-p0-027.test.mjs
?? tests/js/rc-contract-freeze-p5-001.test.mjs
?? tests/js/rc-materials-p5-019.test.mjs
?? tests/js/release-compliance-p5-002.test.mjs
?? tests/js/repaired-music-asset-intake-pack-px-060.test.mjs
?? tests/js/reproducible-build-readiness-p5-017.test.mjs
?? tests/js/resource-scheduler-p2-005.test.mjs
?? tests/js/rights-closure-p5-004.test.mjs
?? tests/js/rollback-readiness-p5-016.test.mjs
?? tests/js/safe-audio-import-p1-013.test.mjs
?? tests/js/security-offline.test.mjs
?? tests/js/sfx-brief-parser-p2-008.test.mjs
?? tests/js/sfx-brief-suite-px-054.test.mjs
?? tests/js/sfx-candidate-workflow-p2-009.test.mjs
?? tests/js/sfx-human-review-pack-px-065.test.mjs
?? tests/js/sfx-layer-composition-p2-010.test.mjs
?? tests/js/sfx-model-comparison-plan-px-087.test.mjs
?? tests/js/sfx-model-route-px-053.test.mjs
?? tests/js/sfx-modelpack-adapter-contract-px-055.test.mjs
?? tests/js/sfx-modelpack-batch-px-056.test.mjs
?? tests/js/sfx-modelpack-bridge-px-087.test.mjs
?? tests/js/sfx-modelpack-install-probe-px-062.test.mjs
?? tests/js/sfx-modelpack-intake-kit-px-076.test.mjs
?? tests/js/sfx-modelpack-readiness-pack-px-061.test.mjs
?? tests/js/sfx-postprocess-batch-p2-012.test.mjs
?? tests/js/sfx-provider-p2-007.test.mjs
?? tests/js/sfx-provider-request.test.mjs
?? tests/js/sfx-reviewed-asset-intake-pack-px-067.test.mjs
?? tests/js/sfx-technical-quality-pack-px-064.test.mjs
?? tests/js/sfx-variant-metadata-p2-011.test.mjs
?? tests/js/soak-readiness-p5-011.test.mjs
?? tests/js/sound-design-spec.test.mjs
?? tests/js/tauri-security-p5-006.test.mjs
?? tests/js/theme-pack-p1-003.test.mjs
?? tests/js/timeline-interactions-p1-018.test.mjs
?? tests/js/timeline-viewport-p1-016.test.mjs
?? tests/js/traceability-p0-028.test.mjs
?? tests/js/tts-blind-pack.test.mjs
?? tests/js/tts-provider-p3-009.test.mjs
?? tests/js/unity-bundle-builder-p1-023.test.mjs
?? tests/js/unity-mg001-evidence.test.mjs
?? tests/js/unity-p0-024.test.mjs
?? tests/js/unity-p0-025.test.mjs
?? tests/js/unity-p4-001-mg001-readiness.test.mjs
?? tests/js/unity-p4-001-target-lock.test.mjs
?? tests/js/unity-p4-002-bundle-contract.test.mjs
?? tests/js/unity-p4-003-inbox-watcher.test.mjs
?? tests/js/unity-p4-004-bundle-preflight.test.mjs
?? tests/js/unity-p4-005-ownership-baseline.test.mjs
?? tests/js/unity-p4-006-staging-copy.test.mjs
?? tests/js/unity-p4-007-importer-profile.test.mjs
?? tests/js/unity-p4-008-catalog-generation.test.mjs
?? tests/js/unity-p4-009-music-graph-generation.test.mjs
?? tests/js/unity-p4-010-dialogue-bank-generation.test.mjs
?? tests/js/unity-p4-011-import-receipt.test.mjs
?? tests/js/unity-p4-012-import-transaction.test.mjs
?? tests/js/unity-p4-013-sfx-player.test.mjs
?? tests/js/unity-p4-014-music-director.test.mjs
?? tests/js/unity-p4-015-music-transitions.test.mjs
?? tests/js/unity-p4-016-music-stems.test.mjs
?? tests/js/unity-p4-017-dialogue-player.test.mjs
?? tests/js/unity-p4-018-dialogue-locale.test.mjs
?? tests/js/unity-p4-019-demo-api.test.mjs
?? tests/js/unity-p4-020-desktop-sync.test.mjs
?? tests/js/unity-p4-021-editmode-suite.test.mjs
?? tests/js/unity-p4-022-playmode-suite.test.mjs
?? tests/js/unity-p4-023-standalone-smoke.test.mjs
?? tests/js/unity-p4-024-runtime-soak.test.mjs
?? tests/js/unity-p4-025-upm-docs.test.mjs
?? tests/js/unity-p4-026-traceability-sbom.test.mjs
?? tests/js/unity-p4-027-phase4-baseline.test.mjs
?? tests/js/vocal-batch-screening-px-047.test.mjs
?? tests/js/vocal-listening-pack-px-048.test.mjs
?? tests/js/vocal-optimization-presets-px-044.test.mjs
?? tests/js/voice-preset-registry-p3-005.test.mjs
?? tests/js/voice-preset-review-application-p3-021.test.mjs
?? tests/js/workbench-shell-p1-004.test.mjs
?? tests/js/worker-redteam-p5-007.test.mjs
?? tests/js/zh-text-normalizer-p3-006.test.mjs
?? tools/baseline/
?? tools/bench/
?? tools/bundle/
?? tools/ci/check-monorepo-boundaries.mjs
?? tools/dialogue/
?? tools/e2e/
?? tools/export/
?? tools/jobs/
?? tools/memory/
?? tools/modelpacks/modelpack-registry.mjs
?? tools/music/
?? tools/planner/audio-brief-repair.mjs
?? tools/planner/audio-brief.mjs
?? tools/planner/planner-provider.mjs
?? tools/planner/prompts/audio-brief-system.v1.txt
?? tools/project-document/
?? tools/release/
?? tools/reports/
?? tools/reviews/
?? tools/scheduler/
?? tools/schema/verify-music-quality-schemas.mjs
?? tools/security/
?? tools/sfx/align-moss-sfx-request-pack.mjs
?? tools/sfx/build-moss-sfx-deployment-pack.mjs
?? tools/sfx/build-moss-sfx-request-provider-result.mjs
?? tools/sfx/build-requested-sfx-check-pack.mjs
?? tools/sfx/build-sfx-brief-suite.mjs
?? tools/sfx/build-sfx-model-comparison-plan.mjs
?? tools/sfx/run-sfx-modelpack-batch.mjs
?? tools/sfx/run_moss_soundeffect_v2.py
?? tools/sfx/run_moss_soundeffect_v2_request_batch.py
?? tools/sfx/sfx-brief-parser.mjs
?? tools/sfx/sfx-candidate-workflow.mjs
?? tools/sfx/sfx-human-review-pack.mjs
?? tools/sfx/sfx-layer-composition.mjs
?? tools/sfx/sfx-model-route-plan.mjs
?? tools/sfx/sfx-modelpack-adapter-contract.mjs
?? tools/sfx/sfx-modelpack-install-probe.mjs
?? tools/sfx/sfx-modelpack-intake-kit.mjs
?? tools/sfx/sfx-modelpack-readiness-pack.mjs
?? tools/sfx/sfx-postprocess-batch.mjs
?? tools/sfx/sfx-provider-profiles.mjs
?? tools/sfx/sfx-provider-profiles.v1.json
?? tools/sfx/sfx-provider-request.mjs
?? tools/sfx/sfx-provider.mjs
?? tools/sfx/sfx-technical-quality-pack.mjs
?? tools/sfx/sfx-variant-metadata.mjs
?? tools/sfx/sound-design-spec.mjs
?? tools/traceability/
?? tools/tts/build_blind_listening_pack.py
?? tools/unity/
?? unity/com.vendor.game-audio/Documentation~/
?? unity/com.vendor.game-audio/Editor.meta
?? unity/com.vendor.game-audio/Editor/
?? unity/com.vendor.game-audio/LICENSE.md
?? unity/com.vendor.game-audio/LICENSE.md.meta
?? unity/com.vendor.game-audio/README.md
?? unity/com.vendor.game-audio/README.md.meta
?? unity/com.vendor.game-audio/Runtime.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioCatalog.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioCatalog.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioDemoController.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioDemoController.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioDialogueBank.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioDialogueBank.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioDialoguePlayer.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioDialoguePlayer.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioMusicDirector.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioMusicDirector.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioMusicGraph.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioMusicGraph.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioRuntimeSoak.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioRuntimeSoak.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioSfxPlayer.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioSfxPlayer.cs.meta
?? unity/com.vendor.game-audio/Runtime/GameAudioStandaloneSmoke.cs
?? unity/com.vendor.game-audio/Runtime/GameAudioStandaloneSmoke.cs.meta
?? unity/com.vendor.game-audio/Runtime/Generated.meta
?? unity/com.vendor.game-audio/Runtime/Generated/SchemaProbe.g.cs.meta
?? unity/com.vendor.game-audio/Runtime/Generated/UnityBundle.g.cs
?? unity/com.vendor.game-audio/Runtime/Generated/UnityBundle.g.cs.meta
?? unity/com.vendor.game-audio/Runtime/MusicAndSound.GameAudio.asmdef
?? unity/com.vendor.game-audio/Runtime/MusicAndSound.GameAudio.asmdef.meta
?? unity/com.vendor.game-audio/Runtime/Phase0PlayerSmoke.cs
?? unity/com.vendor.game-audio/Runtime/Phase0PlayerSmoke.cs.meta
?? unity/com.vendor.game-audio/Samples~/
?? unity/com.vendor.game-audio/Tests.meta
?? unity/com.vendor.game-audio/Tests/
?? unity/com.vendor.game-audio/package.json
?? unity/com.vendor.game-audio/package.json.meta
?? workers/shared/music_quality_raw_json_roundtrip.py
```

## COMMIT-文档（63 个 porcelain 条目）

范围包括根级项目文档、`plan/**`、`docs/**`、`knowledge/**`、`licenses/**`、`release/**` 与 `traceability/**`。其中 `licenses/runtime/P0-020_FINDINGS.md` 已按任务 A 回填为 v4 sft accepted / green-at-P0-020，仍保留非 public provider green 边界。

```text
 M DEVELOPMENT_PLAN.md
 M PHASE0_EXECUTION_PLAN.md
 M README.md
 M docs/adr/README.md
 M plan/00_INDEX.md
 M plan/01_PRODUCT_SCOPE.md
 M plan/02_REQUIREMENTS_AND_ACCEPTANCE.md
 M plan/06_ENVIRONMENT_SETUP.md
 M plan/14_UNITY_INTEGRATION.md
 M plan/15_SECURITY_AND_OFFLINE.md
 M plan/19_RISK_AND_DECISIONS.md
 M plan/20_MANUAL_ACTIONS.md
 M plan/22_ROADMAP.md
 M plan/23_PROJECT_MEMORY.md
 M plan/99_REVIEW_FINAL.md
 M plan/devplan/02_PHASE0_TASKS.md
 M plan/devplan/06_PHASE4_TASKS.md
 M plan/devplan/07_PHASE5_TASKS.md
 M plan/devplan/08_MANUAL_GATES.md
?? AGENTS.md
?? AI_README.md
?? CLAUDE.md
?? PROJECT_TRANSFER_MEMORY_AND_PLAN.md
?? docs/adr/ADR-001-phase0-technical-no-go.md
?? docs/adr/ADR-002-phase1-core-baseline.md
?? docs/adr/ADR-003-unity-2022-3-production-target.md
?? docs/adr/ADR-004-source-development-network-scope.md
?? docs/adr/ADR-005-p5-010-performance-scope.md
?? docs/adr/ADR-006-source-development-soak-scope.md
?? docs/adr/ADR-007-source-development-installer-scope.md
?? docs/adr/ADR-008-source-development-rollback-scope.md
?? docs/adr/ADR-009-source-development-reproducible-build-scope.md
?? docs/adr/ADR-010-source-development-clean-machine-smoke-scope.md
?? docs/phase1/
?? docs/phase2/
?? docs/phase3/
?? docs/phase4/
?? docs/phase5/
?? docs/product-experience/
?? knowledge/
?? licenses/runtime/P0-020_FINDINGS.md
?? licenses/runtime/P0-021_FINDINGS.md
?? licenses/runtime/P0-022_FINDINGS.md
?? licenses/runtime/P0-023_FINDINGS.md
?? licenses/runtime/P0-024_FINDINGS.md
?? licenses/runtime/P0-025_FINDINGS.md
?? licenses/runtime/P0-026_FINDINGS.md
?? licenses/runtime/P0-027_FINDINGS.md
?? licenses/runtime/P0-028_FINDINGS.md
?? licenses/runtime/P0-029_FINDINGS.md
?? licenses/runtime/P0-030_FINDINGS.md
?? licenses/runtime/acestep-p0-020-runtime.v1.json
?? licenses/runtime/phase0-sbom.p0-027.json
?? licenses/runtime/phase4-sbom.p4-026.json
?? licenses/runtime/phase5-dependency-sbom.p5-002.json
?? licenses/runtime/phase5-ffmpeg-sbom.p5-003.json
?? licenses/runtime/phase5-rights-closure.p5-004.json
?? licenses/runtime/provider-decisions.p0-027.json
?? licenses/runtime/provider-decisions.p2-025.json
?? licenses/third-party/ffmpeg/SOURCE-OFFER.p5-003.md
?? licenses/third-party/ffmpeg/THIRD_PARTY_NOTICES.p5-003.md
?? release/
?? traceability/
```

## SKIP-证据/缓存（3 个首次快照条目）

下列目录不提交、不删除；B1 已补齐忽略规则。它们现在不会出现在普通 `git status` 中。

```text
?? .ccpanes/
?? _trash/
?? baselines/
```

另外，`.project-evidence/**` 与 `offline-cache/**` 已由既有规则忽略，未出现在首次 431 条快照中，也不进入任何提交批次。

## SKIP-疑似垃圾/待定（5 个 porcelain 条目）

`.claude/` 是折叠目录条目，包含 leader plan 与本 manifest 等协作文件，是否纳入版本控制交 leader 决定；本轮不提交。其余四个根级怪名文件均为 0 bytes，本轮不提交、不删除。

```text
?? .claude/
?? 0
?? 1695s
?? 50MB
?? ProviderRequest`
```

## B2 前复核点

- 必须等待 leader 明确批准后，才可按窄路径执行 `git add <明确路径>`。
- 每批暂存后再次确认 staged 区不含 `.project-evidence/`、`offline-cache/`、`baselines/`、`.ccpanes/`、`_trash/`、`.claude/` 和四个怪名文件。
- `sound_unity_editor/sound/Assets/Settings/Lit2DSceneTemplate.scenetemplate` 虽低于 5 MiB，仍应在 B2 单独复核其必要性。
- B1 完成时 staged count 应保持 0。
