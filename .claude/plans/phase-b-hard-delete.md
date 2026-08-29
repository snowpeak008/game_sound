# Plan B: 真删清理(不可逆,git 留底) — Hard Delete

> 角色: Codex worker 执行, Claude leader 验收。定位: **新项目**复用旧 demo 的骨架/代码,旧内容本该推倒;本轮把无复用价值的部分**物理删除**(不是移 trash),git 历史留底作唯一恢复网。

## 判据(来自 PX-098 盘点 + leader 对 7 条存疑的最终裁决)
唯一标准: **对新项目有复用价值 → 保留;否则 → 真删,git 留底。** 半成品/雏形/只被测试引用的,不构成保留理由。

### 必须保留(新项目复用件,一个都不能删)
- `apps/desktop`(Tauri 壳;前端 demo 代码本轮**不删**,留待 C 阶段清空重写)
- `crates/domain`、`crates/application`(领域模型,C 阶段接线)
- `crates/infrastructure`、`crates/ipc`(FFmpeg/ModelPack/worker/JobObject 实现 + IPC seam)
- `schemas/`(除 unity/dialogue/planner 子树)
- `tools/project-document/**`、`tools/music`(AceStep runner)、`tools/jobs`、`tools/scheduler`、`tools/modelpacks`、`tools/sfx` 中 SA3-generic 部分、`tools/ci`、`tools/schema`、`tools/ffmpeg`
- `offline-cache` 的 AceStep + SA3 全部(ACE-Step1.5、ACE-Step-1.5-v0.1.8、staging/stable-audio-3-*)
- `.toolchain/node*`、`.toolchain/ffmpeg*`
- `licenses/` AceStep/SA3/依赖/FFmpeg 部分
- `.git/`、根构建文件(Cargo/package/pyproject/uv/toolchain/version/config)、`workers/music`+`workers/sfx` 空槽
- `.project-evidence` 中 AceStep(P0-020 等)与 SA3(PX-096/097)证据
- `.claude/`(含本 plan)、当前 `.ccpanes/`

### 真删清单(物理删除,分组;Codex 先据此出精确 MANIFEST)
**G1 构建/垃圾缓存**(可重建): `_trash/`、`target/`、`node_modules/`、`apps/desktop/node_modules/`
**G2 Unity 整块**: `unity/`、`sound_unity_editor/`、`tools/unity/`、`tests/csharp/`、`schemas/unity/`、`tools/export/unity-bundle-builder.mjs`、`tools/baseline/build-p4-027-*.mjs`、`tools/traceability/build-p4-026-*.mjs`、`tests/fixtures/bundle/unity-bundle-*.json`、所有 `tests/js/unity-*.test.mjs` 与 `tests/js/*p4-*.test.mjs`、`baselines/phase4-*.json`、`traceability/phase4-*.json`、`docs/phase4/`、`.project-evidence` 的 P0-024/P0-025/P4-001..P4-027
**G3 落选模型缓存**: `offline-cache/models/MOSS-SoundEffect-v2.0`、`offline-cache/MOSS-SoundEffect-v2-runtime`、`offline-cache/staging/AudioFly`、`offline-cache/models/Qwen3-4B-Instruct-2507`、`offline-cache/llama.cpp*`、`offline-cache/models/Kokoro-*`、`offline-cache/tts-*`、`offline-cache/MOSS-TTS`、`.toolchain/llama-*`、`.toolchain/planner-spike`
**G4 落选模型源码/适配**: `tools/sfx/*moss*`、`tools/sfx/run_moss_*.py`、`tests/js/moss-sfx-*.test.mjs`、`tools/sfx/generate_dsp_candidates.py` 及 procedural DSP、`tools/sfx` 中 4候选对比(sfx-provider-profiles.*、build-sfx-model-comparison-plan.mjs、对比 registry;**但先抽出 SA3-only 再删对比逻辑,见 T3**)
**G5 第三功能 Dialogue/TTS**: `apps/desktop/src/dialogue/`(+ App 的 dialogue route)、`workers/tts/`、`workers/planner/`、`tools/dialogue/`、`tools/tts/`、`tools/planner/`、`schemas/dialogue/`、`schemas/planner/`、相关 tests/fixtures
**G6 probe/半成品**: `crates/job-object-probe`、`crates/model-pack-probe`、`crates/render-probe`、`crates/schema-probe`、`crates/worker-probe`(+从 workspace Cargo 成员移除)、`workers/shared` fake worker 部分
**G7 旧文档/计划/发布线**: `docs/`(除需保留的 ADR 决策,见 T5 存疑)、`knowledge/`、`plan/`、`release/`、`traceability/`、`baselines/`、根历史文档(DEVELOPMENT_PLAN.md、PHASE0_EXECUTION_PLAN.md、PROJECT_TRANSFER_MEMORY_AND_PLAN.md)、落选模型的 `.claude/plans/*` 与 `.project-evidence`(MOSS/AudioFly:大 WAV 删,留 manifest/hash)
**G8 空 package**: `packages/audio-preview`、`packages/ui`

## 任务
- **T1 建还原点(第一步,必做)**: 新分支(如 `cleanup/phase-b`)+ 打 tag(如 `pre-cleanup-2026-08-02`)锚定当前 HEAD;确认 `git status` 干净、tag 可 checkout。这是唯一恢复网。
- **T2 出 MANIFEST(先出,不删)**: 按 G1..G8 生成 `DELETE-MANIFEST.md`——逐条: 路径 | 组 | 体积 | tracked/untracked | 删除方式(git rm / 物理 rm)。**列完停下 report_to_leader 等 leader 放行,先不执行任何删除。**
- **T3 SA3-only 抽取(删对比逻辑前)**: 从 4候选对比代码中把 target `stable-audio-3-small-sfx` 的 request/contract 抽成独立 target-only 文件(参考 PX-097 `run_sa3_px097.py` 真参数),再删对比 registry/profiles/plan。保证抽取后 SA3 合同不丢。
- **T4 执行真删(leader 放行后)**: 按 MANIFEST 物理删除;tracked 用 `git rm`,untracked/ignored 用文件系统删除。分组提交,信息清晰。
- **T5 验证没删断复用件**: `cargo metadata --offline --locked` + `cargo check --workspace` 通过;保留的 JS 测试(project-document/job/peak/music/SA3 bridge)通过;`npm` workspace 校验通过。断了立即停下报 leader。
- **T6 收尾**: `update_task_binding` 完成 + `report_to_leader`,附实际释放体积、删除条数、保留复用件确认、构建/测试结果、T5 存疑(docs 里哪些 ADR 值得留)。

## 硬约束
- **T2 出完 MANIFEST 必须停,等 leader 放行才 T4 删。** 不得未经放行直接删。
- 先建还原点(T1)才动任何删除。
- 保留清单里的任何路径**绝不删**;拿不准归入 MANIFEST「需 leader 裁决」区,不自行删。
- 不联网、不下载。
- AceStep/SA3 的 offline-cache 与证据**绝对保留**。
