# Timbre 模型无关音效生产平台开发计划

- 状态：Approved for source development
- 日期：2026-08-14
- 产品范围：Timbre 音乐/音效软件的 SFX 生产能力
- 当前验证模型：Stable Audio 3 Small-SFX（仅作为可替换 provider）
- 发布状态：不构成模型质量批准、商用素材批准或公开发布批准

## 实施进度

- [x] Batch 0：模型无关生产意图、provider capability、PromptPlan、qualification report 严格合同与 Rust/Node/Ajv fixture 已完成。
- [x] Batch 1：唯一应用入口、provider planning admission、原子 durable candidate batch 与严格恢复校验已完成。
- [x] Batch 2：Stable Audio 3 planning adapter、冻结 provider profile、ModelPack closure 绑定、三类 Prompt compiler 与确定性候选计划已完成；Review 01/02 缺陷全部返修，独立 Review 03 最终 PASS（P0/P1/P2 全为 0），不代表任何类别 quality qualification。
- [x] Batch 3：候选、离线技术 QA、真实分母、blind raw/mastered A/B、human-only append-only 审核及 Desktop review 已完成；Independent Review 05 最终 PASS（P0/P1/P2 全为 0）；不代表任何 provider/category quality qualification。
- [x] Batch 4：分层 composition、九个显式 mastering profile、hash-bound 比较、human-only promotion、离线后处理及 Desktop 比较面已完成；Independent Review 01 最终 PASS（P0/P1/P2 全为 0）；不代表任何 provider/category quality qualification。
- [x] Batch 5：Desktop/Tauri/MCP 已统一迁移到模型无关 SFX 入口，七类 route 与真实审核分母可见，legacy provider-native public surface 已删除；Independent Review 01 最终 PASS（P0/P1/P2 全为 0）。
- [x] Batch 6：Batch 6A 离线 Stage A 固定测试集、48-trial 确定性计划与只读 preparation 已完成，Independent Review 01 PASS；Batch 6B 完成真实 48/48 生成与 24 组双盲听审，四类均 `do_not_advance`；Batch 6C 完成 180 条冻结自动搜索且没有 category 达标，未触发额外人工试听。
- [ ] Batch 7：第二 provider 的无痛热替换实现、官方权重、隔离 CUDA runtime、8 GiB smoke、24/24 自动资格与评分已完成；0 runtime failure，但仅 3/24 自动接受且没有 category 达到 6/6，MOSS v2 判定 `do_not_advance`、用户试听为 0、route 未升级；尚待独立 review。
- [ ] Batch 8：category-specific UI 确定性合成 pilot 已实现；冻结的两个 UI scenario × 三个 seed 达成 signal、CLAP、Audiobox、structural 全部 6/6 自动通过，固定中间 seed 的两项 human-only 终校准 2/2 通过，严格 finalizer 已生成 source-development qualification evidence；production adapter 与 route 尚未接入。
- [x] Batch 9：冻结“人工效验用于学习质量标准而非无限验收”的 v1 协议；8 条 provider-blind 大模型质量标尺已完成，一次性人工标签为 1/8 可用、平均舒适度 1.25/5，自动组合门禁 TP=1/FP=0/TN=7/FN=0；已沉淀质量规则并结束本轮人工校准。
- [x] Batch 10：MOSS v2 动物叫声 pilot 已按公鸡、狗、牛各三个固定 seed 完成 9/9 真实生成；0 runtime failure、9/9 signal QA，但 CLAP 0/9、结构 1/9、自动组合门禁 0/9，因此不触发用户试听，动物叫声 `do_not_advance`。

## 1. 目标

Timbre 要拥有一套由软件掌控、模型可替换的音效生产系统，而不是某个模型的 Prompt 调参界面。

系统覆盖：

- UI 与系统交互；
- 角色动作与移动；
- 技能、魔法与能量；
- 武器、发射与飞行；
- 冲击、爆炸与破坏；
- 拟音、材质与机械；
- 环境、天气与循环声景。

本地模型用于验证完整产品链路。未来替换为更强本地模型或云端模型时，上层声音设计、候选管理、人工审核、分层组合、后处理与项目交付合同不得随模型重写。云端音频 provider 不在当前联网授权内，未来必须通过独立安全、隐私、权利与网络边界评审后接入。

## 2. 当前事实与缺口

### 已具备

- `SfxBriefIntent -> SoundDesignSpec -> ProviderRequest` 的模型无关工具合同；
- 本地 ModelPack 检查、music/SFX 独立准入和 worker 运行边界；
- PCM24/48 kHz 输出、raw/mastered/audit 三件套和九种 typed mastering profile；
- 技术质量检查、人工审核包、分层组合、变体元数据与后处理工具；
- Stable Audio 3 Small-SFX 本地真实生成能力。

### 尚未闭合

- 正式 `SfxGenerationParams` 仍直接暴露 `prompt`、`negative`、`seed`、`steps`、`cfg`；
- Desktop 仍把 Stable Audio 3 写成固定引擎，并允许用户直接操作 provider 参数；
- 模型无关的 SoundDesignSpec、候选、审核、分层和母带工具尚未串成一条正式应用链；
- provider capability 没有显式表达 `negative_prompt` 等功能是否真正生效；
- 机器门禁能通过人耳明确拒绝的噪音样本，缺少语义稳定率闭环；
- 当前没有按“类别 × 场景 × 固定候选预算”计算模型通过率的正式判定。

### 当前实测结论

- 同一轮 atomic-caption 试验中，短促事件 0/9 获得人工内容通过；自然环境声 3/3 内容正常；
- 9 个短促失败样本中有 7 个仍通过机器技术门禁，证明技术 QA 不能替代语义与听感审核；
- Stable Audio 3 post-trained Small-SFX 的 negative prompt/CFG 不构成有效控制面，产品不得继续假定它们能抑制噪音；
- 8 steps 是该 checkpoint 的标准推理配置，不把盲目提高 steps 视为通用品质修复；
- 既有听审显示简短物理描述有时优于复杂长模板，但单次优胜 seed 不能证明稳定能力。

## 3. 冻结的产品流水线

```text
SfxProductionIntent
  -> SoundDesignSpec
  -> ProviderCapabilityAdmission
  -> ProviderPromptPlan
  -> BoundedCandidateBatch
  -> RawTechnicalGate
  -> BlindHumanReview
  -> OptionalLayerComposition
  -> TypedMasteringVariants
  -> FinalHumanPromotion
  -> ProjectDocument / delivery
```

每一步都必须保存严格版本、canonical fingerprint 和父级 hash。任何一步失败都不得静默换模型、扩大 seed 数量或直接发布下游产物。

## 4. 硬性不变量

1. `SoundDesignSpec` 是音效设计事实源；provider prompt 只是可重建投影。
2. 公开 Desktop/IPC/MCP 请求不得携带模型路径、checkpoint、seed、steps、CFG、sampler 或 provider-native negative prompt。
3. provider adapter 必须声明受支持、忽略和拒绝的能力；不允许把 no-op 参数记成已生效约束。
4. 同一个 qualification cell 使用冻结场景、Prompt strategy、候选预算和 seed 集；失败、超时和无效输出全部计入分母。
5. 禁止在看到结果后追加 seed、删除失败项或只展示优胜候选。
6. raw 与 mastered 必须成对绑定；Prompt、模型和 mastering 的影响必须可以分别归因。
7. 机器门禁只判技术安全，不判内容正确、好听或商用可用。
8. 人工审核必须绑定 WAV hash，记录可识别性、内容匹配、伪影/刺耳、质感、可用性和拒绝原因。
9. 复杂技能音效优先允许显式分层；模型不必一次生成完整成品事件。
10. mastering profile 是显式设计选择，不能从 prompt 文本猜测，也不能用一套 EQ 覆盖全部类别。
11. provider readiness 按类别/route 判定；环境声通过不能借给 UI、武器或冲击类别。
12. provider 替换不得改变 ProjectDocument、审核记录、候选身份或交付合同。

## 5. 分类与声音设计合同

首版生产 taxonomy：

| family | 典型内容 | 默认设计方式 |
|---|---|---|
| `ui` | 进入、退出、确认、警告、切换 | 短 one-shot；优先清晰轮廓与舒适频段 |
| `action` | 挥动、跳跃、翻滚、施法动作 | one-shot 或 transient/body 两层 |
| `skill` | 火、冰、雷、护盾、治疗 | ignition/energy/motion/tail 显式分层 |
| `weapon` | 发射、挥砍、拉弓、机械动作 | mechanism/motion/projectile 分层 |
| `impact` | 击中、爆炸、坍塌、破裂 | transient/body/debris/tail 分层 |
| `foley` | 脚步、布料、道具、门、材质 | 单物理事件或节奏序列 |
| `ambience` | 风雨、水、森林、室内环境 | sustained/loop；关注连续性和声景真实性 |

每个设计至少包含：核心声源、动作、材质/能量、时间包络、听音视角、空间、目标时长、禁止伪影、层角色及预期识别点。字段缺失应产生 typed validation error，不由 Prompt compiler 猜测。

## 6. Prompt compiler 策略

Prompt strategy 是 provider adapter 的版本化投影，不是用户自由拼装的 SSOT。

首版保留三种明确用途：

- `official_caption_short`：单一声源 + 单一动作 + 必要材质/录音信息；用于 provider 基线；
- `structured_physical_event`：增加包络、主体、尾音、视角和空间；用于验证详细描述是否稳定改善；
- `isolated_layer`：只描述一个物理/能量层；用于复杂技能、武器和冲击的分层生成。

同一个诊断必须固定 seed 和所有非 Prompt 参数，对 `official_caption_short` 与 `structured_physical_event` 做配对 A/B。`isolated_layer` 不得与完整事件结果混为同一 qualification cell。

Stable Audio 3 Small-SFX post-trained adapter 首版规则：

- `negative_prompt = unsupported_no_effect`；不发送、不声称生效；
- `cfg = provider_owned_fixed`；不进入公开合同；
- `steps = provider_owned_profile`；标准与高预算 audition 必须是不同 profile；
- 时长、声道和 sampler 由经过验证的 provider profile 决定；
- prompt 编译结果保存各 segment 与 omitted/unsupported capability 证据。

## 7. 有界候选与稳定率协议

### Stage A：Prompt/处理归因诊断

每个待诊断类别选择 2 个代表场景：

- 2 种 Prompt strategy；
- 3 个冻结 seed；
- 每个生成保存 raw 与 mastered 配对；
- 合计 12 个 raw generation，禁止追加 seed。

这一步只回答：失败主要来自 Prompt compiler、模型原始输出还是 mastering；不批准类别能力。

### Stage B：类别 qualification

仅当 Stage A 选定一个固定 Prompt strategy 后执行：

- 每个类别 8 个冻结代表场景；
- 每场景 4 个冻结 seed；
- 固定 provider/model/runtime/profile fingerprint；
- 每类别分母固定为 32，runtime rejection 也计入失败；
- 结果按场景和类别分别汇总，不允许只报总体平均值。

源码阶段 provisional qualification 要求：

- 严重刺耳、削波或不安全输出为 0；
- 人工“内容匹配且可继续编辑”不少于 24/32；
- 每个场景至少 2/4 通过；
- 不得存在靠单一 seed 才通过的场景；
- qualification 只表示该 provider/category 可继续产品开发，不等于最终商用音效批准。

不满足时状态为 `unqualified_for_category`，不得通过增加候选预算把它包装成稳定 provider。

## 8. 人工审核与失败分类

人工审核至少记录：

- `recognizable_event`；
- `matches_design_spec`；
- `pleasant_and_safe`；
- `usable_as_layer`；
- `usable_as_finished_effect`；
- `commercial_readiness`；
- `rejection_codes`；
- 自由文本 notes。

首版拒绝码：

- `noise_without_event`；
- `piercing_or_harsh`；
- `wrong_event`；
- `wrong_temporal_shape`；
- `wrong_material_or_scale`；
- `unwanted_impact`；
- `unwanted_music_or_rhythm`；
- `repetition_or_loop_artifact`；
- `muddy_or_indistinct`；
- `mastering_degraded_source`；
- `other_described`。

人工记录不得由机器补写，也不得因技术 gate 通过而自动升级。

## 9. 分批开发顺序

### Batch 0：合同与离线 oracle

- 新增生产 intent、provider capability、prompt plan、qualification report 的 strict schemas；
- 新增 Rust/Node/Ajv 跨语言最小 fixture；Desktop TypeScript 投影随 Batch 5 的正式入口迁移落地；
- 固定 taxonomy、拒绝码、候选预算、分母和状态机；
- 验证 unsupported negative prompt 不会进入 runtime invocation。

### Batch 1：唯一应用入口

- 新增 application `SfxProductionEntryService`；
- 将 SoundDesignSpec、provider/category admission 和 bounded candidate plan 在 Job/ledger 前持久化；
- 保留 raw/mastered/audit 父子关系；
- 移除公开 seed/steps/CFG/provider-native negative prompt；
- 迁移完成后删除旧的公开 direct-prompt 双栈入口。

### Batch 2：provider adapter

- 将 Stable Audio 3 Small-SFX 作为首个正式 adapter 接入；
- adapter 只消费 validated PromptPlan，运行参数来自 verified ModelPack profile；
- 不做隐式 fallback；
- 增加未来 local/cloud provider 的同一 port，但不启用未授权网络音频。

### Batch 3：候选、技术 QA 与人工审核

- 候选批次进入 ProjectDocument 扩展或等价 durable ledger；
- 技术门禁保存真实分母、失败与 false-reassurance 统计；
- Desktop 提供 blind review、raw/mastered A/B、结构化拒绝原因与 hash 绑定。

### Batch 4：分层与多 profile 后处理

- 将现有 layer composition 和 typed mastering 接入正式候选链；
- 复杂事件允许 layer-level provider request；
- mastering 生成可比较变体，但不得改变原始候选或自动选优。

### Batch 5：Desktop/MCP 迁移

- Desktop 改为声音设计表单、类别、时长、层结构与候选预算，不再展示模型旋钮；
- MCP 暴露同一模型无关请求与审核状态；
- UI 明确显示 category readiness、候选通过率和“尚未人工批准”。

### Batch 6：本地模型 qualification

- 先对 `ui`、`impact`、`foley`、`ambience` 四类执行 Stage A；
- 只有 Stage A 有可解释稳定结果的类别才进入 32 样本 Stage B；
- Stable Audio 3 Small-SFX 当前只保留为待分类 qualification 的 provider，不设全局 green；
- 失败类别作为替换模型需求，不继续无限抽 seed。

### Batch 7：第二 provider 与无痛替换证明

- 首选 `OpenMOSS-Team/MOSS-SoundEffect-v2.0`，在 8 GiB Windows 目标机先验证分阶段 CPU/GPU offload；
- 把剩余 `StableAudio3` 内部硬编码抽成 verified provider planner factory 与 tagged SFX worker invocation；
- 用相同 SoundDesignSpec、候选预算、审核合同和交付链完成 qualification；
- 证明替换 provider 不需要改 Desktop/MCP、ProjectDocument、审核、感知门禁与 mastering；
- 自动门禁完整通过前不要求用户逐条试听；只有合格 category 才产生最多 6 组终校准盲听；
- 云端 provider 留待独立网络与权利评审。

## 10. 当前下一步

Batch 0–5 已完成且对应最终 Independent Review 均为 PASS（P0/P1/P2 全为 0）。Batch 6A 已离线冻结 `ui`、`impact`、`foley`、`ambience` 每类两场景、两策略、三个共享 seed 的 48-trial Stage A 矩阵，并实现 strict suite/plan/preparation、确定性 application compiler以及只读 Desktop/Tauri/MCP 状态；公开摘要不含 seed、provider/model/runtime、路径或 prompt，且固定 `realRunAuthorized=false`、`qualificationGranted=false`。Batch 6A Independent Review 01 已 PASS（P0/P1/P2 全为 0）。Batch 6B 完成真实 48/48 生成和 24 组双盲听审：21/24 组双方均不合格，人耳可用仅 6/48，四类均 `do_not_advance`。Batch 6C 建立三套模型原生 caption compiler、CLAP semantic margin、Audiobox Aesthetics、结构检查与 worst-scenario/seed-stability 自动门禁；真实运行 180 条搜索后仍没有完整 category 通过，用户中间试听为 0。Batch 7 完成 MOSS-SoundEffect v2.0 provider-neutral 热替换、官方权重与 Python/CUDA runtime、RTX 3060 Ti 8 GiB 三时长 smoke，以及固定 24/24 自动资格；runtime failure 为 0，但自动门禁仅接受 3/24，`ui/impact/foley/ambience` 分别为 0/6、0/6、0/6、3/6，没有 category 获得资格，也不触发人工试听。该候选判定 `do_not_advance`，全部 route 保持 `diagnostic_only`。Batch 8 已转入 category-specific supply chain：首个不依赖模型、Prompt、CUDA 或网络的确定性 UI renderer 在相同两个场景 × 三 seed 上实现 6/6 自动门禁通过，已将人工终校缩减为固定中间 seed 的两项一次性判断；终校完成前仍保持 `qualification_granted=false` 和 `diagnostic_only`。详细证据见 `BATCH8-category-specific-ui-synthesis-implementation-report.md`。

Batch 8 的两项固定人工终校已全部通过，确定性 UI source-development evidence 已获准入，但 production adapter/route 集成仍需单独完成。Batch 9 用固定 8 条学习出自动门禁与人工质量标签的对应关系，并确认 MOSS 的信号质量不能代表语义可用。Batch 10 对公鸡、狗、牛各三 seed 实测 9/9 runtime、0/9 自动门禁，MOSS 动物路线 `do_not_advance`。Batch 11 已引入 Sony AI Woosh-DFlow public v1.0.0 作为新的非商业质量候选，完成独立 Python/CUDA/offline tokenizer、官方三组件权重和 8 GiB 分阶段推理闭包；固定 12 条实现 12/12 runtime/technical QA。用户已完成全部人工验收：总体 6/12 生产可用；魔法/科幻 2/4 暂不进入稳定性试验，UI/电子/警报 1/4 `do_not_advance` 并保留 deterministic DSP，持续声景 3/4 达到后续 2 场景 × 3 seed 稳定性 pilot 入口。CC BY-NC 权重仍不能获得商业 production route 资格。Batch 12 使用完全相同的 12 个需求、Prompt、seed、时长和 mastering 对 MOSS v2 完成有界直接复测；修复 Windows eager 环境闭包后实现 12/12 runtime、10/12 technical QA，随后完成 6 组、A/B 位置 3/3 平衡的 provider-blind 人工比较。最终 MOSS 0/6 可用、Woosh 3/6 可用，总体偏好 Woosh 3 胜、MOSS 0 胜、另 3 组均不可用；MOSS 保持 `do_not_advance`，Woosh 仅持续声景进入稳定性 pilot，UI 保留 deterministic DSP。详细证据见 `BATCH12-moss-v2-vs-woosh-direct-comparison-analysis-report.md`。

Batch 14 已将确定性 UI 路线扩展为 4 个系统事件 × 3 个风格的固定矩阵：12/12 单项自动门禁、4/4 跨风格时间/响度一致性与柔和 < 中性 < 科技的风格亮度顺序全部通过；byte-stable 重跑通过。当前只证明统一标准可执行，`style_standard_granted=false`，尚待一次人工主题一致性检查和后续 production adapter/route 接入。

Batch 14 人工检查确认风格层失败：三个主题只能听出同一内容的音调变化，`style_standard_granted=false`。Batch 15 因此先缩减为同一确认事件的三个真实风格锚点；三条共用完全相同音高与时间骨架，在声源材质、瞬态、包络、空间和尾音五维分别实现。3/3 technical、亮度/宽度/尾音次序、两两波形相关度与 byte-stable 门禁全部通过，用户一次性人工检查随后确认三种风格听感可区分且确认语义保持，`style_anchor_granted=true`。Batch 16A 已进一步冻结 16 个可听设计原型 × 8 个多维 palette 的 128-profile Style DNA registry；128 个 style ID、effective-design fingerprint 与 identity-bound fingerprint 全部唯一，style 不拥有事件音高。Batch 16B 已生成同一确认事件的 16 原型可听 sampler：16/16 technical、16/16 unique audio hash，高相关风险修正后最大绝对波形相关度从 0.9787 降至 0.9397 以下。用户已完成唯一一次固定分母审核并确认 16/16 全部合格，`archetype_style_standard_granted=true`。Batch 16C 已完成 16 原型 × 确认/错误/警告/通知四事件的 64 条正式矩阵：64/64 technical、64/64 unique audio，最大跨风格相关度 0.9448 以下，byte-stable 重跑通过。non-circular qualification overlay 现授予 16 个 balanced profile system-interaction production-ready 资格，其余 112 个 palette profile 保持 `registered_unqualified`。bounded 中英文 style resolver 已能将文字风格映射到 128 个注册 ID，只允许已获资格 profile 进入 production route，未知/冲突文字 fail-closed 且不暴露 DSP 参数。下一步是 Rust application/IPC/Desktop 正式接入与剩余 palette 自动资格。

Batch 17 已将该路线接入 Rust application、strict IPC 和 Desktop：标准模板可直接选择四类内容与 16 个 production-ready 风格，自定义模板可将文字描述解析为同一 event/style 合同。纯 Rust renderer 离线输出 48 kHz stereo PCM24 WAV，不依赖 Python/CUDA/模型/网络；Tauri 以 raw bytes 返回并在应用内播放，仅当用户主动点击时导出。`SystemInteractionAiResolverPort` 已冻结，AI 未来只能建议结构化 event/style，无法控制 DSP 或绕过 qualification。当前自定义模式默认使用本地 bounded resolver；真实 AI provider composition、112 个 palette 资格和 durable project asset 保存仍属后续开发。

Batch 33 对 112 个非 balanced palette 完成两轮 384 条真实 Rust DSP 自动矩阵：384/384 technical、384/384 byte-stable、112/112 候选差异门禁与 7/7 palette 方向门禁通过，但自动结果没有 promotion 权限。随后生成的七组最高相似风险包全部落在 warning；用户停止试听并指出跨风格音频没有警告意味。历史复核确认 16 原型人工证据只覆盖 confirm，error/warning 的非 neutral 扩展此前只有机器矩阵。Batch 34 因此撤销旧 warning 校准包并纠正资格范围：confirm 保留 16 风格；error 仅保留已人工审核的 neutral 单元；warning 因最新人工反馈否定其事件语义而整体下线；其他公开事件继续保持 neutral-only。正式 production cell 从 59 收窄为 28。新增 cross-style semantic scope authority，并同步 Rust/IPC/Desktop/request/response strict 边界；机器分数不能恢复被回收的 31 个单元。用户当前无需继续试听，后续 palette 校准只能建立在已有人工语义 anchor 上。

Batch 35 只修复 neutral warning 的事件语义 anchor，不恢复 palette。旧三次慢速下行音不再复用；新增快速三段、高低交替、短短长三种确定性 Rust DSP 警告语法，双轮 byte-stable/PCM24/signal/onset 自动门禁通过，但机器不能证明警告语义。固定三条本地审核包位于 `outputs/sfx-batch35/warning-semantic-run-a/`，允许全部拒绝，响应本身不授予资格；提交后最多选择一条进入后续 neutral warning authority，跨风格 warning 仍 blocked。

Batch 35 人工结果确认：快速三段更像消息推送；高低交替的第五声破坏风险语义；短短长候选警告逻辑正确、结构正确且用途可用，但舒适度仅 2/5。Batch 36 因此冻结 35/155/290 ms 起音和 82/82/235 ms 时值，只生成三条音区/低八度身体感/谐波/峰值不同的音色修复候选。双轮格式、安全、稳定性和节奏冻结门禁通过，固定三条人工包位于 `outputs/sfx-batch36/warning-timbre-run-a/`；warning production 与跨风格资格仍保持 blocked。

Batch 36 人工结果为 0/3 警告语义通过、3/3 结构通过、0/3 舒适度达到 3/5。甲更像设备停止运转，乙只体现降调，丙在人耳感知上只体现加速；三条均不得晋级。丙的机器起音与时值实际未变，这进一步说明音色与包络也会改变速度感。由此撤回“短短长节奏可单独作为警告语义 authority”的过度归纳：Batch 35 只建立了一条完整音频参照，未证明节奏可脱离音高、音色、谐波和动态迁移。Batch 36 停止规则已触发，不继续自动调参或要求用户重复试听；warning 全部继续 blocked，后续必须先完成工程侧完整听觉参照与参数 authority 重设计。

Batch 37 首先固化 Batch 36 的流程错误：用户指出逻辑错误后，原 renderer/architecture family 必须退役；同骨架的 pitch/tempo/gain/harmonic/EQ 变化不得再进入人工审核；完整音频的人工结论不得未经隔离实验提炼为单一参数 authority。新的 warning 候选必须至少改变事件分组、起音数量、声源层、音高轮廓、包络和结束行为中的四项，并通过历史 WAV、architecture signature 与真实时域活动区差异门禁。机器仍不能批准语义，且下一次人工包最多固定三条、失败后不自动重试。

Batch 37 已实现三种全新架构：六活动区的三组高低不协和双音、三活动区的两组上升三连击、两活动区的中断粗糙扫频弧线。3/3 相对 Batch 36 改变全部六项架构维度，候选间 architecture distance 为 5/6/6；相对 Batch 35/36 历史 WAV 的最大绝对波形相关度均低于 0.13，参数级重复候选为 0。固定三条一次性人工包已生成，但机器不证明警告语义，warning 继续 blocked；提交后不追加第四条。

Batch 37 人工结果确认甲是唯一满足语义 pass、结构 pass、舒适度 3/5、production usable=true 的候选。乙的六段/两组三连击结构被准确听出，但第二组升高使其更像提示音；丙结构完整却无可识别警告语义。新架构差异已被人工明确感知，不再是原地调参，但只有甲可进入后续单候选 promotion；乙、丙永久拒绝，本批不追加候选。warning production 与跨风格资格在 promotion authority 落地前继续 blocked。

Batch 38 已将 Batch 37 甲逐字节晋级为 `warning × neutral_clear--balanced` 正式单元。Cross-style scope 同时绑定人工 response、strict analysis 与 reviewed WAV；正式 Rust 双轮输出与人工试听文件 SHA-256 均为 `ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038`。request/response、application、IPC 和 Desktop 只恢复 neutral warning，其他 15 个风格继续 fail closed。production cells 从 28 增至 29，公开标准事件从 13 增至 14；该单元已经完成，不需要再次人工试听。

Batch 39 对历史不稳定的 select 只执行一次固定三条设计型耳标重启。用户结果为：甲语义/结构/可用通过且舒适度 3；乙语义成立但有杂音、舒适度 2；丙被听成“鬼声音效截取”并语义失败。证据确认问题不是模型波动，而是开发侧把抽象文字自由翻译为声学动作时不可靠，命中率仅 1/3。甲仅作为精确 WAV 锚点，乙拒绝，丙及旧触点/鼓腔架构 retired；select 不再追加人工候选。

Batch 40 已将 Batch 39 甲逐字节晋级为 `select × neutral_clear--balanced`，生产双轮与人审 WAV SHA-256 均为 `81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f`。新增 sound-expression authority，强制 AI 只分类、production 只使用已认证锚点、新映射最多三条且同一失败假设不得追加、机器不能提升、精确锚点不能外推。Rust/Ajv/IPC/Desktop 只开放 select neutral，其他 15 种风格继续阻断；production cells 增至 30，公开标准事件增至 15。该单元已完成，不需要再次人工试听。

Batch 41 已关闭系统互动音效的浏览器下载旁路：Blob 仅用于应用内试听，正式“保存到项目资产”由 Rust 后端重新经过 production admission 与 RIFF/PCM24 完整性复核，原子写入受管 `generated/system-interaction/`，再以确定性 asset/media identity 通过 ProjectDocument CAS 登记。公开 receipt path-free，重复保存同一精确单元幂等复用；portable production composition 已真实验证受管文件和项目概览同步。该批未改变声音内容，不需要用户再次听审。外部目录交付仍必须走独立受信 root/policy，不能恢复浏览器下载作为项目保存。

Batch 42 对剩余 10 类核心事件直接复验正式 Rust production bytes。人工结果为语义 10/10、结构 10/10、单条可用 10/10，平均舒适度 3.3/5；但从第 4 条起连续 7 条明确报告风格切换。代码核查确认 `neutral_clear--balanced` 下实际混用了 material-neutral、non-regression、v2 与通用 v1 等多代 renderer，style ID 没有强制共同声源材质、瞬态、包络、空间与尾音。因此当前状态修正为“单事件内容可用、整套风格一致性不合格”，撤回系统音效 V1 整体完成的过早结论。下一步只建立跨 renderer 的 Neutral Style DNA 并保持已通过事件结构冻结，不自动追加人工候选。

Batch 43 已把上述修正从说明文档提升为可执行 authority：`individual_event_semantics_granted=true` 与 `suite_style_standard_granted=false` 现在是两个独立真值，当前 15 个 Neutral 事件的真实 renderer-family 映射被严格冻结，并直接驱动 production render 分派。后续统一必须共同约束声源材质、瞬态表面、包络家族、空间深度和尾音特征；动作次数、顺序、音高方向、时长和强度层级保留为事件语义。只改标签或 pitch/gain/EQ、隐式混用 renderer、改坏已通过结构、机器自动晋级和无限追加人审候选均被合同禁止。Desktop 现在明确显示“单事件已认证 · 套装风格待统一”。本批不改任何音频，也不要求用户继续听审；下一批应先选择一个 Neutral 家族 anchor，再做最多两个完整家族 A/B。

Batch 44 已完成固定两套家族 × 10 个事件的完整 A/B。人工确认 A、B 都具有套装风格一致性，说明“统一产品声音家族”方法成立；但两套都未保留充分的事件区分，最终均不可作为整套使用。A 为 8/10 语义、10/10 结构、5/10 单条可用、平均舒适度 3.10，其中 panel open/close、delete、denied、achievement 可用；B 为 0/10 可用、平均舒适度 1.60，并反复出现音色差、嘈杂和杂音，整条路线退役。另纠正自动门禁漏洞：此前所谓结构冻结只比较 A/B 自身，没有绑定 Batch 42 production 时间线，不能证明历史结构未漂移。下一步不生成第三套家族，只保留 A 五条通过参考，对 toggle on/off、hover、progress、workflow 做一次固定 5 条的事件角色层修复。

Batch 45 的五条 A 家族角色修复获得用途 5/5、结构 5/5、正式可用 5/5、A 家族一致 5/5，证明角色层方法已恢复事件区分；但五条人工文字一致指出“音效太快了，可能会出现遗漏”。核查发现有效发声只占总时长 16.7%–34.0%，Batch 45 把历史活动区误当成了充分可感知时长。Batch 46 因此只校准共享时间语言：保持总响应时长、起音数、顺序、方向和 A 家族不变，把有效发声占比提升至至少 55%；人工只检查 toggle on、hover、workflow 三个代表锚点，避免再次逐条重复验证。

Batch 46 人工校准确认 toggle on 与 hover 在约 55% 可听占比时速度合适、语义/结构/可用均通过且舒适度为 4；workflow 在 59.7% 时语义和结构仍通过，但被明确判为太慢。因此全局 `active ratio >= 55%` 规则被拒绝，系统时间语言必须按 role class 分级。micro 与 binary 已获得具体人工锚点；discrete progress 仍无直接锚点；multi-stage workflow 只建立 34.0% 太快、59.7% 太慢的上下边界。下一步先实现 role-class pacing authority，不自动生成下一档音频，也不要求用户继续试听。

Batch 47 已将上述结论实现为 strict Rust/Ajv role-class pacing authority：toggle on 与 hover 绑定人工通过的精确候选，toggle off 仅获同时间结构的严格方向镜像权限；progress 保持 `blocked_no_direct_anchor`，workflow 保持 `blocked_bounded_only`，全局比例授权、机器晋级和未列出事件全部 fail closed。本批不改 production renderer，也不需要新增人工试听。下一步可将三个已获权限的精确单元逐字节晋级；progress/workflow 只允许在独立有界计划中处理。

用户进一步明确：不同音效风格不能只是同步同一声音内容，也不能被同一事件骨架强行覆盖；每种风格必须拥有独立、克制且无污染的功能表达，同时继续扩展新的系统功能音。Batch 48 因此以柔和圆润、晶体科技、机械触感、温暖模拟四种风格，分别设计保存完成、撤销完成、连接建立、拖放落位四个新功能，共固定 16 条。风格间只共享功能结果，不共享完整声学内容；随机附加声、刺耳高频、底噪和无关尾音均作为污染阻断，机器不能批准人耳语义或风格品质。

Batch 48 人工听取大部分候选后被整体终止并退役：四种所谓新风格仍被听成既有风格/同一声音家族的轻微音色变化。复盘确认 16 条虽有不同参数、时间结构、WAV SHA 与低波形相关度，却全部共享 `render_samples -> source_sample` 核心声源管线；自动差异代理不能证明独立声音主题。Batch 49 改按 freedesktop 声音主题/事件命名规范、KDE Ocean 制作工程及多引擎合成架构重构：功能 ontology 与声音主题分层，每个主题必须拥有独立 renderer、signal graph、材质/乐器谱、事件 score、mastering/space、支持事件表与污染策略；未支持事件 fail closed，不再静默换皮。架构身份审计通过前不生成下一批大矩阵，之后人工最多验收 12 条（4 条共同锚点 + 8 条主题原生新功能）。

Batch 49 首先把多个开源 Agent Skill 的有效能力重构为项目专属 `timbre-system-sound-design` Skill：保留参考音分析、事件语义锁定、声源/材质/动作/空间描述、确定性试听和技术审计；废弃成功必为上行音程、警告必为双脉冲、形容词只映射音高/滤波等同质化捷径。首轮只生成共同 `device_added` 功能的四条独立引擎锚点：soft modal、crystal FM、mechanical physical、warm subtractive。四个开发 renderer 模块与 graph/implementation fingerprint 全部独立，只共享交付安全工具；4/4 通过 PCM24/48 kHz、byte stability、峰值/DC 等自动门禁，但机器不授予主题或生产资格。人工只需判断它们是否真正属于不同声音世界及各自逻辑是否成立。

Batch 49 人工结果进一步确认：4/4 都是独立声音，但整体均显得奇怪，故 engine separation 通过而声音设计 4/4 rejected。晶体 FM 不舒服；机械导轨被听成扇翅膀、闩锁共振被听成敲瓷器；温暖减法是无法命名的抽象声音；柔和模态也不得因空备注推导通过。根因是纠正同质化时过度追求最大引擎差异，让简单 `device_added` 被编成复杂三幕动作，陌生材质压过产品化常规性。流程同时暴露试听合同缺陷：只强制判断独立性，未分别强制功能、因果、舒适、重复和可用。下一阶段保留多引擎隔离，但废弃本轮 event score，先校准真实开源桌面主题的产品化范围，加入 causal economy 与 familiarity 门禁，再以一到两个动作的共同锚点重试。

Batch 50 已对 KDE Ocean、Ubuntu Yaru、Materia 三套开源桌面声音主题的 12 条事件做只读结构测量，不复制任何参考音频：完整时长中位数约 530 ms、有效发声中位数约 394 ms、明显 onset 通常 1 个且不超过 2 个。由此废弃 Batch 49 三幕 event score，以共同 `setting_applied` 事件重写四条产品化锚点：柔和共鸣、清晰数字、干爽触感、温暖模拟均只保留 1–2 个熟悉动作，4/4 通过 PCM24/48 kHz、byte stability、峰值/DC、时长和 onset 自动门禁。新人工合同把功能、因果、独立性、舒适度、重复适用和产品可用六项全部设为必填，并要求写明实际听感；当前仍是开发试听包，不改变正式软件风格资格。

Batch 50 人工结果确认产品化修复方向有效：四条在功能、因果、独立性和舒适度上均为 4/4 通过；柔和共鸣、干爽触感、温暖模拟在重复适用与产品可用上也明确通过。干爽触感被听成敲鼓、温暖模拟被听成钢琴，但人工仍明确判定可用，故作为已接受材质身份记录而非擅自判污染。清晰数字因“声音太短、太快”仅在重复适用和产品可用上为 uncertain；下一步只允许保留单次 FM 确认机制做一条 pacing 修复，不重测其他三条、不恢复扫描/旋律/装饰动作。提交页面同时修正为仅在存在负面或不确定判断时强制备注，避免六项全通过仍要求无意义文字。

Batch 51 已执行上述唯一允许的 clean digital pacing 修复：只保留一条候选，保持 684 Hz carrier、1.503 modulator ratio、0.72 起始 modulation index、单次 onset 与原双声道身份，不增加扫描、旋律或装饰动作。总长从 400 ms 提升到 560 ms，有效发声从 200 ms 提升到 370 ms，仍只有一个主要 onset；PCM24/48 kHz、byte stability、峰值/DC 与结构门禁全部通过。人工只需复验速度、重复适用和产品可用三项，另外三条 accepted 锚点不重测；本批之后 retry budget 为 0。

Batch 51 人工单条复验已通过：`pacing=right`、`repetition=suitable`、`production_usability=usable`。至此柔和共鸣、清晰数字、干爽触感、温暖模拟四条共同 `setting_applied` 精确锚点均完成六维人工闭环，证明“独立引擎 + 熟悉产品反馈语法 + 一到两个因果动作”的方法在共同锚点上成立。资格仍只绑定四条已听 WAV/实现，不代表四套完整主题，不自动并入正式 Rust renderer，也不允许外推所有系统事件。下一阶段应为每套风格选择少量主题原生功能，先经自动技术审计，再用小型代表包验证主题内一致性和跨功能可辨性。

用户提交后进一步澄清：clean digital 的通过非常勉强，质量并不高，属于可给可不给且仍然怀疑。故上述闭环只表示旧六维数据齐全，不能解释为高质量 anchor 完成。最终状态修正为 `clean_digital = usable floor / marginal / low confidence`；另外三条虽保持 usable，但旧合同未采集质量档位与信心度，其 high-quality status 为 unknown。四引擎架构隔离、因果简化和局部 pacing 修复方法已经学会，跨事件的成熟风格语言仍未掌握。现在停止继续人审；先离线建立四套主题的材质词汇、动作语法、空间/包络规则、支持事件库存与污染禁区。未来只有通过自动门禁和工程侧成组审查后才提供一次有界代表包，并新增 `quality_tier`、`decision_confidence`；marginal 即使 usable 也不能晋级。

Batch 52 已建立首版可执行主题词汇：柔和共鸣原生支持低打扰消息、清晰数字原生支持数据同步完成、干爽触感原生支持对象停靠、温暖模拟原生支持会话就绪；每套均冻结语义领域、材料谱、动作词汇、包络/空间、重复策略、污染禁区和锚点质量证据，事件库存不再强制相同。四条新原生事件由四个独立 renderer 生成，4/4 PCM24/48 kHz、byte stability、峰值/DC 与结构门禁通过；时长 460–900 ms、明显 onset 分别为 1/2/2/0，自动差异只作诊断。人工包固定四条，每套先播放旧锚点作参照，再判断新事件的旧六维、主题一致性、质量档位和信心；只有 solid/exceptional + high confidence 才能进入后续证据，marginal 不晋级，提交后不自动追加候选。

Batch 52 人工结果为两条达到质量线、两条高信心拒绝：clean digital 数据同步为 exceptional/high，dry tactile 对象停靠为 solid/high；两条均八项全正向并成为精确原生事件证据。soft resonant 消息虽然功能、逻辑和主题一致，但因低中频浑浊而不舒适、不适合重复、不可用，reject/high；双接触叠加两组近邻长衰减模态 graph 退役，浑浊不是可接受风格特征。warm analog 会话就绪保持舒适与主题身份，但 0-onset 慢渐入没有表达“准备完成”边界，因果失败且不可用，reject/high；保留风格材料，只重写事件收束。完整主题资格仍为 0/4，因为 clean anchor 仍 marginal/low、dry anchor 质量未测，机器或新事件不得倒推旧锚点。现在停止人审，先离线分项修复，不自动追加候选。

Batch 53 已完成一次有界阻塞闭合：soft resonant 退役双触发/两组近邻重叠模态，改为单触发、260 Hz 低切和 612/1040/1675 Hz 单组短衰减模态，频谱中心由约 490 Hz 移到约 647 Hz；clean digital 停止微调旧 marginal anchor，从 exceptional 数据同步词汇重新设计配置登记→稳定确认的新公共锚点；warm analog 保留已认可材料，在 555 ms 增加同材料就绪收束，onset 由 0 变 1；dry tactile 不生成新音频，只对原 SHA `4f5e8a...` 补录质量档位。三条新声音 3/3 technical/byte-stable/PCM24 通过，已通过的两个原生事件完全未重生成。人工包固定三条完整判断加一条质量补录，marginal 不晋级，提交后不自动追加。

Batch 53 人工结果为 0/4 达到质量线：soft resonant v2 为 marginal/high，浑浊虽消失却变成钢铁感及伴随杂音；clean digital 新 `setting_applied` 为 marginal/high，主题一致但因果错误且不可用；dry tactile 旧 `setting_applied` 最新质量补录为 reject/high，过快、逻辑不清、质量差并有轻微电子杂音；warm analog v2 为 reject/high，因果仍错误且结尾出现电子杂音。soft 与 warm 均已完成两种架构尝试并触发停止线，不再生成微调候选。更关键的流程结论是，强制每个主题拥有同一个公共 `setting_applied` 锚点违反“主题拥有独立事件库存”的既定原则；公共事件现只作诊断，不再作为资格前提。不适合主题的绑定 fail closed。clean digital 的 `data_sync_completed = exceptional/high` 与 dry tactile 的 `item_docked = solid/high` 保留为原生锚点，但各只有一条证据，完整主题资格仍为 0；当前停止人审，先做 soft/warm 参考与材料研究，并为 clean/dry 选择真正原生的下一事件。

Batch 54 已把上述规则修正同步到 Skill 的设计合同、主题词汇合同和试听门禁，并冻结 `theme-vocabularies.v2`：soft resonant 与 warm analog 继续暂停，不生成候选；clean digital 以 exceptional 的 `data_sync_completed` 为原生锚点，新增凭据校验完成；dry tactile 以 solid 的 `item_docked` 为原生锚点，新增开关咬合开启。两条新事件拥有不同 trigger/outcome/score、时长和禁止误读，不再共享 `setting_applied`。两条声音均使用主题自有机制，2/2 technical、byte-stable、PCM24/48 kHz 通过，隐藏 retry 为 0；已通过原生锚点只作参照、不重评。人工包固定两条，只有 solid/exceptional + high confidence 才形成扩展证据，提交后不自动追加。

Batch 54 人工结果为 0/2 达到质量线。clean digital 凭据校验六项功能判断正向，但为 marginal/high；人工听成“原锚点的音调加强版，没有改变其他内容”，证明新 module/graph/action 标签和参数并未改变可听的两段事件拓扑。dry tactile 开关为 reject/high，六项均负向；低通 deterministic noise 被听成一团白噪声，独立 detent impact 被听成突然一声打断，物理逻辑与主题均失败。两个 accepted 原生锚点保持不变，完整主题资格仍为 0。合同现新增：新事件必须在 audible causal topology 上真实区别于锚点；噪声不能靠命名/滤波冒充物理材料。当前停止人审，clean 只允许离线重写事件拓扑，dry 只允许用同一连续物理状态模型替换噪声主体与独立撞击。

Batch 55 不再把上述结论停留在 Skill prose 或 renderer 自报字段。项目专属 `timbre-system-sound-design` Skill 新增严格 `event-score.v1` 与 fail-closed native-expansion preflight：绑定 accepted anchor、candidate、engine-source SHA-256，解析 Python AST 核对 render helper 覆盖和实际 noise weight，比较 phase topology/source mechanism/energy transfer/material motion，并要求连续机械动作共享同一 state model。Batch 54 两条真实失败音频被固定为机器负例：clean digital 因虚报 source change 且完整复用锚点声学拓扑被阻断；dry tactile 因持续 noise 充当 causal body、noise 冒充材料及 press→detent 能量断裂被阻断。另有 distinct single-action 正例通过，证明门禁不是一律拒绝。旧 Batch 54 renderer 已改为预检失败时不创建 listening pack；本批不生成新声音、不要求人工试听，也不改变两条 accepted anchor 或完整主题资格 0 的事实。

Batch 56 把 Skill 内部 event score 提升为正式 Rust/Ajv 合同，并审计了软件当前真正开放的系统音效入口。新增 strict `system-interaction-event-score.v1` schema 与 Rust authority，跨语言一致阻断 topology reuse、虚假 change declaration、持续 noise causal body、noise material masquerade 和断裂 mechanical energy。审计同时发现历史人工资格 registries 没有统一绑定当前 renderer 的最终 WAV bytes；因此新增 30-cell production registry，把 16 个 confirm 风格单元及 14 个 neutral event 单元逐一绑定 renderer family、最终 WAV SHA-256 与 human evidence SHA-256。`resolve` 必须同时通过旧人工 authority 与新 registry，`render` 必须复算最终 WAV SHA；任一 drift 在保存前 fail closed。资产回执现记录 production registry SHA、`legacy_exact_human_audio`/`event_score_v1` binding kind 与可空 event-score SHA，Desktop 明示当前历史精确人工 WAV 绑定。现有 30 单元继续可用，但 16 个 confirm 风格通过不等于 16 套完整主题；任何新单元都必须具备 event-score binding。本批不生成试听、不授予新资格，Goal 继续进入统一 score-driven candidate pipeline。

用户随后再次冻结当前产品目标：这是不传播、不商业盈利的内部学习型音效生成软件，现阶段以音效质量为最高要求；CC BY-NC 等允许内部研究使用的权重不得因商业发布限制被提前淘汰，provider 无痛适配与商业发布均属于后续阶段。Batch 13 因此转向 Sony Woosh-Flow 完整模型：先以官方 release bytes/SHA 闭合权重 intake，再复用分阶段 GPU residency 完成单条质量优先技术 smoke；技术闭合后才允许建立最小匿名 Flow/DFlow 对照。详细计划见 `BATCH13-woosh-flow-quality-first-development-plan.md`。

Batch 57 已建立统一 score-driven candidate development service：严格谱驱动登记 renderer，应用独立重算 source/score/WAV 身份并审计 onset 与阶段能量；只有 opaque machine-pass 类型能构造试听包。人工正向结论与 ProjectAsset/完整 lineage 同一 CAS 持久化，重启重验且保持 production false，最终资格仍只能由 checked-in exact production registry 授予。历史 Python review builder 已退役为只读回归路径。当前完整主题资格仍为 0。

Batch 58 已把上述 reviewed candidate 接到受控、单 cell、source-control-only 的 production revision 闭环。完整 anchor/candidate score、preflight、review pack、human review 和 target evidence 在 ProjectDocument 中持久化并于每次重启重算 SHA；managed WAV 也会从受信目录重新读取和哈希。Registry 升级为 revision-aware v2，当前 30 个 legacy production cells 的 bytes 与证据未改变；新的 event-score cell 必须携带完整 lineage，并在 runtime 重跑 verified renderer/preflight/WAV SHA，绝不 fallback。Desktop/IPC 只能生成 `replace_exact_cell` proposal，不能 apply、不能授予完整主题、不能扩张未试听事件。本批新增 production cell 仍为 0，完整主题资格仍为 0。
