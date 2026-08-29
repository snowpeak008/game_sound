# Batch 4 Independent Review 01

- 审查日期：2026-08-15
- 审查对象：`BATCH4-layered-postproduction-development-plan.md` 所定义的 Batch 4 最终工作树
- 审查方式：不同于实现者的只读、对抗性复核；未运行网络、模型、GPU、真实试听、qualification/route/evidence 写入，也未运行会重写 PX-088 evidence 的 `npm test`
- 结论：**PASS**
- Finding 计数：**P0 = 0，P1 = 0，P2 = 0**

## 1. 审查结论

当前最终工作树满足开发计划第 2、3、4、5、6、7、9、10 节所冻结的 Batch 4 边界。未发现可复现的 Batch 4 P0/P1/P2 缺陷，因此满足“不同 reviewer 且 P0/P1/P2 全为 0”的退出条件。

审查期间曾对中间工作树提出 descendant artifact reader、odd mono PCM24 RIFF padding、mastering exact-source lineage/profile fingerprint、跨 Rust/Ajv relativePath、audit exact shape/metrics、Desktop wire 等价以及 Python/JavaScript canonical number identity 等对抗性问题；实现者在本报告定稿前完成修改。以下结论与命令均针对这些修改之后的最终工作树，相关问题已通过静态检查、mutation/behavior tests 和全量回归关闭，不计为当前 finding。

## 2. 逐项证据

### 2.1 当前 Batch 3 reviewed-source rebinding 与真实 eligibility

- `crates/application/src/sfx_candidate_review.rs:746-947` 的 `resolve_postproduction_source` 从当前 durable Batch 3 extension 重新解析 request/intent/candidate/technical assessment/current human review/private package/artifact，而不信任调用方复制字段；layer 与 finished purpose 使用独立的 `usable_as_layer` / `usable_as_finished_effect` 判断。
- `crates/application/src/sfx_candidate_review.rs:1496-1645` 在已保存 Batch 4 source 每次 ProjectDocument validation/restart 时重算当前 Batch 3 binding，验证 package/slot/candidate、technical pass、current review、purpose eligibility、artifact kind/SHA 和 A/B preference。
- `crates/application/src/sfx_postproduction.rs:1902-1984` 对 extension 中每条 source 再调用上述 current-review validator；stale/replaced review、source/artifact substitution 均 fail-closed。
- application focused/full tests 覆盖 technical reject、layer-only/finished-only、stale review、hash substitution、restart rebinding；最终 application 测试为 125 unit，并在 workspace full regression 中通过。

### 2.2 Append-only、event/reference、CAS/restart

- `crates/application/src/sfx_postproduction.rs:2055-2326` 验证 extension 的对象集合、event count/head、连续 sequence、previous hash、event hash、object id/kind/ref 一对一闭包；历史 composition/promotion revision 通过 supersedes 保存，不允许 edit/delete/orphan/wrong-kind。
- `crates/application/src/sfx_postproduction.rs:2328-2368` 只通过 append event 更新 head/count；service 写入使用 ProjectDocument CAS conflict reload/retry，并保留其它 extension。
- 50-way composition/mastering/promotion 并发、冲突、重启与多 extension 保留测试均通过；workspace full regression 中 concurrency 4/4、restart 4/4 通过。

### 2.3 Composition 不可变性、PCM24 RIFF 与路径/hash closure

- `crates/infrastructure/src/sfx_postproduction.rs:35-119` 的 Batch 4 专用 `SfxPostproductionArtifactReader` 允许 managed root 下安全 descendants，但拒绝绝对路径、反斜杠、空/`.`/`..` segment、非 ASCII grammar、symlink/alias/escape，并在返回 bytes 前重算 SHA-256。
- `crates/infrastructure/src/sfx_postproduction.rs:1101-1234` 严格解析 RIFF/WAVE、RIFF size、fmt size、byteRate、blockAlign、PCM24、唯一 fmt/data chunk、truncation 与 canonical zero padding；`crates/infrastructure/src/sfx_postproduction.rs:1236-1280` 对 odd-size mono PCM24 data 写 zero pad 且 RIFF size 包含 pad。
- `crates/infrastructure/src/sfx_postproduction.rs:1668-1703` 对 odd mono round-trip、missing/nonzero pad、duplicate chunk/RIFF field mutation 做行为测试；composition 测试还验证 raw/source bytes 不变、同 bytes replay 幂等、不同 bytes 冲突。
- `schemas/sfx/sfx-postproduction-extension.v1.schema.json:85-101` 与 Rust/infra reader 使用一致的严格 relativePath、PCM24 48 kHz、mono/stereo 合同；Node mutation 覆盖 `foo//bar`、`foo/./bar`、`foo/../bar`、尾 `/`、非 ASCII、反斜杠与盘符。

### 2.4 九 profile、mastering identity 与 audit

- `crates/application/src/generation.rs:235-248` 冻结九个 profile 的 SHA-256 fingerprint；`schemas/sfx/sfx-postproduction-extension.v1.schema.json:174-187` 将 profile 与 fingerprint 一一绑定，`tests/js/sfx-postproduction-batch4.test.mjs:217-229` 用 JavaScript canonical JSON 重算全部九项并核对 Rust/Ajv。
- `workers/shared/sfx_mastering.py` 的 bounded canonical JSON 递归将 finite integral float 归一为 JSON integer identity，并拒绝 non-finite；`tests/python/test_sfx_mastering_profiles.py` 覆盖 `1.0 -> 1`，最终指定 offline Python 10/10 通过。
- `crates/application/src/sfx_postproduction.rs:2378-2397` 以完整 `SfxMasteringVariantSourceV1` canonical hash 作为 source lineage，并将 source lineage + profile + policy version + frozen fingerprint 作为 mastering identity；同 WAV SHA、不同 reviewed/composition source 不会被错误合并，且不能组成同 lineage comparison set。
- `crates/application/src/sfx_postproduction.rs:1587-1636` 验证 raw/source hash、mastered/audit closure、PCM24 facts、policy/profile/fingerprint、fixed metrics、pass 和至少 3 actions；`crates/infrastructure/src/sfx_postproduction.rs:679-905` 对实际 worker output 与三份文件重新绑定。
- `crates/infrastructure/src/sfx_postproduction.rs:743-839` 要求 audit exact root key set、request fingerprint、文件名/hash/audio facts、pass/empty failures、3..64 typed actions 与 frozen profile fingerprint；`crates/infrastructure/src/sfx_postproduction.rs:935-1030` 验证 discriminator 对应 exact action fields、finite/domain bounds、exact 9-key metrics 和 `clip_sample_count=0`。
- `schemas/sfx/sfx-mastering-audit.v1.schema.json:45-103` 与 Rust validator 同步约束 typed actions、48 kHz PCM24 与 channels `[1,2]`；mono/stereo、missing/extra metric、wrong action discriminator、profile drift/tamper mutation tests 通过。

### 2.5 Verified audio、Desktop 人工门禁与禁止范围

- `crates/application/src/sfx_postproduction.rs:1068-1118` 只从当前 variant 的 hash-bound mastered artifact 生成 opaque playback token 和 bytes，不向 IPC 暴露 managed path。
- `apps/desktop/src/sfx-postproduction/SfxPostproductionPanel.tsx:25-121` winner 初始为空；comparison 改变时清空；只有用户 radio 选择、human reviewer id、safe meaningful notes 和当前 set 绑定同时成立才能 submit。
- `apps/desktop/src/sfx-postproduction/SfxPostproductionPanel.tsx:130-152` 每个 variant component 自持 player state/audio URL，verified binding 成功后才出现 waveform/player；A/B seek 与 loop 独立，无默认 winner。
- `apps/desktop/src/sfx-postproduction/contracts.ts` 是完整 Batch 4 wire projection；`apps/desktop/src/sfx-postproduction/ipc.ts` 只暴露 Batch 4 查询/显式操作，没有 provider/model/path/runtime knobs。
- `crates/application/src/sfx_postproduction.rs:699,840,956,1036,1058,1172,2000` 和 `schemas/sfx/sfx-postproduction-extension.v1.schema.json:46,79,136,211,242` 均固定 `qualificationGranted=false`；未发现 route/dispatcher/release/evidence 写入口。

## 3. 独立执行的验证

以下命令均在 `D:\WorkWork\Assist\music_and_sound` 离线执行：

| 命令 | 最终结果 |
|---|---:|
| `cargo test -p timbre-application --locked --offline sfx_postproduction` | 5 passed |
| `cargo test -p timbre-infrastructure --locked --offline sfx_postproduction` | 5 passed |
| `cargo test -p timbre-ipc --locked --offline` | 13 passed |
| `cargo test --workspace --locked --offline` | **328 passed, 1 ignored**；ignored 为显式声明的真实 NVIDIA GPU/本地 SA3 E2E |
| `node --test`（Batch 0、1、2、3、4 与 mastering profiles 六个 focused 文件） | **36 passed, 0 failed** |
| `node --test tests/js/sfx-postproduction-batch4.test.mjs tests/js/sfx-mastering-profiles.test.mjs` | 14 passed |
| 本机系统 Python：`python -m unittest tests.python.test_sfx_mastering_profiles tests.python.test_sfx_postprocess` | 10 run，6 passed / 4 skipped（系统解释器无可选 torch/torchaudio） |
| 已安装只读离线 SFX venv Python：同一 `unittest` 命令 | **10 passed, 0 skipped**，13.553s；未加载模型/GPU |
| `npm run build --workspace apps/desktop` | PASS，50 modules transformed |
| `npm run check:workspace` | PASS，2 manifests |
| `cargo fmt --all -- --check` | PASS |
| `git diff --check` | PASS |

未运行 `npm test`，原因是已知 PX-090 路径会重写本任务明确禁止写入的 PX-088 evidence。改用开发计划指定的 Batch 0–4 focused Node 集合完成合同回归。

PX-088 只读复核 hash：

- `.project-evidence/tests/PX-088-music-quality-contracts/contracts.json`：`6DF32733C570F3B8C87F8C899BFB2EE938F01D864806BA5EFF3930F8BD896B78`
- `.project-evidence/tests/PX-088-music-quality-contracts/manifest.json`：`E98725679B89417C75DDA3F04F3E4C624E04A8FF5844B00302AC9987CFC26DD7`

## 4. 实施报告与工作树核对

- `BATCH4-layered-postproduction-implementation-report.md:89-100` 的最终计数与本次独立复跑一致：application 125、infrastructure 118、IPC 13、workspace 328/1 ignored、Batch 0–4 Node 36、Desktop build 50 modules；profile canonical/fingerprint、odd mono、relativePath、mono/stereo audit 等声明均有当前源码和测试支持。
- 工作树在本审查前已包含大量 Batch 0–4 与更早项目变更以及既有删除/未跟踪文件；这些不是 reviewer 产生，也不作为 Batch 4 finding。reviewer 唯一新增任务文件为本报告，没有修改生产代码、测试、schema/profile、计划、实施报告、evidence 或记忆。

## 5. 最终判定

**PASS — P0=0，P1=0，P2=0。**

Batch 4 可在主任务中按计划标记完成；本报告不授权 qualification、release、evidence 变更，也不启动 Batch 5。
