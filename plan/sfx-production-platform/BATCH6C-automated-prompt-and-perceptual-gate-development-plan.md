# Batch 6C：自动 Prompt 编译与感知质量门禁开发计划

- 状态：6C-A / 6C-B / 6C-C 第一轮已执行；自动搜索未发现完整 category pass，6C-D 未触发
- 起因：Batch 6B 的 48 条固定试验中，21/24 组被人工判定双方均不合格；自动技术 QA 却通过 36/48，且其中 30 条仍不具备人耳可用性
- 目标：把用户从日常 Prompt/音频迭代循环中移除；由机器自动产生、筛选、回归和拒绝 Prompt profile，只在模型、runtime、编译器或 evaluator 版本发生变化且自动门禁已通过时，进行一次最多 8 组的最终校准
- 非目标：不通过追加 seed 稀释失败结果；不让 AI 代替最终 qualification authority；不因为自动分数通过就直接升级 production route

## 1. 核心原则

“合格 Prompt”不能定义为一段孤立文本。它必须是下列身份闭包：

`intent + prompt compiler profile + duration policy + provider/model/runtime + evaluator profile + frozen stability matrix`

只有整个闭包在固定场景与冻结 seed 上通过语义、感知质量、结构和稳定性门禁，Prompt profile 才能被标记为 `diagnostic_candidate_passed`。普通业务生成不得要求用户逐条验收。

## 2. Batch 6B 已证明的事实

1. 本地模型实际使用 8 steps、CFG 1.0；`rf_denoiser` 在 sampler 未显式指定时仍会选择 `pingpong`，因此正式运行并没有误用 sampler。
2. 当前 Prompt 编译器输出约 67–96 tokenizer tokens，使用 `Play`、`designed as`、`recognizable by`、`involving` 等指令式拼接语言。
3. Stability AI 的 Stable Audio 3 Prompt Guide 说明模型训练文本接近 Freesound/AudioSparx metadata；SFX Prompt 应包含 core source、action、production/recording characteristics，并建议使用 `TrackType: SFX`。
4. 当前编译器没有使用 `TrackType: SFX`，并把 provider 不支持的 forbidden/negative 语义混入正向长描述。
5. 两种现有 Prompt strategy 的人工均分完全相同，均为 1.541667/5，没有任何 pair 出现明确策略胜者。
6. 机器房环境音 6/6 可用，但 UI、impact、foley 与森林环境音大面积失败；因此既存在模型能力边界，也存在 Prompt/时长适配问题。

## 3. 新的模型原生 Prompt 编译器

新增只用于诊断的 `SfxNativeCaptionProfileV1`，第一轮固定三个候选，不允许自由扩张：

### 3.1 `metadata_sfx_tagged`

语法：

`TrackType: SFX, {core source} {single action}. {recognizable acoustic body and tail}. {recording perspective and room character}.`

### 3.2 `natural_sfx_caption`

语法：

`A {production character} recording of {source} {action}. {onset, body, tail}. Heard {perspective} in {space}.`

### 3.3 `concise_event_caption`

语法：

`{source}, {action}, {materials}, {energy}, {short acoustic signature}, {space}.`

共同限制：

- 英文 caption；
- 24–64 个本地 T5 tokenizer tokens；
- source、action、至少一个 recognition cue、perspective/space 必须显式进入；
- one-shot 必须表达 single/once；loop 必须表达 continuous/steady/seamless；
- 不出现 `Play`、`designed as`、`recognizable by`、`involving`、`forbidden`、`must not`；
- forbidden artifacts 不进入正向 Prompt，而是进入自动 evaluator 的 confuser/negative 文本集合；
- 不允许 provider/model/path/seed/steps/CFG/sampler 等控制从 public intent 进入 Prompt；
- Prompt profile、compiler version 与 canonical SHA-256 必须写入私有 lineage。

示例，UI confirmation：

`TrackType: SFX, a warm two-note digital confirmation chime rising from low to high once. Rounded clean attack, short controlled decay, close and dry stereo interface sound.`

示例，wood crate impact：

`TrackType: SFX, a medium wooden crate drops once onto a hard stone floor. Solid contact, short woody resonance and a small hardware rattle, recorded two meters away in a dry stone room.`

## 4. Duration policy 与 Prompt 一起版本化

Prompt 不能脱离时长单独验收。新增 `SfxNativeDurationPolicyV1`：

- UI/foley/short impact：对 `target_ms`、1.5 s、3.0 s 三个固定 render window 做自动诊断，不直接假设越短越好；
- 只允许通过事件 onset/body/tail 检测后确定可裁切窗口，禁止简单截取长音频的开头；
- ambience 使用原始 10 s 目标并检查 stationarity、dominant-event intrusion 与 loop seam；
- duration profile 变化必须产生新 hash，不得覆盖旧结果。

第一轮只比较上述固定窗口；不允许动态试到“听起来满意”为止。

## 5. 自动感知门禁

新的自动门禁由四层组成，现有技术 QA 只保留为第一层。

### 5.1 Artifact/Signal QA

- 复用 PCM24、sample rate、channels、hash、clipping、silence、duration、tail/loop 等现有严格检查；
- 该层只回答文件和信号是否有效，不再命名为整体 `technical_pass` 或质量通过率。

### 5.2 CLAP semantic margin

引入本地、hash-pinned 的 LAION CLAP evaluator：

- 正向文本：从 provider-neutral intent 编译的独立 evaluation caption，不复用生成 Prompt 原文；
- confuser 文本：intent 的 forbidden artifacts、同类别错误事件和 Batch 6B 已观察失败概念，例如 `chainsaw noise`、`white noise only`、`repetitive high-frequency tapping`、speech、music；
- 计算 `positive_similarity - max(confuser_similarity)`，使用 margin 而不是单一绝对相似度；
- one-shot 同时计算事件数/动作类别 margin；ambience 计算目标 bed 与 dominant-event confuser margin。

CLAP 用于语义/目标匹配，不用于单独判断制作质量。

### 5.3 Audiobox Aesthetics

引入本地、hash-pinned 的 Meta Audiobox Aesthetics evaluator，读取：

- Production Quality（PQ）；
- Content Usefulness（CU）；
- Content Enjoyment（CE，仅作诊断，不作为唯一拒绝条件）。

PQ/CU 用于捕获“文件数值正常但人耳认为是电锯、白噪声或不可用噪音”的情况。阈值必须由当前 48 条已有人耳标签的样本校准，不能照抄论文示例值。

### 5.4 Structural intent checks

- UI：音高运动方向、脉冲/音符数量、短尾；
- impact：单一主要 transient、body/tail 比例、重复撞击惩罚；
- foley：单动作 transient/body、多个脚步或持续机械纹理惩罚；
- ambience：stationarity、目标纹理、dominant event intrusion、loop seam。

结构检查必须使用可解释数值和固定阈值，不能让 LLM 直接“听完决定”。

## 6. 先用现有人工结果校准，不再立即找用户

Batch 6B 已提供 48 条音频、48 条人耳分数和 24 组偏好，作为 evaluator calibration set：

- human usable positive：6 条 machine-room ambience；
- human unusable negative：42 条；
- 训练/选择阈值时按 scenario 隔离，禁止同一 scenario 的 seed 泄漏到 selection/holdout 两侧；
- 当前 6 条 positive 全部属于同一个 machine-room scenario，无法诚实估计“跨 positive scenario 泛化”；因此第一版采用 one-class grouped holdout：只用其余 7 个全 negative scenario 选择保守边界并增加固定安全余量，machine-room scenario 整组只作 holdout，positive 分数不得参与阈值选择；
- combined evaluator 在当前数据上必须做到：选择阈值后 42 条 human-unusable 中 0 条被自动接受；
- 同时至少召回 4/6 条 machine-room positive，否则 evaluator profile 判定无效；
- 即使该 grouped holdout 通过，也只证明复现当前人工边界，不宣称已估计跨 positive scenario 的广义召回率；该风险由后续冻结新矩阵和最多 8 组的一次性终校准继续约束；
- 若做不到，开发停在 evaluator calibration，不生成新一轮用户听审包。

这些要求的目的不是在 48 条上“刷分”，而是先证明机器门禁能够复现用户已经给出的失败边界。

## 7. 全自动 Prompt profile 搜索

只有第 6 节通过后才运行：

1. 8 个冻结 scenario；
2. 3 个 Prompt compiler profiles；
3. 3 个冻结 seeds；
4. category-specific 固定 duration windows；
5. 全部由机器生成、评分和汇总；
6. 不增加 seed，不删除失败，不让用户参与中间轮次。

Profile 排名使用最差场景和下四分位数，不使用平均分掩盖失败：

- signal/artifact hard pass；
- semantic margin 下四分位数；
- PQ/CU 下四分位数；
- 每个 scenario 的 seed stability；
- category worst-scenario score。

任何一个代表场景失败，整个 category prompt profile 都不得通过。

## 8. 用户参与上限

正常开发循环：用户参与为 0。

仅当以下条件全部成立时，才允许发起一次最终校准：

- evaluator 已复现 Batch 6B 的 42 negative / 6 positive 边界；
- 至少一个新 Prompt profile 在全部自动门禁上通过；
- 音频、Prompt、模型、runtime、evaluator 与阈值 hash 全部冻结；
- 无 seed extension。

最终校准固定为最多 8 组（每个 category 2 组），而不是 24 或 48 组。若 8 组中任一 category 出现多数失败，该 category 直接退回自动系统，不再要求用户继续听更多样本。

普通生产音效不要求用户逐条审核；只有 provider/model/runtime/compiler/evaluator hash 变化才触发新的最多 8 组版本校准。

## 9. ModelPack、许可与离线边界

CLAP 和 Audiobox Aesthetics 必须作为独立 evaluator ModelPack 接入：

- 固定来源、revision、payload SHA-256、runtime、license evidence；
- 安装阶段可联网，运行阶段完全离线；
- evaluator 缺失、hash 漂移或 license 未批准时 fail-closed；
- 不允许运行时隐式下载权重；
- evaluator 结果不得包含绝对路径、credential 或下载 URL。

CLAP 代码仓库标注 CC0-1.0；Audiobox Aesthetics 主仓库标注 CC-BY-4.0，但实际 checkpoint/model card 仍需单独做权利审查，不能仅凭代码仓库 license 自动批准权重。

## 10. 实施拆分

### 6C-A：纯离线合同与编译器

- `SfxNativeCaptionProfileV1` strict schema/Rust type；
- 三个 deterministic caption compilers；
- `SfxNativeDurationPolicyV1`；
- evaluator request/result strict contracts；
- 当前 48 条 human-labelled calibration manifest；
- 不下载 evaluator，不运行 GPU，不生成新 WAV。

### 6C-B：Evaluator ModelPack intake

- CLAP ModelPack；
- Audiobox Aesthetics ModelPack；
- license、hash、offline runtime 与输出 parity；
- 单独授权下载体积和 evidence 范围。

### 6C-C：自动校准与 Prompt profile 搜索

- 先复现 Batch 6B 人工标签；
- 达不到 42 negative 零误接收则停止；
- 达到后运行新 Prompt/duration 固定矩阵；
- 形成自动诊断报告，不请求用户参与。

### 6C-D：最多 8 组一次性人耳校准

- 仅在 6C-C 自动通过后执行；
- 不授予全局 provider green；
- 校准通过后把 prompt/evaluator/version identity 写入 qualification authority。

## 11. 退出条件

- 日常 Prompt 开发不再要求用户试听；
- 自动 evaluator 能复现 Batch 6B 人工边界；
- Prompt profile selection 使用 worst-scenario 和 stability，而非平均分；
- 三个 compiler profile 与 duration policy 均可重放、hash-bound；
- evaluator/runtime/license 离线闭合；
- 最终用户校准最多 8 组且只在版本身份变化时触发；
- 独立审查 P0/P1/P2 全为 0；
- 在上述条件完成前，当前 provider qualification 和 production route 均保持 false。

## 12. 权威依据

- Stability AI Stable Audio 3 Prompt Guide：<https://github.com/Stability-AI/stable-audio-3/blob/main/docs/guides/prompting.md>
- LAION CLAP：<https://github.com/LAION-AI/CLAP>
- CLAP paper：<https://arxiv.org/abs/2206.04769>
- Meta Audiobox Aesthetics：<https://github.com/facebookresearch/audiobox-aesthetics>
- Audiobox Aesthetics paper：<https://arxiv.org/abs/2502.05139>
