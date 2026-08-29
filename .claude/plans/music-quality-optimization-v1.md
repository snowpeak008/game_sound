# 音乐质量优化计划 v1.0（同行评审通过）

## 1. 目标与完成定义

本计划只处理音乐质量，不处理 SFX、桌面 UI、发布、签名、联网、商业/法务结论或 provider green。

目标是把当前“能生成、但歌词弱、人声单薄、情绪不足、配器/音量不稳、偶发失真或电音伪影”的状态，变为一个可离线复现、可审计、由人工听审判定的音乐质量迭代闭环。它不预先承诺任何模型一定能达到高品质。

计划交付的质量目标是：在两个代表性中文有人声主题上，产出经机器技术筛查、盲听、整改和复听的候选；每首进入 `source_quality_90_candidate` 的候选必须满足人工加权 90/100 以上、无一维度低于其最低线，并保留完整输入、模型、音频哈希和审查证据。该标识仅是源码阶段质量结论，不等同 MG-003、权利结论、provider green 或发布可用。

人工 100 分量表：歌词 30、人声表现 25、编曲/结构 20、混音/音色稳定性 15、情绪与场景匹配 10。每个维度以五档观察锚点评分：`0` 为不可用或否决、`40%` 为问题明显、`70%` 为可用但需要整改、`90%` 为目标质量、`100%` 为在不牺牲其他维度下明显超出目标；实际填分必须附时间戳与文字依据。

90 分的硬规则是：两名人工审核者必须在互不查看对方记录的前提下，分别完成全部评分；各自总分至少 90，且歌词至少 27、人声至少 21、编曲/结构至少 17、混音至少 12、情绪至少 8。总分相差超过 5 分、任一维度相差超过 2 分、或处置不一致时，状态为 `pending_human_consensus`，不得平均分或授予 90 分标识；复听后仍无法达成一致即失败并进入整改/停机记录。任一否决项（听不清歌词、明显削波/失真、长空白、明显跑题）直接失败。

各维度的 90% 观察锚点分别为：歌词有清晰叙事推进、具体意象和自然可唱的句法；人声在主副歌存在可听见的情绪/音色/动态差异且咬字可辨；编曲/结构通过旋律、节奏、和声或配器发生实际发展而非单纯加音量；混音没有可感知的削波、突兀响度跳变、声道失衡或破坏听感的电子伪影；情绪与场景在完整试听内保持一致。未达到这些可观察条件，不能仅因均值较高而获通过。

## 2. 已知事实与约束

- 用户的有效听感反馈：歌词是最大短板；人声单一、空、缺层次和情绪；乐器音色/音量不稳，并有破音和电音伪影。
- PX-074 的正式审听记录仍为 6/6 未审核；用户已有定性反馈，但尚未与具体音频哈希、分项分数和整改动作绑定。
- 当前本地 ACE-Step 只有 `acestep-v15-turbo`、embedding 和 VAE；`acestep-5Hz-lm-0.6B` 与 base 权重均不存在。因此 Thinking/CoT 和 base-only 的 `extract`、`lego`、`complete` 不能执行；不能把它们写成已可运行能力。
- 已有 `MusicDesignPlan`、高级 ACE 生成计划、`repaint` 参数入口和 MusicPlanQualityReport；它们目前是已测试的框架，没有据此生成新的质量候选。
- v1 必须离线。不得加入云端 endpoint、API key、遥测、自动下载或网络 fallback；模型/权重/条款动作须另行授权并留存版本、bytes、SHA-256、SBOM 与许可结论。
- `ProjectDocument` 是编辑事实源；本计划的批量产物先写入 `.project-evidence` staging，不写用户项目、不替换既有音频。

## 3. 范围、非目标与决策

### 范围

1. 中文有人声歌曲的歌词、演唱方向、结构/配器、生成、筛查、盲听和整改证据链。
2. 先以两首代表性主题校准：`party-reunion-60s-zh` 与 `love-after-separation-60s-zh`；后续主题必须复用合同和门禁，而非另起无审计脚本。
3. 允许使用已经存在且通过本地准入的 ACE-Step runtime 生成新源码阶段候选；若某高级能力所需本地权重缺失，必须 fail closed 并记录阻断。

### 非目标

- 不把手写 procedural DSP、合成多轨或外部样本/SoundFont/SFZ 当作最终音乐来源；它们仅可用于诊断夹具。
- 不虚构语音识别、情绪识别、歌词好坏或“听起来像真人”的自动判断；此类结论属于人工听审。
- 不将机器分数、开发者意见或 Codex 评语写成 MG-003 通过。
- 不在本计划内下载 `acestep-5Hz-lm-0.6B`、base 模型或任何新权重；权重同步/许可验证是独立、显式授权的 ModelPack intake 任务。

## 4. 目标链路

```text
User intent
  -> LyricDesignBrief / LyricCandidate revisions
  -> VocalPerformanceBrief + MusicDesignPlan
  -> ACE-Step generation plan (capability-gated)
  -> staged WAV candidates + provenance ledger
  -> technical screen + MusicPlanQualityReport
  -> hash-bound blind listening + remediation plan
  -> regeneration/repaint (only when capability ready)
  -> human 90/100 source-quality decision
```

每个箭头均需稳定 ID、输入 SHA-256、来源文件、算法版本和明确状态；错误码和缺失依赖应 fail closed。

### 4.1 生成准入谓词（所有模型调用的前置条件）

`generation_admission` 不是“目录存在”或 PX-083 能探测到权重。每一次模型调用都必须同时验证：本地离线状态、源码阶段授权记录、ModelPack revision/bytes/SHA-256 闭包、许可/条款回执、SBOM/依赖锁定、运行时与 runner 版本、可用磁盘空间，以及本次 argv 中引用的模型路径。任一项缺失时输出精确的 `blocked_*` 状态且不调用模型。

该谓词允许源码阶段的既有 ACE-Step pack 被重新验证后使用，但不把源码阶段准入提升为发布、商业、MG-003 或 provider green 结论。0.6B LM 和 base 模型分别独立验证，不能借用 turbo 的准入记录。

### 4.2 可执行能力矩阵

| 路线 | 当前计划状态 | 额外准入/验证 | 可交付边界 |
| --- | --- | --- | --- |
| Turbo 单次 `text2music` | 仅在 `generation_admission` 通过后可执行 | 现有 ACE runtime 的独立 dry-run | 可产出单段源码候选；不宣称分段或修补已可用 |
| Turbo 分段 `text2music` + assembly | 当前 blocked，待装配合同和 dry-run | 每段准入、assembly contract、原子 staging 验证 | 仅模型生成段的可追溯拼装，不引入 DSP 作曲 |
| Turbo `repaint` | 当前 blocked，待单独端到端 probe | 安全输入、窗口边界、输出 provenance、probe 通过 | 只能修补可定位的局部缺陷 |
| 0.6B LM Thinking/CoT | 当前 blocked，权重缺失 | 该 LM 的独立 ModelPack 准入 | 改善设计/提示词准备，不自动批准音质 |
| base-only `extract`/`lego`/`complete` | 当前 blocked，base 缺失 | base 的独立 ModelPack 准入和资源 probe | 不得出现在可执行队列中 |

### 4.3 分段装配合同

若实施 Turbo 分段路线，必须先实现并验证唯一的 `MusicSectionAssembly v1` 合同：输入段的原始 WAV 哈希和时间顺序、48 kHz integer sample-frame 边界、经过验证的过渡区间/规则、工具和 argv 版本、原子 staging 目录、输出哈希及每段到输出的映射。装配只能进行样本精确的格式转换、对齐和记录在案的过渡；不能以手写 DSP 生成乐器或替代模型内容。合同未实现或 dry-run 未通过时，系统只能排队单次 Turbo 候选，不能把“分段计划”写成已经可执行。

## 5. 实施阶段

### Phase A — 将用户反馈变为可执行的质量合同

1. 新增 `LyricDesignBrief v1` 与 `LyricCandidate v1` schema：主题、叙事视角、情绪曲线、段落功能、意象、禁用陈词、押韵/节奏提示、语言、逐行可唱性约束、版本、内容来源、允许使用状态、来源哈希和候选哈希。来源或允许使用状态缺失时，候选不得进入生成队列。
2. 新增 `VocalPerformanceBrief v1` schema：角色、音区、气息/咬字、情绪弧线、主副歌差异、双唱/和声要求、禁止伪影、动态边界；它描述需求而不承诺模型能逐项控制。
3. 将现有两首 vocal preset 转为引用上述 brief 的版本化输入；旧 preset 不覆盖，保留可回放的基线哈希。
4. 建立整改分类字典：`lyrics_semantics`、`lyrics_singability`、`vocal_expression`、`vocal_timbre`、`arrangement_density`、`structure_progression`、`mix_dynamics`、`distortion_artifact`。每类有证据字段、允许动作与人工复听焦点。

验收：schema 严格拒绝缺失段落、无来源修订、危险文本路径和越界评分；两个主题都有可复现的 brief 与 baseline 链接。

### Phase B — 先补歌词质量闭环

1. 构建离线 `lyrics-quality-pack`：每主题至少 3 个候选歌词修订，记录逐行分段、叙事推进、核心意象、重复词、韵脚提示和预计短语数。
2. 质量检查只做可证明的机械项：编码、空行、无意义重复、段落缺失、短语数与 section map 不匹配、显式禁用短语、哈希/版本不闭合。它不能自动断言歌词“好”或“有感情”。
3. 提供 human-only 歌词审稿表：每个修订按清晰度、画面感、叙事推进、自然度、可唱性打分，并要求写出保留行、替换行和原因。
4. 仅将人工选择的 lyric revision 输入生成计划；未获人工选择的版本只能保留为 evidence，不能混入批量生成。

验收：每个目标主题有三份可审稿版本和一份人工选择记录；歌词总分未达 27/30 时，不启动正式质量候选生成。

### Phase C — 音乐导演与高级能力准备

1. 将 `MusicDesignPlan` 从单一战争模板扩展为通用的 vocal 计划构建器，输入为已选择歌词、VocalPerformanceBrief 和用户场景；必须产生带自然时长理由的 section map、旋律/动机复现、节奏/配器/空间变化和负面约束。两条演唱/编曲方向必须预先写明各自仅改变哪些变量（例如主副歌情绪弧线、和声密度、节奏密度或空间），以便听审能归因。
2. 扩展高级生成计划，使每个 section 指向歌词段落、演唱方向、候选数量、过渡点和 repair trigger；只有满足第 4.2/4.3 节的路线，才可进入可执行队列。计划必须把 Turbo 单次、Turbo 分段、Turbo repaint、0.6B Thinking/CoT 与 base-only 路线分别标为 ready 或精确阻断。
3. 实现 `generation_admission` 与 `local-model-capability` 预检：逐一验证 turbo、0.6B LM 和 base 的源码阶段授权、revision/bytes/SHA-256、许可/条款回执、SBOM、依赖锁定、运行时/runner 版本和容量。不存在或不闭合时输出 `blocked_missing_local_modelpack`、`blocked_missing_license_receipt`、`blocked_hash_closure` 等明确状态；不得触发下载。
4. 若 0.6B LM 经独立 ModelPack intake 后可用，才启用 Thinking/CoT 设计路线；若仍不可用，只允许通过准入的 Turbo 路线，并将候选等级标为 `turbo_limited`。Turbo repaint 在独立 probe 成功前同样 blocked；不得用 base-only 计划、代码枚举能力或磁盘目录冒充可执行。

验收：通用计划和生成计划在“缺 LM/缺 base/权重闭包完整”三种夹具上均给出正确、确定性的状态；计划只能引用已人工选择的歌词修订。

### Phase D — 受控生成、技术筛查与修补

1. 候选预算严格固定在每主题最多 12 条：第 0 轮为 1 个已选歌词 × 2 个演唱/编曲方向 × 3 个 seed（最多 6 条）；第 1 轮仅可从人工记录选出的至多 2 条基线衍生，每条至多 2 个变体（最多 4 条）；第 2 轮仅可从人工选出的 1 条基线衍生，至多 2 个变体（最多 2 条）。达到预算仍未达标时，写入原因明确的停机/不通过证据，不能因候选不足改为通过。
2. 失败、超时、OOM、取消、空音频和不闭合 provenance 均单独记录，不以补写结果掩盖。仅客观技术失败可由机器自动淘汰；歌词、人声、情绪、编曲等质量取舍只能以已锁定的人工记录决定。
3. 原始 provider 输出必须只读保留、哈希和记录格式；48 kHz/stereo/PCM24 的重采样、归一化或装配输出都是带父哈希的派生产物，不得覆盖原始文件。每个 attempt 写入输入 lyric/plan revision、ModelPack/runner revision、seed、完整 argv、输出 SHA-256/bytes/duration、运行环境和失败事件。
4. 对原始输出和派生交付 WAV 分别运行技术 QA 与 `MusicPlanQualityReport`：真峰值/削波、短时和分段响度跳变、RMS、近静音、声道失衡、段落能量运动、计划-音频强度相关性和过渡异常。局部电音伪影、声音质感和情绪仍由人工以时间戳判定，不能伪装为机器质量分。机器未通过的候选不得进入盲听。
5. 针对可定位问题生成 repair proposal：只允许在已准入且已 probe 的 `repaint` 能力下处理破音、长空白、坏过渡或局部电子伪影；没有能力、没有安全输入或无法定位时必须推荐重生成，不能用 DSP 伪造“修复”。每一次派生均需父音频哈希、修补区间、工具版本和新哈希。

验收：每主题至少有 3 个机器通过、可盲听的候选，或明确记录为何无法达到该数目；无削波、无超过 3 秒的非预期近静音、无缺失 provenance 的候选进入下一阶段。

### Phase E — 盲听、整改和 90 分决策

1. 新建 hash-bound、`provenance-blind` music quality review pack：候选采用盲标签，answer key 与审稿表分离，评分者看不到 seed、prompt、模型、机器排序、修补路线或开发者结论；但不虚称评分者不会从歌词和主题认出歌曲。新包与 PX-074 分开版本化，绝不迁移或回填 PX-074 的 1–5 分数。
2. 评分记录必须包含第 1 节的五个加权维度、每个维度的观察锚点、逐段时间戳、问题分类、处置（保留/整改/淘汰）、整改方向和审核时间。AI/脚本不得填写分数或结论。
3. 源码阶段至少由用户完成全部机器通过候选的听审。获得 `source_quality_90_candidate` 前，第二名指定人工审核者必须独立完成全部候选的复核；若暂时没有第二人，只能标为 `user_90_candidate_pending_second_review`，不能作 90 分结论。
4. 聚合逻辑只计算人工已填分数，并实行“双方独立达线”而非平均：一票否决、任何维度未达最低线、审核不完整、总分/维度分歧或处置不一致均 fail closed。低分项回到 Phase B/C/D 的相应分类；最多按 Phase D 的预算执行两轮整改。
5. 将通过者以 source-stage asset intake dry-run 关联到 ProjectDocument 的待应用 delta；evidence ledger 只是不可变审计投影，不是资产事实源。不得写入用户项目、做发布或升级 provider green。

验收：盲听证据可从最终音频哈希追溯到歌词、计划、模型和修补输入；只有满足 90 分规则且双人复核完成的候选能获得 `source_quality_90_candidate`。

## 6. 测试、验证与回滚

- 所有新 schema 必须进入 TypeScript、Rust、Python、C# canonical round-trip；JSON contract 使用严格 `additionalProperties: false`。
- 为歌词/人声 brief、能力预检、通用 MusicDesignPlan、生成计划、provenance ledger、质量报告和盲听聚合分别加入正反向单测。
- 至少覆盖：generation_admission 的每个拒绝谓词、缺模型、模型哈希不符、歌词未人工选择、空候选、超时/OOM/取消、原始与派生音频链不闭合、真峰值削波、短时响度跳变、长空白、声道/过渡异常、无法 repaint、候选预算耗尽、审听不完整、评分不足、双人分歧、第二审核缺失、输入音频被替换。
- 对将运行模型的阶段，先执行 dry-run；模型生成只写入新的带时间戳 staging 目录和不可变 evidence ledger。失败、取消、替换或撤销均追加 `failed`、`cancelled`、`quarantined` 或 `superseded` 记录，不能删除历史引用；重放不一致必须创建新 attempt，不能覆盖旧结果。dry-run 只生成 ProjectDocument 待应用 delta，不改变 baseline、ProjectDocument 或既有审听结论。
- 完成实现时运行目标测试、schema round-trip 和项目 CI；若全量 CI 有既有范围外失败，报告其精确任务和路径，不能把它误归于本计划。

## 7. 依赖、门禁与交付顺序

1. Phase A/B 可立即开发，无模型下载或运行。
2. Phase C 的合同与预检可立即开发；0.6B/base 权重的实际使用必须等待独立授权的 intake 通过。
3. Phase D 仅在第 4.1 节 `generation_admission` 通过时执行；每次生成前检查本地离线、容量、授权、许可/条款、SBOM、哈希、运行时和 runner 证据。单次 Turbo、分段 Turbo、repaint、Thinking/CoT 和 base-only 能力按第 4.2 节独立解锁。
4. Phase E 只能在机器通过候选存在后开始，且人类审核不可由 AI 代办。
5. SFX 模型、桌面 UI/完整工作流、发布、签名、商业/法务与网络策略继续 defer，不能作为本计划的完成条件。

## 8. 计划质量评审与完成阈值

本计划经独立 Codex reviewer 两轮审阅（上限五轮）。第 1 轮评分为 82/100，已吸收六项必须修改：显式 `generation_admission`、Turbo/LM/base 矩阵与装配合同、原始/派生双链路 QA、90 分双人复核和 provenance-blind 定义、候选预算、ProjectDocument/evidence/撤销审计边界。第 2 轮评分为 95/100（问题覆盖 24/25、离线/授权/事实源安全 20/20、链路可执行性 18/20、质量门禁与人工边界 19/20、测试/回滚/可审计性 14/15），无剩余必须修改项。每轮评分标准为：问题覆盖 25、离线/授权/事实源安全 20、链路可执行性 20、质量门禁与人工边界 20、测试/回滚/可审计性 15。任何红线问题（自动下载、AI 代替人工审听、把机器分数写成最终质量、覆盖用户音频）均为不通过。

仅当 reviewer 给出至少 90/100、无未解决的必须修改项，且 leader 已核对问题均被吸收，才将本文件升级为最终版本并同步到 `knowledge/ai_memory` 与 CC-Panes 项目记忆。评分的对象是计划质量，不是音乐成品质量。

## 9. 同行评审结论

- 第 1 轮：82/100；发现并修复 6 项门禁、执行、评分、预算与审计缺口。
- 第 2 轮：95/100；无必须修改项，本计划成为实施前的唯一音乐质量优化计划。
- 运行期前提：任何候选要获得 `source_quality_90_candidate`，用户仍需指定第二名独立人工审核者；否则最高只能是 `user_90_candidate_pending_second_review`。
