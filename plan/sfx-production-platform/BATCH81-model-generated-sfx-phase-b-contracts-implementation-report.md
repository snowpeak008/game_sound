# Batch 81：模型音效 Phase B 合同闭包实施报告

日期：2026-08-25

## 当前结论

`MODEL-GENERATED-SFX-QUALITY-ADAPTATION-DEVELOPMENT-PLAN-v1` 的表中 Batch B 已完成。本批只建立下一阶段执行必须经过的严格合同、跨文件哈希闭包与 fail-closed 测试：

1. 一次性生成 attempt ledger、独立 inference-start record 与 write-ahead retry 状态机；
2. model-native raw、48 kHz delivery input、delivery final 三层结果身份；
3. training parent、inference host、training run 与 adapter manifest 的分离身份；
4. attenuation-only level-match receipt；
5. public envelope → sealed pre-review control → outer package → human response → post-review reveal 的无环五层盲听 DAG；
6. 唯一人工高质量谓词、A1 / Round B / Round C 机械停止与晋级公式。

本批没有下载模型、接受条款、调用模型、生成音频、运行训练、启动人工评审服务、提交人工答案或修改生产注册表。`tests/fixtures` 中的 succeeded attempt、technical result、planned training、planned adapter 和 human response 都只是 schema/哈希测试夹具，不是发生过的运行、训练或人工验收证据；其全部 generation/training/qualification/production authority 保持 false。

实际编号采用 Batch 81；逻辑阶段仍是批准计划表中的 `B`。

## 一次性 attempt 与结果闭包

### write-ahead 状态机

attempt 合同固定：

- `prepared` 尚未发起推理，不能有 fsync receipt、音频 bytes 或 failure；
- 发起首次推理前，必须先原子持久化并 fsync `inference_started`，`inferenceStartedDurable=true`；
- 推理开始后或观察到任意音频 bytes 后，崩溃/unknown state 只能进入 `failed_non_retryable`；
- 只有 `preflight_file_lock`、`preflight_output_volume_unavailable`、`preflight_worker_spawn_failed` 三个明确发生在推理前的错误可以 retry；
- retry 必须创建新 attempt ID 和新 write-once output directory，同时保持 benchmark position、request/runtime closure 和 seed 完全不变；
- 不允许覆盖旧目录，也不允许把 runtime/seed 漂移伪装成 retry。

fsync receipt 绑定一个独立 write-ahead record 的 raw SHA，而不把 attempt ledger 自身哈希写回自身，避免自引用哈希环。非白名单但发生在推理前的合同错误可以终止为 `failed_non_retryable`，不能为了“可重试”伪装成已开始推理。

这关闭了“worker 已经开始采样，但 crash 后未记账，再补抽一个更好 seed”的窗口。

### 三层音频身份

result 合同强制三个固定顺序、不同 SHA 的 stage：

1. `model_native_raw`；
2. `delivery_input_48000`；
3. `delivery_final`。

每层分别保存 bytes、frames、sample rate、channels、bit depth 和 encoding；48 kHz 重采样 receipt、delivery transform profile 与 transform manifest 单独绑定。机器只能写 `technical_complete`，同时固定 `semanticAndQualityNotMachineProven=true`；机器技术通过不能转成人耳质量通过。

## 训练与 adapter 身份

training-run 合同分别冻结：

- exact training parent 与 inference host checkpoint/revision/weights/config/codec/text-encoder；
- dataset/split manifest 与两个 sealed holdout commitment；
- trainer source/dirty patch/argv/config/driver/CUDA/Torch；
- Python/NumPy/Torch/CUDA RNG、sampler state、loader order、latent cache；
- fresh/resume 的 optimizer/scheduler/RNG/sampler-position 语义；
- steps、checkpoints、wall time、GPU-hours、模型盘、输出盘与 pagefile 预算。

adapter manifest 绑定 training-run canonical SHA、parent/host、config、training seed、target module 名称/shape/dtype 与 load recipe。training parent 和 inference host 不得合并成同一个 checkpoint；adapter 只能处于 `provisional_unqualified`，不能自附 qualification receipt，也不能自行翻转 qualification/production authority。

本批夹具状态是 `planned_not_executed` / `planned_unmaterialized`；没有 adapter 文件。

## 五层盲听证据 DAG

### 无环顺序

1. `publicListenerEnvelope`：只含 blind item、任务、目标材料、success criteria、精确 served WAV SHA 和播放协议；禁止 model、adapter、prompt、seed、runtime、dataset、training-run、machine score/path 等身份泄漏。
2. `sealedPreReviewControl`：评审前冻结 item→attempt/model/adapter/runtime/dataset/prompt/seed/slot 映射、plain/adapter 平衡方案和固定分母；明确不含人工字段，也不绑定未来 outer package。
3. `outerReviewPackage`：绑定 public canonical SHA、sealed control canonical SHA 与 sealed raw commitment；不包含未来 human response。
4. `humanResponse`：write-once 保存 reviewer/time/session nonce、逐 item served WAV、播放证据、六维、四个 scope 专项字段、tier、confidence、原始 notes，以及 blind pair decision；不出现 adapter/plain 身份。
5. `postReviewReveal`：只能在 human response 后生成；绑定 human raw/canonical SHA 和揭示的 sealed raw/canonical SHA，再由服务器派生 item pass 与 pair winner。

因此不存在 package 预先承诺未来 human response、human response 反向进入 pre-review control 的哈希环。

### 播放与人工谓词

- UI：单次播放后必须完成一次 8 连播，间隔 `max(duration+200ms, 700ms)`；
- 游戏魔法：单次播放后必须完成一次 3 连播，间隔 `max(duration+500ms, 2500ms)`；
- onset tolerance 固定 25 ms；
- 个体 `humanHighQualityPass` 仅在六个共同字段全 true、四个 scope 专项字段全 true、tier 为 solid/exceptional、confidence=high、所需播放序列完整时成立；
- pair decision 只允许 `blind_left | blind_right | tie | both_reject`，adapter/plain 映射仅在 post-review reveal 派生。

测试夹具里的两个 item 都派生 pass，只用于证明公式；它们没有对应真实音频和真实用户提交，不能进入资格矩阵。

## level match 与发现的闭包错误

pair preference 使用独立的 attenuation-only level-match receipt：

- 只衰减较响成员，不允许 amplification；
- 最大衰减 6 dB、容限 ±0.5 dB、可听下限 -42 dBFS；
- 前后 RMS/peak 必须与 attenuation 数学闭合；
- `unresolved_level_mismatch` 不允许派生 adapter 或 plain winner，并且该 slot 的 adapter 不能 pass；
- level-matched 文件只服务 pair preference，不替代个体 delivery-final 结论或产品资产。

实施中发现最初 public 合同只有一组 item WAV，无法同时表达“个体质量听原始 delivery-final”和“pair preference 听 level-matched 副本”。若简单把 item 改绑衰减 output，又会污染个体六维结论。最终结构明确拆开：public item / control / item review 绑定原始 delivery-final；public pair 与 pair decision 另行绑定左右 level-matched WAV；receipt 的 inputs 必须等于两个 item final，outputs 必须等于两个 pair WAV。全链已重签，并新增 input/output 混用与绕过负测。

## 停止与晋级公式

- A1：每个 scope 独立 4 task，至少 3/4 才进入 A2，不跨 UI/魔法连坐；
- Round B：每 task 至少 2/3、总计至少 8/12、codec 8/8、parent/host 已注册；dominance 要求任何 task 不回退且总计至少 +3；无唯一 dominant 时只能进入 `awaiting_tied_candidate_budget`，Agent 不得主观选便宜模型；
- Round C：精确 8 spec × 3 unique generation seeds = 24 slots；每 spec adapter 至少 2/3 且不低于 plain，总计至少 16/24，adapter pair wins 比 plain 至少多 5；unplayable/unresolved slot 不能算 adapter pass。

## 产物与 SHA-256

### Schema

- attempt ledger：`51e1e19ee815c3b0dd8f3a4bb667717b5cd8311ed31bea967e0cfb9a5a86dd48`
- inference-start record：`53104d47153481234d883f44513ac5293dd4b9bed790ef615557984106c9e86c`
- result：`cd34b73cda290377c914415de6dbac2191eba097dc1ef8291a75108df466924b`
- training run：`4d8c824855d385eb01f4b2d98b680a2258c9ba73cd201ef6196c45702e897975`
- adapter manifest：`20baa07ccb18b6a5e3312730140e7fb6f07c3309c3d18fe289710fbadfe689be`
- level match：`5986dedf62b7cbc4f9aa36ffb014282c4023a9d0e6dfda6bc00e25982c4629ae`
- public envelope：`6adf88c4131f4465b877f2b84f36dcc119058eb848dd7c68498a3d07a8a4e7b6`
- sealed control：`e64911e9a8d4e95a895031ff6a27b5dd0d1b3ff0c3e476ef427c861ca4c9037a`
- outer package：`b235a1b59a0128af73f5bad77f3eacc3740dfaff558901232dc765987dcc5b67`
- human response：`f9375f0d454de719c18bd3df2851dbb605bf4bfc57876e6e21daec6011c618f0`
- post-review reveal：`135217861307feb34f92f9845ee07ab88c8787ac4250ea01d869276f39da341e`

### 实现与测试

- cross-document validator：`35548821f1ba68c2f4551a4208396018754a639f8e38d9be508c8861c829cebe`
- Node focused test：`c37fc9bdd9dd7b8b249567a13113fc61019cac7859c69d5647669a42dc3d38e6`
- Python strict/meta-schema test：`4b6cfadb3f34181f0ebf059514eca59bc3018a098b10d80e322070ae47bfbc28`
- inference-start fixture raw：`473a17311e837b10c009e44b63beca0ec27e40740ea6d8a196cbb15f92e3662c`
- level-match fixture raw：`43b4e51005e7765ea6260c0f62f5a972df7f7763b68ce452768a050339af5178`
- public fixture raw：`85387fafba4014ae8edba5205ebfd9fabd46aecd6ed6bf0d2f23f1a80add9044`
- sealed-control fixture raw：`fe52846dd861b5a09fc083cd6aca68a5b7c35fcb15a1e7b28ded5081b1af8733`
- human fixture raw：`9cfe8f20e68274a3b068924815fddfd5231fabaf4a55b28fe2402bed672b2121`

## 验证

- Node focused：13/13 通过；其中 CLI 子进程使用标准 `node` 命令，无 loader 注入；与 Batch 80 合并回归为 19/19；
- Python Draft 2020-12 meta-schema、严格解码、hash DAG 与 authority：29/29 通过；与 Batch 80 合并回归为 48/48；
- Node 与 Python 都拒绝重复键；Node 额外拒绝非法 UTF-8 和形似时间戳但并非真实 UTC instant 的日期，所有 schema 拒绝 unknown top-level/nested fields；
- 负测覆盖 inference crash window、retry 后 seed/runtime rebinding、阶段身份合并、parent/host 合并、adapter 自我资格、level amplification/数学漂移/双侧衰减、身份泄漏、item/pair 重复与换序、served WAV/review/outer/control rebind、level-match output 绕过和 unresolved winner；
- A1 / Round B / Round C denominator、tie budget、unique seeds、nonregression 与 win margin 已机械覆盖；
- `node --check`、Python focused、`git diff --check` 通过；
- C worktree 没有持久 `node_modules`，测试后已移除临时只读依赖 junction；根 `package.json` / lock 的正式 Ajv 8.20.0 声明沿用 Batch 80；
- workspace 声明 Node `24.18.0` / npm `11.16.0`，当前 shell 实际为 Node `24.15.0` / npm `11.12.1`；focused tests 与 workspace check 均通过，但 `npm --offline --dry-run` 如实给出 `EBADENGINE` warning。本批未联网或替换用户工具链；
- 没有新增 WAV、模型权重、训练 checkpoint、adapter 或真实人工 response。

## 下一步与授权点

Batch B 已到诚实终态。后续仍需按计划补齐 provider/compiler projection、codec/holdout 的执行合同，并进入 Phase 2 的现有 SA3 资产只读基线与缺口报告；这些都不要求下载或生成。

第一次会改变外部状态的步骤仍是新模型/base checkpoint intake、依赖安装、GPU 生成、训练或真实人工评审服务，必须先向用户明确模型/revision、条款、bytes、路径、固定分母与资源预算并取得单独授权。本批不自动进入这些步骤。
