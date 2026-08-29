# Phase B Delete Manifest

> 状态：**leader 已放行 T3-T6；T3 SA3-only 抽取已完成并通过删前测试，准备按本清单真删。**
>
> 盘点时间：2026-08-02（Asia/Shanghai）。体积为文件逻辑大小汇总，目录自身元数据不计；`tracked` 依据当前分支 `cleanup/phase-b` 的 Git index 判断。

## T1 还原点

- 分支：`cleanup/phase-b`
- tag：`pre-cleanup-2026-08-02`
- 锚定 commit：`f8f1e270795b19303c4385a3f4703ee2c1c2b279`
- checkout 验证：已实际执行 `git switch --detach pre-cleanup-2026-08-02`，HEAD 命中上述 commit，随后切回 `cleanup/phase-b`。
- tracked worktree 与 index：干净。
- caveat：T1 前已有 `.claude/` 整体未跟踪，因此完整 `git status` 不是空；该目录属于绝对保留项，不在任何确认删除行中。tag 只恢复 tracked 内容，不能恢复 untracked/ignored 缓存或证据。

## 执行约定

- `git rm`：只用于 tracked 文件；目录行表示以后用 `git rm -r` 删除该行所覆盖的 tracked 文件。
- `物理 rm`：只用于 untracked/ignored 文件，Windows 实际执行时使用经绝对路径校验后的 `Remove-Item -LiteralPath`；本阶段未执行。
- `git rm + 物理 rm`：路径内 tracked 与 untracked/ignored 混合，先处理 tracked，再处理残留。
- 花括号、范围和 `*` 是清单表达式，不可原样作为未审查的 shell glob；T4 必须展开为本清单覆盖的现有精确路径。
- G4 中标为“T3 后”的行，只有完成 SA3-only 抽取并验证保留桥接后才能删除。
- 任何“需 leader 裁决”行默认 **不删除**。

## 汇总

| 组 | 已确认候选体积 | 说明 |
|---|---:|---|
| G1 | 10.884 GiB | 构建与垃圾缓存 |
| G2 | 290.14 MiB | Unity 整块与对应证据 |
| G3 | 38.805 GiB | 落选模型缓存、运行环境与源码缓存 |
| G4 | 174.07 KiB | MOSS、procedural DSP、四候选比较逻辑；部分须 T3 后删 |
| G5 | 749.33 KiB | Dialogue/TTS/planner 后端、schema、测试；desktop 源码不删 |
| G6 | 32.09 KiB | 5 个 probe crate 与 fake worker 部分 |
| G7 | 1.626 GiB | 旧 docs/plan/release/traceability/baseline/evidence |
| G8 | 243 B | 空 package |
| **合计** | **51.599 GiB** | 不含“需 leader 裁决”项；实际释放量以 T4 后磁盘为准 |

## G1 构建/垃圾缓存

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `_trash/` | G1 | 2.63 GiB | untracked/ignored（36,718 files） | 物理 rm |
| `target/` | G1 | 8.16 GiB | untracked/ignored（18,104 files） | 物理 rm |
| `node_modules/` | G1 | 90.24 MiB | untracked/ignored（1,660 files） | 物理 rm |
| `apps/desktop/node_modules/` | G1 | 2.41 MiB | untracked/ignored（13 files） | 物理 rm；仅删依赖缓存，不删 `apps/desktop` 源码 |

## G2 Unity 整块

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `unity/` | G2 | 516.99 KiB | tracked（79 files） | git rm |
| `sound_unity_editor/` | G2 | 4.00 MiB | mixed（43 tracked / 11 untracked-or-ignored） | git rm + 物理 rm |
| `tools/unity/` | G2 | 80.15 KiB | tracked（9 files） | git rm |
| `tests/csharp/` | G2 | 394.23 KiB | mixed（2 tracked / 24 untracked-or-ignored） | git rm + 物理 rm |
| `schemas/unity/` | G2 | 10.07 KiB | tracked（2 files） | git rm |
| `tools/export/unity-bundle-builder.mjs` | G2 | 10.17 KiB | tracked | git rm |
| `tools/baseline/build-p4-027-phase4-baseline.mjs` | G2 | 15.23 KiB | tracked | git rm |
| `tools/traceability/build-p4-026-phase4-evidence.mjs` | G2 | 42.53 KiB | tracked | git rm |
| `tests/fixtures/bundle/unity-bundle-*.json`（4 files） | G2 | 6.48 KiB | tracked | git rm |
| `tests/js/unity-*.test.mjs` + `tests/js/*p4-*.test.mjs`（去重后 32 files） | G2 | 130.86 KiB | tracked | git rm |
| `baselines/phase4-internal-baseline.p4-027.json` | G2 | 44.44 KiB | untracked/ignored | 物理 rm |
| `traceability/phase4-traceability.v1.json` | G2 | 92.04 KiB | tracked | git rm |
| `docs/phase4/` | G2 | 46.04 KiB | tracked（29 files） | git rm |
| `.project-evidence/tests/P0-024/` | G2 | 141.14 KiB | untracked/ignored | 物理 rm |
| `.project-evidence/tests/P0-025/` | G2 | 77.88 MiB | untracked/ignored | 物理 rm |
| `.project-evidence/tests/P4-001/` … `.project-evidence/tests/P4-027/`（27 dirs） | G2 | 206.76 MiB | untracked/ignored | 物理 rm |

## G3 落选模型缓存与运行环境

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `offline-cache/models/MOSS-SoundEffect-v2.0/` | G3 | 10.46 GiB | untracked/ignored | 物理 rm |
| `offline-cache/MOSS-SoundEffect-v2-runtime/` | G3 | 5.28 GiB | untracked/ignored | 物理 rm |
| `offline-cache/staging/AudioFly/` | G3 | 10.54 GiB | untracked/ignored | 物理 rm |
| `offline-cache/models/Qwen3-4B-Instruct-2507/` | G3 | 9.83 GiB | untracked/ignored | 物理 rm |
| `offline-cache/llama.cpp` | G3 | 17.37 MiB | untracked/ignored | 物理 rm |
| `offline-cache/llama.cpp-b9963/` | G3 | 1.45 GiB | untracked/ignored | 物理 rm |
| `offline-cache/models/Kokoro-82M/` | G3 | 312.56 MiB | untracked/ignored | 物理 rm |
| `offline-cache/models/Kokoro-82M-v1.1-zh/` | G3 | 312.59 MiB | untracked/ignored | 物理 rm |
| `offline-cache/tts-audit/` | G3 | 30.28 MiB | untracked/ignored | 物理 rm |
| `offline-cache/tts-en-runtime/` | G3 | 287.32 MiB | untracked/ignored | 物理 rm |
| `offline-cache/tts-zh-runtime/` | G3 | 226.30 MiB | untracked/ignored | 物理 rm |
| `offline-cache/MOSS-TTS/` | G3 | 26.65 MiB | untracked/ignored | 物理 rm |
| `.toolchain/llama-b9963-win-cpu-x64/` | G3 | 44.12 MiB | untracked/ignored | 物理 rm |
| `.toolchain/planner-spike/` | G3 | 5.33 MiB | untracked/ignored | 物理 rm |

## G4 落选 SFX 源码、procedural DSP 与比较逻辑

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `tools/sfx/align-moss-sfx-request-pack.mjs` | G4 | 10.63 KiB | tracked | git rm |
| `tools/sfx/build-moss-sfx-deployment-pack.mjs` | G4 | 13.75 KiB | tracked | git rm |
| `tools/sfx/build-moss-sfx-request-provider-result.mjs` | G4 | 7.39 KiB | tracked | git rm |
| `tools/sfx/run_moss_soundeffect_v2.py` | G4 | 13.70 KiB | tracked | git rm |
| `tools/sfx/run_moss_soundeffect_v2_request_batch.py` | G4 | 13.38 KiB | tracked | git rm |
| `tests/js/moss-sfx-deployment-pack-px-078.test.mjs` | G4 | 5.41 KiB | tracked | git rm |
| `tools/sfx/generate_dsp_candidates.py` | G4 | 6.28 KiB | tracked | git rm |
| `tools/sfx/Test-DspCandidates.ps1` | G4 | 5.68 KiB | tracked | git rm |
| `tools/sfx/build-requested-sfx-check-pack.mjs` | G4 | 12.42 KiB | tracked | git rm |
| `tests/js/sfx-dsp.test.mjs` | G4 | 2.08 KiB | tracked | git rm |
| `tools/sfx/__pycache__/` | G4 | 34.74 KiB | untracked/ignored | 物理 rm |
| `tools/sfx/build-sfx-model-comparison-plan.mjs` | G4 | 15.97 KiB | tracked | T3 后 git rm |
| `tools/sfx/sfx-provider-profiles.mjs` | G4 | 3.06 KiB | tracked | T3 后 git rm |
| `tools/sfx/sfx-provider-profiles.v1.json` | G4 | 4.01 KiB | tracked | T3 后 git rm |
| `tools/sfx/sfx-provider-request.mjs` | G4 | 8.44 KiB | tracked | T3 后 git rm；先将 SA3 request/contract 抽到独立 target-only 文件 |
| `tests/fixtures/sfx/sfx-model-comparison-scenarios.v1.json` | G4 | 5.57 KiB | tracked | T3 后 git rm |
| `tests/js/sfx-model-comparison-plan-px-087.test.mjs` | G4 | 4.31 KiB | tracked | T3 后 git rm |
| `tests/js/sfx-provider-request.test.mjs` | G4 | 7.26 KiB | tracked | T3 后 git rm/由 SA3-only 测试替代 |

说明：`schemas/sfx/sfx-provider-profile.v1.schema.json`、`schemas/sfx/sfx-provider-request.v1.schema.json`、`schemas/sfx/sfx-model-comparison-plan.v1.schema.json` 因“`schemas/` 仅允许删除 unity/dialogue/planner”硬约束，未列入删除。`tests/js/sfx-modelpack-bridge-px-087.test.mjs` 是 T5 要保留的 SA3 bridge 测试，未列入删除，T3 需改接 SA3-only 合同。

## G5 Dialogue/TTS/planner

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `workers/tts/` | G5 | 42.27 KiB | mixed（6 tracked / 2 untracked-or-ignored） | git rm + 物理 rm |
| `workers/planner/` | G5 | 143 B | tracked | git rm |
| `tools/dialogue/` | G5 | 229.17 KiB | tracked（18 files） | git rm |
| `tools/tts/` | G5 | 100.95 KiB | mixed（12 tracked / 4 untracked-or-ignored） | git rm + 物理 rm |
| `tools/planner/` | G5 | 69.05 KiB | tracked（14 files） | git rm |
| `schemas/dialogue/` | G5 | 78.95 KiB | tracked（15 files） | git rm |
| `schemas/planner/` | G5 | 8.48 KiB | tracked（2 files） | git rm |
| `tests/fixtures/dialogue/` | G5 | 7.41 KiB | tracked（6 files） | git rm |
| `tests/fixtures/planner/` | G5 | 14.65 KiB | tracked（6 files） | git rm |
| `tests/fixtures/tts/` | G5 | 2.05 KiB | tracked（2 files） | git rm |
| `tests/js/{audio-brief*,planner*,dialogue*,tts*,voice-preset*,pronunciation*,en-g2p*,zh-text*,kokoro*,phase3*}.test.mjs`（排除已归 G2 的 P4 文件，现有 32 files） | G5 | 196.22 KiB | tracked | git rm |

说明：`apps/desktop/src/dialogue/` 与 `apps/desktop/src/App.tsx` 的 dialogue route 虽在 G5 描述中出现，但用户本轮再次明确 `apps/desktop` 绝对保留，因此未列入删除；留待 C 阶段清空重写。

## G6 probe/半成品

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `crates/job-object-probe/` | G6 | 3.52 KiB | tracked（2 files） | git rm；同步从 `Cargo.toml` members 移除 |
| `crates/model-pack-probe/` | G6 | 8.44 KiB | tracked（2 files） | git rm；同步从 `Cargo.toml` members 移除 |
| `crates/render-probe/` | G6 | 2.95 KiB | tracked（2 files） | git rm；同步从 `Cargo.toml` members 移除 |
| `crates/schema-probe/` | G6 | 3.30 KiB | mixed（3 tracked / 1 untracked） | git rm + 物理 rm；同步从 `Cargo.toml` members 移除 |
| `crates/worker-probe/` | G6 | 5.52 KiB | tracked（2 files） | git rm；同步从 `Cargo.toml` members 移除 |
| `workers/shared/fake_worker.py` | G6 | 3.05 KiB | tracked | git rm |
| `workers/shared/__pycache__/fake_worker.cpython-311.pyc` | G6 | 5.33 KiB | untracked/ignored | 物理 rm |
| `Cargo.toml` 的上述 5 个 workspace member 行 | G6 | 非文件删除 | tracked | apply_patch 编辑；保留四个核心 crate 与 desktop member |

说明：`workers/shared/job_tree_helper.py`、`music_quality_raw_json_roundtrip.py`、`schema_probe_runner.py` 和 `workers/shared/generated/schema_probe.py` 仍被保留的 Job Object/schema 工具引用，未列入删除。

## G7 旧 docs/plan/release/traceability/baselines/evidence

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `docs/phase1/` | G7 | 37.81 KiB | tracked（28 files） | git rm |
| `docs/phase2/` | G7 | 37.20 KiB | tracked（25 files） | git rm |
| `docs/phase3/` | G7 | 35.24 KiB | tracked（25 files） | git rm |
| `docs/phase5/` | G7 | 30.43 KiB | tracked（19 files） | git rm |
| `docs/product-experience/` | G7 | 136.80 KiB | tracked（74 files） | git rm |
| `knowledge/` | G7 | 1.07 MiB | tracked（219 files） | git rm |
| `plan/` | G7 | 172.87 KiB | tracked（38 files） | git rm |
| `release/` | G7 | 657.71 KiB | tracked（19 files） | git rm |
| `traceability/phase0-traceability.v1.json` | G7 | 38.54 KiB | tracked | git rm |
| `traceability/phase1-traceability.v1.json` | G7 | 42.58 KiB | tracked | git rm |
| `traceability/phase2-traceability.v1.json` | G7 | 28.34 KiB | tracked | git rm |
| `traceability/phase3-traceability.v1.json` | G7 | 87.38 KiB | tracked | git rm |
| `baselines/phase0-internal-baseline.p0-030.json` | G7 | 19.43 KiB | untracked/ignored | 物理 rm |
| `baselines/phase1-internal-baseline.p1-027.json` | G7 | 23.23 KiB | untracked/ignored | 物理 rm |
| `baselines/phase3-internal-baseline.p3-024.json` | G7 | 28.92 KiB | untracked/ignored | 物理 rm |
| `DEVELOPMENT_PLAN.md` | G7 | 97.91 KiB | tracked | git rm |
| `PHASE0_EXECUTION_PLAN.md` | G7 | 11.48 KiB | tracked | git rm |
| `PROJECT_TRANSFER_MEMORY_AND_PLAN.md` | G7 | 5.33 KiB | tracked | git rm |
| `.project-evidence/tests/{P0-006,P0-008,P0-009,P0-010,P0-011,P0-012,P0-013,P0-014,P0-015,P0-017,P0-018,P0-019,P0-021,P0-022,P0-023,P0-026,P0-027,P0-028,P0-029,P0-030}/` | G7 | 635.69 MiB | untracked/ignored（20 dirs / 314 files） | 物理 rm |
| `.project-evidence/tests/{P1-026,P1-027,P2-025,P3-022,P3-023,P3-024}/` | G7 | 79.25 KiB | untracked/ignored（6 dirs / 12 files） | 物理 rm |
| `.project-evidence/tests/P5-001/` … `.project-evidence/tests/P5-019/` | G7 | 169.14 MiB | untracked/ignored（19 dirs / 59 files） | 物理 rm |
| `.project-evidence/tests/{PX-039,PX-040,PX-041}/` | G7 | 95.62 MiB | untracked/ignored（3 dirs / 15 files） | 物理 rm；用户已否定 procedural music 路线 |
| `.project-evidence/tests/PX-077-requested-sfx-check-pack/` | G7 | 6.65 MiB | untracked/ignored | 物理 rm；procedural DSP SFX |
| `.project-evidence/tests/{PX-082-multitrack-war-score,PX-082-request-risk-check}/` | G7 | 741.60 MiB | untracked/ignored | 物理 rm；用户已否定手写 multitrack 路线 |
| `.project-evidence/tests/moss-sfx-official-100steps/*.wav`（3 files；保留 `.wav.json` hash sidecar） | G7 | 3.30 MiB | untracked/ignored | 物理 rm |
| `.project-evidence/tests/PX-078-moss-sfx-deployment/*.wav`（1 file；保留 manifest/JSON） | G7 | 140.67 KiB | untracked/ignored | 物理 rm |
| `.project-evidence/tests/PX-079-requested-moss-sfx-pack/**/*.wav`（5 files；保留 manifest/JSON） | G7 | 9.67 MiB | untracked/ignored | 物理 rm |
| `licenses/runtime/` 中下列 29 个非 AceStep/非依赖/非 FFmpeg 旧文件：`internal-dsp-p0-019.v1.json`、`kokoro-*.json`、`llama-cpp-*.json`、`P0-014_FINDINGS.md` … `P0-019_FINDINGS.md`、`P0-021_FINDINGS.md` … `P0-030_FINDINGS.md`、`phase0-sbom.p0-027.json`、`phase4-sbom.p4-026.json`、`phase5-rights-closure.p5-004.json`、`provider-decisions.p0-027.json`、`provider-decisions.p2-025.json`、`qwen3-4b-instruct-2507-q4-k-m.json` | G7 | 231.16 KiB | tracked（29 files） | git rm |

说明：`.project-evidence/tests/P0-020/`、所有明确的 AceStep 音乐证据、`.project-evidence/tests/PX-096-sa3-sfx-acquisition/`、`.project-evidence/tests/PX-097-sa3-sfx-intake/` 绝对保留。AudioFly 的 `.project-evidence/tests/PX-095-audiofly-intake/` 只有 manifest/hash/license snapshots，无大 WAV，故整目录保留；被删的是 G3 的模型缓存。

## G8 空 package

| 路径 | 组 | 体积 | tracked 否 | 删除方式 |
|---|---|---:|---|---|
| `packages/audio-preview/` | G8 | 127 B | tracked | git rm |
| `packages/ui/` | G8 | 116 B | tracked | git rm |

## 需 leader 裁决（默认不删）

| 路径 | 可能组 | 体积 | tracked 否 | 裁决原因 |
|---|---|---:|---|---|
| `docs/adr/` | G7 | 27.49 KiB | tracked（11 files） | plan 明确要求 T5 判断哪些 ADR 值得留；当前全部不删 |
| `.claude/plans/` 中落选模型/旧路线 plan | G7 | `.claude/plans/` 总计 127.75 KiB | untracked | G7 提到删除，但 `.claude/` 又是绝对保留；按硬约束当前全部不删 |
| `.cache/` | G1 | 17.19 KiB | untracked/ignored | 像缓存但未被 G1 点名 |
| `.venv/` | G1/G3 | 534.06 KiB | untracked/ignored | 根 venv 未被 G1/G3 点名；可能仍服务保留工具 |
| `.toolchain/cmake-4.3.4-windows-x86_64/` | G3 | 132.80 MiB | untracked/ignored | 非绝对保留 node/FFmpeg，但可能是保留 Rust/native 构建依赖 |
| `offline-cache/models/Qwen3-4B-GGUF/` | G3 | 0 B（空目录） | untracked/ignored | 落选 planner 线但 plan 只点名 Instruct-2507 |
| `offline-cache/toolchain/` | G3 | 153.22 MiB | untracked/ignored | 未点名；需确认是否被 AceStep/SA3 保留运行时引用 |
| `.project-evidence/tests/{PX-054..PX-060,PX-064,PX-065,PX-067}/` | G7 | 约 83.59 MiB | untracked/ignored | SFX/asset-intake 旧链路中混有 AceStep/未来 SA3 可复用证据，不能自行整块删 |
| `.project-evidence/tests/PX-087-sfx-model-comparison-plan/` | G4/G7 | 474.96 KiB | untracked/ignored | 四候选比较属于删除线，但目录含 SA3 request/evidence；T3 后需 leader 决定保留 SA3-only 子集还是整目录保留 |
| `licenses/candidates/license-matrix.v1.json` 与 `P0-013_FINDINGS.md` | G3/G7 | 23.96 KiB | tracked | 文件混合 AceStep/SA3 与 Kokoro/Qwen/Stable Audio Open 等候选，不能整文件删除；是否裁剪需 leader 决定 |
| `tools/{release,reports,memory,bench,bundle,e2e,licenses,workers}/` 以及对应非 G2/G5 测试 | G6/G7 | 约 696 KiB（tools 本体） | tracked | 与旧发布/证据/probe 线相关，但 plan 未逐路径点名，部分可能仍被保留 CI/schema/core 测试引用 |
| `tools/{reviews,security}/` | G7 | 186.06 KiB | tracked | 有旧 gate 逻辑，也可能保留为新项目通用审核/安全件；需按复用价值逐文件裁决 |

## 绝对保留审计（不在删除表）

- `apps/desktop/` 源码全部保留；仅 G1 的 `apps/desktop/node_modules/` 是可重建缓存。
- `crates/domain/`、`crates/application/`、`crates/infrastructure/`、`crates/ipc/` 全部保留。
- `schemas/` 除 `schemas/unity/`、`schemas/dialogue/`、`schemas/planner/` 外全部保留。
- `tools/project-document/`、`tools/music/`、`tools/jobs/`、`tools/scheduler/`、`tools/modelpacks/`、`tools/ci/`、`tools/schema/`、`tools/ffmpeg/`，以及 `tools/sfx/` 的 SA3-generic 部分全部保留。
- `offline-cache/ACE-Step-1.5-v0.1.8/`、`offline-cache/models/ACE-Step1.5/`、`offline-cache/staging/stable-audio-3-official-source/`、`offline-cache/staging/stable-audio-3-runtime/`、`offline-cache/staging/stable-audio-3-small-sfx/` 全部保留。
- `.toolchain/node-v24.18.0-win-x64/`、`.toolchain/ffmpeg-n8.1.2-22-g94138f6973-win64-lgpl-shared-8.1/` 全部保留。
- `licenses/dependencies/`、FFmpeg license/source-offer/notices、AceStep runtime/findings，以及含 SA3 法务证据的候选材料全部保留。
- `.project-evidence` 中 AceStep 与 SA3 缓存/证据绝对保留；尤其 `P0-020`、`PX-096`、`PX-097` 不得删除。
- `.git/`、`.claude/`、`.ccpanes/`、根构建/工具链锁定文件、`workers/music/`、`workers/sfx/` 全部保留。

## Gate

清单止于 T2。未收到 leader 明确放行前：

1. 不执行 T3 抽取；
2. 不执行任何 `git rm` 或物理删除；
3. 不修改 Cargo/npm workspace；
4. 不联网、不下载；
5. 不触碰任何 AceStep/SA3 缓存与证据。

## Leader 放行后的增补裁决（T3/T4 执行依据）

### T3 SA3-only 抽取与旧 SFX 依赖切断

- 新增 `tools/sfx/sa3-target.mjs`：只承载 `stable-audio-3-small-sfx` 的 request/contract/runtime-invocation；模型 revision、代码 commit、模型/T5Gemma SHA-256、17 文件/3,493,584,212 bytes、fp16/8 steps/CFG 1.0/chunked decode/CUDA、44.1 kHz float 源与 48 kHz PCM24 交付参数均锚定 PX-097 实测证据。
- 新增 `tools/sfx/sa3-provider.mjs`：只保留经验证结构化请求、已验证本地 ModelPack gate、注入式无网络 bridge、输出路径与 SHA-256 校验；不存在 fake/DSP/其他模型 fallback。
- 新增 `tests/fixtures/sfx/sa3-sound-design-spec.v1.json` 与 `tests/js/sa3-target-request.test.mjs`；改接 `tests/js/sfx-modelpack-bridge-px-087.test.mjs`。两项保留测试共 9/9 通过，且已不引用 `tools/planner/`、`schemas/planner/`、planner fixture 或旧四候选 registry。
- 因 SA3-only bridge 已独立，`tools/sfx/sfx-provider.mjs`（fake + procedural DSP + 旧通用 model candidate）、`tools/sfx/sfx-brief-parser.mjs`（依赖待删 planner AudioBrief）及仅验证旧 provider/parser 的非核心测试随 G4/G5 删除。`tools/sfx/sound-design-spec.mjs`、SA3 target/provider、SA3 fixture/test 与全部非 unity/dialogue/planner schema 保留。
- G5 删前引用验证发现，绝对保留的 `tools/music`/AceStep 核心测试直接依赖 planner 的 AudioBrief validator/schema/BGM fixture。为确保 planner 整树仍可真删，通用 validator、schema 和 BGM/非音乐负例 fixture 被等内容抽取到 `tools/music/audio-brief.mjs`、`schemas/music/audio-brief.v1.schema.json`、`tests/fixtures/music/`；所有保留 music/AceStep 引用同步改接并通过 28/28 删前测试。该抽取不改变项目对外命名，后续命名/结构仍留 C 阶段。
- G7 删除混合 `provider-decisions.p0-027.json` 后，保留的 MusicProvider 仍需读取 AceStep gate；故将其中唯一 AceStep 决策按原文抽为 `licenses/runtime/acestep-provider-decision.v1.json` 并记录来源 tag。旧多 provider 决策文件仍按 G7 删除，AceStep 默认 provider 不再引用被删旧文件。

### leader 直接裁决

| 路径 | 组 | 体积 | tracked 否 | 最终裁决/方式 |
|---|---|---:|---|---|
| `.cache/` | G1 | 17.19 KiB | untracked/ignored | 删除；绝对路径校验后物理 rm |
| `offline-cache/models/Qwen3-4B-GGUF/` | G3 | 0 B（空目录） | untracked/ignored | 删除；绝对路径校验后物理 rm |
| `docs/adr/` | G7 | 27.49 KiB | tracked（11 files） | 删除；git rm |
| `.venv/` | 保留 | 534.06 KiB | untracked/ignored | 保留；运行时依赖待 C 阶段验证 |
| `.toolchain/cmake-4.3.4-windows-x86_64/` | 保留 | 132.80 MiB | untracked/ignored | 保留；运行时依赖待 C 阶段验证 |
| `offline-cache/toolchain/` | 保留 | 153.22 MiB | untracked/ignored | 保留；运行时依赖待 C 阶段验证 |
| `.claude/` | 保留 | 当前约 128 KiB+ | untracked | 全部保留；包括并发新增的 design/plan 文件 |
| `licenses/candidates/` | 保留 | 混合法务文件 | tracked | 全部保留，不裁剪 AceStep/SA3 与其他候选混合记录 |
| `.project-evidence/tests/PX-054..PX-067`、`PX-087-sfx-model-comparison-plan/` | 保留 | 约 84 MiB | untracked/ignored | 全部保留；含 SA3 可复用/法务证据，大 WAV 仍仅按 G7 精确行删除 |

### `tools/*` 引用验证裁决

验证边界：四个保留 crate、`apps/desktop`、T5 指定核心测试和 `tools/ci`。仅旧 docs/plan/release/traceability 或待删测试的引用不构成保留理由。

| 路径 | 体积/文件 | 引用判定 | 最终裁决 |
|---|---:|---|---|
| `tools/release/` | 483.41 KiB / 19 tracked | 仅 P5 release 材料及对应测试引用 | 删除；git rm |
| `tools/reports/` | 50.26 KiB / 3 tracked | 仅 P0/P2/P3 旧 gate/baseline/traceability 线引用 | 删除；git rm |
| `tools/memory/` | 5.09 KiB / 3 tracked | 仅待删 `knowledge/` 与入口文档引用，无 crate/核心测试/CI 引用 | 删除；git rm |
| `tools/bench/` | 15.90 KiB / 1 tracked | 仅旧硬件报告/baseline 测试引用 | 删除；git rm |
| `tools/bundle/` | 12.49 KiB / 1 tracked | 仅旧 phase0 thin-slice/baseline 引用 | 删除；git rm |
| `tools/e2e/` | 121.49 KiB / 7 tracked | 仅 phase1/2/3 旧 e2e/gate 测试引用；不在 T5 核心保留测试集 | 删除；git rm |
| `tools/security/` | 17.34 KiB / 3 tracked | 仅旧 phase0/phase5 security/release 测试引用 | 删除；git rm |
| 上述目录对应 33 个非核心 JS 测试 | 180.65 KiB / 33 tracked | 只验证上述旧 gate/tool；与核心保留测试无依赖 | 删除；git rm（P5 19、reports 4、bench 1、bundle 1、e2e 7、security 1，去重后 33） |
| `tools/licenses/` | 3 tracked | 被保留 `tools/ci/Invoke-Ci.ps1` 直接调用，且校验绝对保留的 `licenses/candidates` | **保留待 C 阶段重构**；对应 license 测试也保留 |
| `tools/workers/` | 2 tracked | 被保留 `tools/ci/Invoke-Ci.ps1` 直接调用 | **保留待 C 阶段重构**；G6 删除 probe 后不在本阶段扩展改写 |
| `tools/reviews/` | 12 tracked | 被核心 music/AceStep 测试直接导入（listening recorder、quality review、source preflight 等） | **整目录保留待 C 阶段重构**；G5 明确 dialogue 测试仍按确认行删除 |

对应 33 个删除测试的精确集合：`clean-machine-smoke-readiness-p5-018`、`desktop-core-e2e-p1-024`、`dialogue-security-license-review-p3-022`、`fault-injection-p5-008`、`ffmpeg-release-review-p5-003`、`fuzz-hardening-p5-005`、`hardware-p0-026`、`installer-data-isolation-p5-013`、`install-uninstall-policy-p5-014`、`network-deny-p5-009`、`offline-runtime-profile-p5-012`、`offline-upgrade-readiness-p5-015`、`performance-regression-p5-010`、`phase0-bundle`、`phase1-regression-gate-p1-025`、`phase2-failure-injection-p2-022`、`phase2-gate-p2-025`、`phase2-performance-gate-p2-023`、`phase2-sfx-bgm-e2e-p2-021`、`phase3-baseline-p3-024`、`phase3-dialogue-bank-e2e-p3-018`、`phase3-dialogue-failure-injection-p3-019`、`provider-decisions-p0-027`、`rc-contract-freeze-p5-001`、`rc-materials-p5-019`、`release-compliance-p5-002`、`reproducible-build-readiness-p5-017`、`rights-closure-p5-004`、`rollback-readiness-p5-016`、`security-offline`、`soak-readiness-p5-011`、`tauri-security-p5-006`、`worker-redteam-p5-007`（均为 `tests/js/*.test.mjs`）。

原“需 leader 裁决”表以本增补为最终裁决；未被本增补明确放行的路径仍默认保留。

## T5/T6 执行结果（2026-08-02）

- 还原点保持有效：分支 `cleanup/phase-b`；tag `pre-cleanup-2026-08-02` 锚定清理前 HEAD。
- G1-G8 与 leader 追加确认区已全部执行；删除前 manifest 汇总的逻辑体积为 51.599 GiB。相对还原点共删除 925 个 tracked 文件（原始 blob 合计 9,770,789 bytes），大量模型、运行时、构建缓存与证据为 ignored/untracked 物理文件。
- 校验完成后的末次缓存清理精确删除 4,863 个文件、1,020,995,160 bytes（973.70 MiB）：`target/` 923,841,780 bytes，根 `node_modules/` 94,626,870 bytes，`apps/desktop/node_modules/` 2,526,510 bytes；三处删除后均不存在。
- `cargo metadata --offline --locked --no-deps --format-version 1` 与 `cargo check --workspace --offline --locked` 通过。Cargo 校验生成的 `target/` 已在上述末次清理中物理删除，未为制造“校验后缓存”再次运行。
- 保留 JS 集实际枚举 44 个测试文件、169 个测试，169/169 全部通过（leader 的 166 项验收口径无失败，当前树另多枚举 3 个通过项）。`npm run check:workspace` 通过并校验 2 个实际 JavaScript workspace manifest；离线 `npm ls --workspaces --depth=0` 成功。
- `tests/js/project-derived-index-p1-011.test.mjs` 已改接最小通用 `tests/fixtures/project-document/export-manifest-generic.v1.json`，保留 derived-db 搜索、导出、回滚覆盖，不再引用已删除 Unity bundle fixture；旧 P1-011 命名按裁决留待 C 阶段。
- G8 删除空 `packages/ui`、`packages/audio-preview` 后，同步移除 `tools/ci/check-js-workspace.mjs` 与 `package-lock.json` 中对应静态 workspace/link 残留；未恢复空 package。
- 保护审计通过：`apps/desktop` 源码、四个核心 crate、保留 schemas、`workers/music`、`workers/sfx`、AceStep/SA3 缓存与证据、`.venv`、`.toolchain/cmake*`、`offline-cache/toolchain`、`licenses/candidates`、`.git`、`.claude` 均存在；`schemas/unity`、`schemas/dialogue`、`schemas/planner` 均不存在。
