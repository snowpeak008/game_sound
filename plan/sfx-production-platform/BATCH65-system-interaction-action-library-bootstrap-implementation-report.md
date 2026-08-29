# Batch 65：系统音效动作库引导与门禁数据工作流实施报告

日期：2026-08-23  
状态：`superseded_by_batch66_after_explicit_human_adjudication`  
生产授权：否  
主题完成声明：否

## 1. 本轮目标与真实结论

本轮完成了三项基础设施：

1. 有许可证据的参考语料准入合同；
2. 开发 Agent 不可窥视的 sealed holdout 承诺合同；
3. 从两个 exact A 级锚点确定性提取四个动作原子，并生成四项有界人工评审包。

当前正式事实保持不变：

- 完整主题：`0`；
- validated action library：`0` 条；
- reference corpus：`0` 条已准入；
- sealed holdout：尚未由独立人工或外部评审者构造；
- 本轮四个动作原子：仅为 `pending_human_atomic_review`；
- 机器只批准“可进入有界人工评审”，不能批准语义、材料可信度、复用价值或组合质量。

## 2. 参考语料准入

新增 `system-interaction-reference-corpus-entry.v1` 严格合同。每个准入项必须绑定：

- 单文件来源页与下载 URL；
- 原始文件名、bytes、artifact SHA-256、来源元数据 SHA-256；
- `CC0-1.0` 或 `CC-BY-4.0` 的精确 license URL 与证据 SHA-256；
- 创作者、署名文本、人工权利回执 SHA-256；
- `gate_calibration_reference_only` 用途与 `calibration_only` source-package split。

本轮没有下载、复制或批准任何外部音频。允许值依据 Creative Commons 官方许可说明与 Freesound 官方许可说明设计，但网站声明本身不能替代单个声音的来源页、许可快照和人工权利判断。

参考：

- <https://creativecommons.org/share-your-work/cclicenses/>
- <https://creativecommons.org/share-your-work/use-remix/cc-licenses/>
- <https://freesound.org/help/faq/>
- <https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia/licenses/en>

## 3. sealed holdout 工作流

新增 `system-interaction-sealed-holdout-commitment.v1` 严格合同。有效 commitment 必须：

- 由 `independent_human_or_external_reviewer` 准备；
- 正负样本各至少 2 条，总数至少 8 条，且两类计数必须精确闭合；
- 只向开发侧公开 encrypted archive 的 bytes、SHA-256 和人工准备回执；
- `identitiesDisclosed=false`；
- `contentsKnownToDevelopmentAgent=false`；
- `revealAllowed=false`；
- 加密包只能位于 `.project-evidence/qualification/system-interaction-holdout/`。

因此 Codex 不能自己挑选一批样本后再宣称它是 holdout；一旦开发 Agent 知道条目身份，它就只能是参考/回归数据，不能再承担未知性能验证。

## 4. 四个动作原子的确定性提取

提取计划：

- `schemas/sfx/qualification/system-interaction-atomic-action-extraction-plan.v1.json`
- plan SHA-256：`14ecd7090b48824027cf2430596ecd7545e045c20cbd6a881562ffb8094b5318`
- 算法：`pcm24_stereo_frame_slice_v1`
- 边界淡化：240 frames（5 ms）
- 归一化：禁止
- 增益变换：禁止
- 输出：48 kHz、stereo、PCM24

| 顺序 | 主题 | 动作原子 | 来源 A 级事件 | 帧区间 | 时长 | 技术结果 |
|---|---|---|---|---:|---:|---|
| 1 | clean_digital | data_register | data_sync_completed | 0–9840 | 205 ms | pass |
| 2 | clean_digital | checksum_settle | data_sync_completed | 9840–33600 | 495 ms | pass |
| 3 | dry_tactile | muted_contact | item_docked | 0–7680 | 160 ms | pass |
| 4 | dry_tactile | latch_commit | item_docked | 7680–22080 | 300 ms | pass |

每项同时绑定 source WAV SHA、source score SHA、source phase、realization SHA、excerpt WAV SHA 和独立技术回执 SHA。裁剪不是新声音设计，也没有把完整事件的 A 级结论自动继承给原子片段。

## 5. 人工评审合同

评审包：

- 路径：`outputs/sfx-batch65/system-interaction-atomic-action-review-v1/`
- package：`system_interaction_atomic_action_review_batch65_v1`
- content SHA-256：`b30ff79ec2dec69755b8de8c7734d119bc94c40bda473cc9f9fb91495a681bda`
- 项目内保存文件：`human-response.json`

每个原子必须分别判断：

1. 动作含义是否可辨认；
2. 材料/声源是否可信；
3. 是否没有意外物体、杂音或错误联想；
4. 是否可在同主题内作为参考原子复用；
5. 重复舒适度 1–5；
6. 必填文字说明。

接受必须满足前四项全为 true 且舒适度不低于 3。package submission 固定：

- `combinationAuthorizationGranted=false`；
- `validatedLibraryWriteAuthorized=false`。

即使四个原子全部接受，也只授权“可被动作库条目引用”；任意事件组合仍需独立事件级人审，不能由原子结果自动推导。

## 6. 实施文件

主要新增或修改：

- `schemas/sfx/system-interaction-reference-corpus-entry.v1.schema.json`
- `schemas/sfx/system-interaction-sealed-holdout-commitment.v1.schema.json`
- `schemas/sfx/system-interaction-atomic-action-extraction-plan.v1.schema.json`
- `schemas/sfx/system-interaction-atomic-action-technical-receipt.v1.schema.json`
- `schemas/sfx/system-interaction-atomic-action-review-pack.v1.schema.json`
- `schemas/sfx/system-interaction-atomic-action-review-submission.v1.schema.json`
- `schemas/sfx/system-interaction-atomic-action-review.v1.schema.json`
- `schemas/sfx/qualification/system-interaction-atomic-action-extraction-plan.v1.json`
- `crates/application/src/system_interaction_standard.rs`
- `tools/sfx/system-interaction-standard-contract.mjs`
- `tools/sfx/build-system-interaction-atomic-review-pack.mjs`
- `tools/sfx/serve_local_blind_review.py`
- `tests/js/sfx-system-interaction-standard-stage0.test.mjs`

## 7. 验证结果

- focused Rust `system_interaction_standard`：6 passed；
- focused Node system-standard：7 passed；
- Rust workspace：411 passed，1 个需空闲 NVIDIA GPU 的 SA3 E2E ignored；
- Node workspace：451 passed，1 个 Windows symlink 权限 skipped；
- `npm run check:workspace`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`：PASS；
- Desktop production build：55 modules，PASS。

## 8. 下一道门

用户提交四项原子评审后，后续批次才允许：

1. 把每项 package decision 派生为独立、hash-bound 的 atomic review receipt；
2. 仅将 accepted 原子写入 validated action library；
3. rejected 原子进入永久回归，不做同一架构的参数微调；
4. 使用 accepted 原子设计第一个主题 DAG 根事件或派生事件；
5. 对组合后的完整事件重新进行独立人工语义与质量验收。

## 9. 后续人工结论与纠错

用户随后明确判定：`data_register` 与 `checksum_settle` 两项可接受；`muted_contact` 与
`latch_commit` 两项完全不合格。用户同时指出，这四项所谓“提取原子”只是把完整音效拆成
片段，不能证明动作可以独立生成和调度。

该文字反馈足以淘汰 Batch 65 的“裁切即可形成动作原子”技术假设，但缺少原页面的完整字段，
因此没有伪造 `human-response.json` 或 accepted action receipt。Batch 65 的四条 WAV 只保留为
永久回归证据；不得写入 validated action library，也不得授权组合。后续替代实现见 Batch 66。
