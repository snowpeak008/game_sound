# Batch 82：模型音效 Phase C 只读准备与外部状态边界报告

日期：2026-08-25

## 当前结论

批准计划表中的 Batch C 已完成到首次外部状态授权边界。本批在不下载、不推理、不生成、不训练、不提交人工答案的前提下完成：

1. 两个现有 SA3 post-trained provider 的 capability 与 Prompt compiler projection；
2. 8 项 benchmark × 2 provider 的 16 条 exact Prompt，以及 A1/A2/Round B 共 80 个 provider-specific seed 槽；
3. codec validation 8-pair selection algorithm、人工字段与 8/8 gate；
4. `datasetFamilyHoldout` / `qualificationSpecHoldout` 的 commitment→single reveal→retire 生命周期；
5. nonce-bound pre-review blind package builder；
6. SA3 Medium/Small-SFX 现有资产、base checkpoint 与 native/delivery 身份缺口的只读结论。

所有 checked-in authority 仍为 false。没有 WAV、checkpoint、adapter、真实 codec pair、真实 holdout commitment 或 human response。

## Provider 与 Prompt projection

### 现有 provider 身份

仅准备已存在的两个 post-trained checkpoint：

- `sa3_medium_post_trained`：revision `27b5a21b791b1b033d193a9e1e3ce78493f102f9`，weights SHA `48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5`；
- `sa3_small_sfx_post_trained`：revision `ae12755283df9d62ca39a9b050a39a0b607b8c20`，weights SHA `ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515`；
- 两者继续绑定 runtime/source revision `9ae61a0ae72fb22c80caf00378c61882fff25921` 和 T5 SHA `9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3`；
- capability 证据额外绑定已安装官方 `stable_audio_3/model.py` raw SHA `3a119b295f2dcdfa0b037ddaa6cd886a82a83039f475e9b7e70620d234a4a5a0`，以及本地 worker raw SHA `903365ead6349b2d89de46849d3ced9f4590adac07163514a4ac322b4c8ff556`。

这些仍只是 `core_weights_only` closure，不冒充完整 runnable artifact closure，也不改变既有 `available_unapproved` / `do_not_advance` 的窄场景历史。

### Prompt compiler

Prompt 不再由 Agent 听完结果后临场改写。v1 compiler 只取 benchmark 已冻结的四类声音事实：

`TrackType: SFX, {sourceObject}. {motion} {perspective} {dynamics}`

- 不把 success/forbidden 文案堆入正向 Prompt；forbidden facts 留在人耳 gate；
- negative Prompt 固定为空，因为当前两个 post-trained checkpoint 对 negative/CFG 不具有效控制意义；
- duration 只取 `soundDesignSpec.durationMs.target`，steps 固定 8、CFG 记录为 1；
- 8 benchmark × 2 provider = 16 条 Prompt，逐条保存 UTF-8 SHA；
- seed 使用 `sha256(providerSalt + benchmarkId + trialIndex) mod 2147483647 + 1`，2 provider × 8 benchmark × 5 trial = 80 个固定槽；A1=trial 1、A2=trial 2、Round B=trial 3/4/5。

compiler/source、benchmark suite、Phase A model identity 和 seed salt 都由 validator 外部重算；修改 Prompt、salt、模型 hash、顺序或 seed 后重新自签不能通过。

## Codec gate

codec gate 冻结为：每个 provider/scope 从非 sealed 的 validation split 中，对 4 task 各取 2 个不复用 family，共 8 个 source/reconstruction pair；选择必须在播放前完成。

人工字段只有 `sourceIdentityPreserved`、`temporalEnvelopePreserved`、`materialOrPhasePreserved`、`noNewArtifact`、`comfort`、quality tier、confidence 和原始 notes。五个布尔全 true、tier 为 solid/exceptional、confidence=high 才是单 pair pass；必须 8/8。它只是 codec 上限门，不授予训练、adapter 或生产资格。

当前没有 validation dataset 和 reconstruction，因此四个 provider/scope 计划均明确 blocked，`selectedPairs=[]`，没有代填测试声音或人工答案。

## Holdout 生命周期

两个 holdout 类型都冻结为每域 `4 event/cluster × 2 family × 3 provider seeds = 24 slots`：`datasetFamilyHoldout` 与 `qualificationSpecHoldout`。

当前状态严格是 `planned_uncommitted`：没有 custodian、archive、family/spec/mapping commitment、reveal 或 retirement。开发 Agent 固定 `developmentAgentHasHiddenAccess=false`。

未来只有独立 custodian 提交四个 commitment，且模型、训练 run、checkpoint、Prompt compiler、delivery transform、human schema、唯一谓词和 gate 阈值全部冻结后，才能凭独立 reveal authorization receipt 揭示一次；随后立即 retired，不可复用。修改 Prompt/checkpoint/config/阈值必须升 gate version 并换新 holdout。

## Blind package builder

新增 deterministic pre-review builder：输入 public envelope、sealed control、level-match raw receipts 和至少 128-bit session nonce，校验 exact denominator/order/receipt SHA 后生成 public raw、sealed raw/commitment、两份 canonical SHA 和 nonce-bound outer package。

outer 不含未来 human response，public 不接触 sealed 身份；level-match receipt rebind、session/benchmark/order rebind 均 fail closed。当前测试只用 Batch 81 schema fixture，不是实际试听包。

## Phase 2 只读结论

- Medium/Small post-trained 的现有核心权重真实存在，可重用旧 exact bytes 证据；同一历史结论不得借本批变成当前六维 pass；
- Medium-base 与 Small-SFX-base 均缺失；`pytorch_lightning`、`dill` 和 forward/backward/save/load preflight 也未完成，`trainableNow=false`；
- 当前 worker 在 `wrapper.generate()` 后取得 44.1 kHz model output，但在赋给 `raw_waveform` 之前先重采样到 48 kHz。因此历史 `raw.wav` 实际是 delivery input，不是 model-native raw；
- 已存在的历史输出不能在不 rerender 的情况下补出丢失的 native raw identity；
- Batch 81 三阶段 result schema 已为未来 provider adapter 冻结 `model_native_raw → delivery_input_48000 → delivery_final`，但本批没有修改 worker，也没有 rerender。

## 产物与 SHA-256

### Schema

- provider projection：`704e2d64385b68e0b91852f254bf4342b2e5b260797297c9c39a86b05b18dc21`
- codec gate plan：`234125451ac145f044eaf805dbad8caefa5c7044dfbbc721ed9869cba1016afc`
- codec human review：`b4a6c43e3abbbb7c3bfb1b77a351b26e39cf32d288c09bce4fa741db0a676746`
- holdout lifecycle：`c67dfc2976362abf84ea5ebd123e041ae64c4449470eec963dca9e8cce5daa76`
- Phase C readiness：`f8d99738171462e8a963304b5e5eafe6170981a978ea7e3cca6b6f89a92e6a43`

### 实现与测试

- contract/compiler/builder：`069686e98438bdfa8a6a3d1da99aff65b42afaf4753dca394b15cf787ad49fbc`
- Node focused test：`2a2b6bf890befa8484240d8f35e9d2715feac83ff3eb1c2e3ab325ae07c142b0`
- Python focused test：`9eef585f1bab5c0b2bc7d6fcf629ac6dfe9b0acf92f2e812f19609f5d947f176`

### Checked-in no-authority evidence

- provider projection：`1079cf47a590f2d9e127092e599300081206a4eda09848c59c7595c81831bf31`
- codec gate plan：`8a5c4d18d69ddf1e3ed98438b9cef2b81278e0295f6c7caa2818e6bcc9077366`
- holdout lifecycle：`c491f3f93eb9243f8fc70511d9ab0a815de8efd0e8fb4f314459aa9bb9b38d68`
- Phase C readiness：`aa42f49411666d8466d40ff3967630919b0bf37a66cd1b6f1e66832874dbe584`

## 验证

- Batch 82 Node focused：9/9；
- Batch 82 Python strict/meta-schema/file-evidence：16/16；
- Batch 80–82 组合回归：Node 28/28、Python 64/64；`npm run check:workspace` 通过 2 个 JavaScript workspace manifest；
- exact 16 Prompt、80 seed、4 codec scope、2 holdout type、24-slot denominator、8/8 predicate均有机械断言；
- 负测覆盖 Prompt/seed/salt/model identity/scope task/authority rebind、codec duplicate/7-of-8、伪造 committed/revealed/retired、invalid UTC、level receipt rebind；
- Python 复核现有两个模型的核心文件 size、官方 runtime source、local worker、Phase A evidence 和 readiness file SHA；
- C worktree 不保留 `node_modules` 或临时 loader；当前 Node focused 使用 D 主检出区已安装且根 package/lock 正式声明的 Ajv 8.20.0，只作本地测试解析；
- 没有 Rust 变更、WAV、权重、训练输出、adapter 或 human response。

## 停止点与下一授权

Batch A–C 的准备性开发已到首次外部状态边界。下一步不能由 Agent 自行执行：接受 gated 条款或下载 base/new checkpoint、安装训练依赖、启动 GPU 推理/生成/训练、intake 数据或指定独立 holdout custodian、启动真实人工评审服务。

当前状态是 `awaiting_phase3_model_or_base_checkpoint_intake_authorization`。授权前应先提交 exact model/revision、文件清单与 bytes、下载目的地、条款脚注、GPU/磁盘预算和固定 Round A 分母；不能笼统授权“把几个模型都下了再挑”。

2026-08-25 只读查询得到当前官方 HEAD：

- `stabilityai/stable-audio-3-medium-base`：`b32993f73c3bdc3864043a72d8032606bba737c8`，官方 tree 显示仓库约 14.3 GB，其中 model 约 9.22 GB、SVD bases 约 3.84 GB；
- `stabilityai/stable-audio-3-small-sfx-base`：`cc5ddb990e30daa68336ac61c140c37c7033ab7c`，官方 tree 显示仓库约 4.76 GB，其中 model 约 2.27 GB、SVD bases 约 1.27 GB。

两者均为 gated repository；未登录 API 拒绝返回 exact blob manifest。因此当前数字只能用于体量预判，不能冒充 exact bytes 授权清单。正确的下一步是用户先明确授权并自行完成/允许 gated 条款访问，仅枚举 exact manifest；随后再单独决定下载哪个 checkpoint，不能把条款访问与权重下载合并为一次隐含授权。

> 后续状态（2026-08-25）：用户已单独授权 metadata-only gated repository access。Batch 83 已通过 `blob:none` bare partial clone 与 `GIT_LFS_SKIP_SMUDGE=1` 枚举两个仓库的 exact 18-file tree/LFS pointer manifest，LFS object count 保持 0；本段“尚无 exact manifest”只保留为 Batch 82 当时的历史停止点。详见 `BATCH83-model-generated-sfx-gated-manifest-enumeration-report.md`。
