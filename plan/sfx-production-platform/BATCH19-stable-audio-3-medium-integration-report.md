# Batch 19 — Stable Audio 3 Medium 接入实施报告

状态：实现完成；真实 CUDA 烟测通过；未授予生产资格
日期：2026-08-16

## 1. 结论

`stabilityai/stable-audio-3-medium` 已作为独立的 `medium` 模型变体接入现有 SoundEffects
ModelPack/Worker 边界，不覆盖 `small-sfx`、MOSS、Woosh 或 TangoFlux 的历史实现与证据。

本机 RTX 3060 Ti 8 GiB 已完成一次真实离线 CUDA 生成、PCM24 写出和母带技术门禁，证明权重、
Python 运行时、CUDA 推理与现有 SFX 后处理链可以闭合。该结果只表示运行链路通过，不表示听感质量
已经合格；Medium 仍保持 `available_unapproved` / `diagnostic_smoke_only_not_qualification`。

## 2. 冻结身份

- 仓库：`stabilityai/stable-audio-3-medium`
- revision：`27b5a21b791b1b033d193a9e1e3ce78493f102f9`
- `model.safetensors`：9,222,116,660 bytes
- 模型 SHA-256：`48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5`
- T5Gemma SHA-256：`9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3`
- runtime revision：`9ae61a0ae72fb22c80caf00378c61882fff25921`
- 本地暂存：`offline-cache/staging/stable-audio-3-medium`

下载工具不接受命令行 token、不代替用户接受 gated 条款；断点分块下载完成后按官方 LFS SHA-256
逐字节验证。身份和下载回执随模型目录保存。

## 3. 接入边界

- runtime schema 与 Rust resolver 强制 Stable Audio 声明 `model_variant=small-sfx|medium`；其它引擎
  禁止携带该字段。
- Medium 通过 provider-neutral `sfx_provider` envelope 调用；旧 Small 路径保持兼容。
- Worker 从 `timbre-model-identity.v1.json` 读取并复验模型、文本编码器 revision/SHA，不把 Medium
  冒充 Small，也不静默回落到其它模型。
- 已验证外置 ModelPack 才可进入正式 generation runner；当前 Medium selector 明确报告
  `available_unapproved`，正式 candidate planning fail-closed。
- 新增恢复式下载、代理兼容分块下载和单条有界诊断烟测工具。

## 4. 真实本机烟测

场景：单次魔法/科幻能量技能；seed `2026081601`；30 steps；CFG 4.5；目标时长 3 秒。

- 总耗时：213.651 秒
- 初始化：66.890 秒
- 生成与解码：146.409 秒
- 输出：48,000 Hz / 2 channels / PCM 24-bit / 144,000 frames / 864,044 bytes
- 输出 SHA-256：`6482beef97b168496134c9ba8ae8e6cae0fc3aff646e3fd2c81bfa6ce9e0cbf3`
- 母带：`magic_energy`，`passed=true`，5 actions
- 最终峰值：-3.000 dBFS；最终 RMS：-15.566 dBFS；削波样本：0
- 输出：`outputs/sfx-batch19/stable-audio-3-medium-smoke-v1/skill-seed-2026081601.wav`

Windows 运行时没有外置 `flash_attn`/Triton。PyTorch 的 flex-attention 编译尝试记录了缺少 Triton
并自动回退，生成仍完整成功。此警告不应被写成失败，也不能被当成已获得额外加速；后续性能判断以
本机实测耗时为准。

## 5. 验证结果

- `cargo test --workspace --locked --offline`：357 passed，1 个 GPU-only E2E ignored
- Medium/runtime Node schema：10 passed
- SFX Worker Python mastering/Medium strict wire：5 passed
- `npm run check:workspace`：PASS
- Desktop production build：PASS（55 modules）
- 项目自身严格 PCM24 parser 对烟测 WAV：PASS，文件 SHA 与 result/mastering audit 一致

## 6. 剩余资格工作

首次质量判断固定为 3 类 × 2 seeds，共 6 条：具体拟音、技能/科幻、持续声景。自动技术门禁先淘汰
不可解码、削波、静音或退化项，人工只试听技术门禁通过项。该轮结束后必须给出继续调参一次、仅作
局部路由或淘汰的结论，不无限扩展验证轮次。

在这 6 条人工证据完成前，Medium 不得标记 `qualified`，也不替换当前生产 provider。

## 7. 官方参数基准纠正

首次技能烟测使用了 30 steps / CFG 4.5。这套参数来自旧 provider 的诊断习惯，不符合 Stable Audio 3
Medium 蒸馏模型官方 CLI 的 8 steps / CFG 1.0 默认工作点，因此该音频只能作为运行链路证据，不能作为
模型质量代表样本。

已将 Medium 诊断工具默认值纠正为 8 steps / CFG 1.0，并用官方 Prompt Guide 的 SFX 原文示例重跑：

- prompt 以 `TrackType: SFX` 开头；包含核心声源、动作、衰减/音色和制作特征；
- 内容：沉重的木质桌面抽屉关闭声；
- 时长：2 秒；negative prompt 为空；seed `2026081602`；
- 原始输出无削波；最终 `foley_natural` 母带技术门禁通过；
- 标准原始输出：`outputs/sfx-batch19/stable-audio-3-medium-official-baseline-v1/official_sfx-seed-2026081602.raw.wav`；
- 标准母带输出：`outputs/sfx-batch19/stable-audio-3-medium-official-baseline-v1/official_sfx-seed-2026081602.wav`。

## 8. 首条人工接受证据与分类校准

人工确认 `wooden_drawer_slide / seed 2026081603` 可接受：能够清晰听到抽屉拉开时的轻撞、连续木材
摩擦和闭合撞击，动作与材质逻辑闭环。起始轻撞已确认存在于模型原始输出而非母带新增。

随后按“每类一条”生成三类校准样本，均固定 8 steps / CFG 1.0、空 negative prompt：

- 具体拟音：`snow_footstep / seed 2026081611`，2 秒，`foley_natural` 技术门禁通过；
- 魔法/技能：`ice_shield / seed 2026081621`，4 秒；首次被 `magic_energy` 的
  `presence_ratio` 门禁拒绝，使用相同 seed 和 `general_transparent` 重现后通过；不得把该事实
  解释为原始听感通过；
- 持续声景：`fire / seed 2026081631`，8 秒，`ambience_natural` 技术门禁通过。

三条最终文件均为 48 kHz / stereo / PCM24，`clip_sample_count=0`。在人工试听完成前，它们仍是
分类校准证据，不构成整类资格。

人工分类校准结果：

- `snow_footstep`：FAIL；无法辨认成人体单步踩雪，听感像物体落入后又离开；
- `ice_shield`：PARTIAL；可辨认为魔法声，但表现为快速接近再快速离开，未形成固定护盾；
- `fire`：PASS；持续燃烧、风吹火焰和木材噼啪三层均可辨认。

因此只允许一次针对性复验：踩雪改为“向下承重并保持、不抬脚”，护盾改为“固定位置成型并持续”，
篝火仅换一个 seed 检查稳定性。完成后必须形成类别结论，不再无上限换 seed。

针对性复验结果：

- `snow_footstep_planted / seed 2026081612`：PARTIAL/NOT QUALIFIED。可以辨认出踩雪材质，
  但有效脚步过短，尾部出现疑似石块撞击的额外瞬态；相较首轮有改善，但仍不能稳定交付受控单步；
- `ice_shield_stationary / seed 2026081622`：FAIL FOR PERSISTENT SHIELD。与首轮相同，只能辨认为
  一次性技能释放，未生成固定护盾持续存在的声音；
- `fire / seed 2026081632`：PASS。开头风声比首轮更强，其余仍保持持续燃烧与木材噼啪；两个 seed
  都保持核心语义，风强度属于可解释变化。

由此冻结当前 Medium 纯文本路由边界：

- 可进入下一阶段：近距离篝火这类持续自然纹理；简单、一次性的通用魔法释放可作为候选，但不能
  宣称具体技能状态；
- 不得直接生产：精确单步/动作时序拟音、需要持续状态的护盾/光环等技能；
- 精确脚步应转向 audio-to-audio/参考动作或受控素材路径；持续技能应拆成一次性启动层与可循环
  持续层，不再要求单次纯文本生成同时完成全部状态。

## 9. 一次性技能释放分类组

排除持续施法与持续状态，只测试一次性释放。固定 8 steps / CFG 1.0 / 空 negative prompt / 3 秒，
生成火焰弹、电磁脉冲、寒冰爆发、虚空斩各一条。四条原始输出均完成，透明母带技术门禁通过，
PCM24 最终文件零削波。该组在人工试听前仅为待审分类样本，不自动换 seed。

人工试听结果：

- 火焰弹：FAIL；只能听到某物快速掠过，缺少火焰/燃烧身份；
- 电磁脉冲：PASS；可辨认为电流或电波冲击，开始、过程、结束完整；
- 寒冰爆发：PARTIAL/REJECT；有寒冰设计意图，但声音刺耳；
- 虚空斩：FAIL；语义混沌，无法辨认，且主观响度过小。

通用透明技术门禁未能拦截上述主观缺陷。复核原始指标显示：寒冰样本
`presence_ratio=0.889283836`、`harsh_band_ratio=0.206322238`；虚空斩
`sub_bass_ratio=0.998711705`、`presence_ratio=0.000000701`，最终峰值仅 -8.666 dBFS，仍被判
`passed=true`。因此 `general_transparent` 不得作为技能释放的资格门禁；后续需建立技能专用频谱平衡、
主观响度和语义审查策略。当前只能把电磁/电波类一次性释放列为已命中候选，不能把“一次性技能释放”
整体标记为合格。

一次“虚空斩”具体化复验把真空吸气、钢刃破风和压缩空气炮拼入同一提示。人工试听认为结果像游戏中的
拳击命中声，并指出三种声源不属于同一个自然场景。该提示判定为编译器设计错误，不能用于评价模型。

提示编译规则据此修正：具体化不是堆叠多个可听名词，而是保持单一场景、单一主声源、单一动作和连续
因果；起音、主体、尾音必须来自同一个事件。抽象技能若无法映射到一个连贯声学事件，应拆为独立音频
层后再组合，不得让模型在一次生成中融合互不相关的声源隐喻。

按修正规则生成 `skill_air_blade_collapse / seed 2026081646`：提示仅保留一把重型钢剑在空中完成一次挥砍，
起音、宽厚破风、刀刃经过近距离麦克风的锐利边缘和低沉空气尾音全部归因于同一次挥剑，明确不命中物体；
不再包含真空吸气或空气炮。运行参数保持 8 steps / CFG 1.0，输出为 2.5 秒、48 kHz stereo PCM24，
模型 hash 重验与透明母带技术门禁通过、零削波。人工试听判定 PASS：可明确辨认为尖锐带刃物体挥动，
没有退化为棒球棍等钝器挥动，也没有再次退化为拳击命中声。该结果确认“单一钢剑声源 + 单次空挥动作 +
连续声学因果 + 明确不命中物体”的提示结构对本场景有效；它只批准该样本和该窄场景，不外推为全部技能音效稳定。

## 10. 五类剩余能力边界

按用户确认的有界验证策略，各只生成一个固定 seed，不自动换 seed：

- `sword_strike_wood / 2026081651`：钢剑一次挥动并命中厚木盾，验证动作与材质命中；
- `flame_burst_forward / 2026081652`：同一团燃烧气体点燃、前冲和熄灭，验证具体化火焰技能；
- `ice_block_fracture / 2026081653`：厚实冰块从中心受力开裂并散落，验证冰材质与刺耳风险；
- `steel_plate_footstep / 2026081654`：重靴一次踩上厚钢板并保持落脚，验证精确单步和材质；
- `rain_on_leaves / 2026081655`：稳定中等强度雨滴持续落在宽叶上，验证第二类持续自然声景。

五条均以 Stable Audio 3 Medium、8 steps、CFG 1.0、空 negative prompt 完成；模型 hash 重验、48 kHz
stereo PCM24 输出、对应母带技术门禁全部通过，最终削波样本数均为 0。该结果只表示试听包完整且技术有效，
五条语义和主观质量均等待人工判断；不因技术通过自动重试，也不预先声明任何类别合格。

人工试听结果已经完成，本组不再换 seed：

- `sword_strike_wood`：FAIL。完全没有钢剑击木内容；前段像弓弩射箭，后段像拉弓/射箭，说明模型把
  “钢刃、木材、挥动、命中”错误融合成弓箭事件，连贯提示仍未保证多对象动作绑定；
- `flame_burst_forward`：SEMANTIC PASS。可听为两个连续阶段：短暂火焰燃烧，随后火焰向前飞出；这与
  提示中的点燃和前冲阶段对应，是本组唯一完整命中目标事件逻辑的样本；
- `ice_block_fracture`：PARTIAL/REJECT FOR BURST。能辨认冰的破裂，但破碎稀疏、速度慢，只命中材质，
  未命中快速密集爆裂；
- `steel_plate_footstep`：FAIL。存在声音但内容逻辑混乱，无法辨认单步、重靴与钢板的受控关系；
- `rain_on_leaves`：FAIL FOR MATERIAL-SPECIFIC STABLE AMBIENCE。开头较小、后段变大，强度不稳定；
  也无法从听感确认雨滴落在叶面而不是地面，未命中指定承雨材质。

上述“模型边界”结论随后由用户提出异议，并在对照 Stable Audio 3 官方 Prompt Guide 与官方
`interface/reprompt.py` 后撤回。五条提示虽然试图保持因果连贯，但没有遵守官方 SFX Prompt Assistant 的
关键格式：1–2 个高密度句子、简洁技术语言、素材元数据式结果描述、整数 `Length: X seconds`。例如旧
`sword_strike_wood` 是 394 字符/79 tokens 的三句时间线脚本，未发生 256-token 截断，却把多个阶段写成
逐步执行指令并漏掉 prompt 内时长；因此它的失败不能作为模型多对象连续事件能力的有效反证。

修正后的钢剑击木 prompt 改为一条密集素材描述：明确重型钢制长剑、挥动并命中厚实干燥木制训练柱、
尖锐破风结束于一次深沉劈砍、木材碎裂、短暂钢刃共振、近距离干声 Foley，并附 `Length: 3 seconds`。
在按同一官方结构重测前，本组五条只保留为“旧 prompt compiler 失败证据”，不得冻结模型能力边界。

受控重测 `sword_strike_wood / seed 2026081651` 已完成：保持相同 Medium 权重、seed、8 steps 和 CFG 1.0，
只将 prompt 改为上述官方结构，并把生成参数与 prompt 内时长统一为 3 秒。输出为 48 kHz stereo PCM24，
模型 hash 重验和 Foley 母带技术门禁通过，最终削波样本数为 0。该结果等待人工试听；在试听完成前不
声明官方结构已经修复语义，也不自动换 seed。

人工试听判定 FAIL：结果像连续两次箭矢命中，没有形成长剑破风后一次劈入木材。该结果说明仅修正句式
不足以让同一已知失败 seed 改变事件结构；复用 `2026081651` 虽可隔离 prompt 变化，却不是验证新 prompt
命中率的充分设计。同时 `longsword / training post` 仍可能形成中世纪/箭靶语义关联，不如训练元数据常见
的 `steel sword slash / wooden log / heavy wood chop` 直接。下一次有效实验应冻结更短、更常见的素材标签
词汇，并预先固定一个小规模新 seed 集合报告命中率，不得事后无限换 seed 或只挑成功样本。

第二次受控重测在生成前冻结 prompt 为：重型钢剑一次劈入厚实干燥原木，以持续约一秒的宽厚低音调
剑身破风结束于一次沉重木材劈裂，并带短暂钢刃共振；近距离真实干声 Foley，`Length: 3 seconds`。
预先锁定新 seed `2026081661`、`2026081662`、`2026081663`，三条必须全部交付并报告命中率；生成期间
不得修改 prompt、替换 seed、补抽样或隐藏失败结果。

三条固定候选均已完成且全部交付：request 中 prompt 完全一致，仅 seed 不同；全部为 3 秒、48 kHz
stereo PCM24，模型 hash 重验与 Foley 母带技术门禁通过，最终削波样本数均为 0。人工试听完成前，
三条均保持 `pending_human_semantic_review`，命中率不得由机器技术指标推断。

人工试听完成，固定三 seed 语义命中率为 `0/3`：

- `2026081661`：像拉木抽屉或推动木块，结尾像撞倒一块木头；没有钢剑挥动或劈砍身份；
- `2026081662`：像抽屉短撞击后推拉，再接撞击和两三声杂音；没有钢剑身份且事件重复；
- `2026081663`：一次撞击后接疑似摇晃；虽有单次接触，但缺少剑身破风和木材被劈裂的可辨逻辑。

三条均不得作为可用钢剑劈木资产。固定 prompt 的目标本是：剑刃在未接触木材时产生一次约一秒的宽厚低音调
破风，随后只发生一次剑刃劈入厚实干木的沉重劈裂，尾部只有极短钢刃共振；不得出现抽屉滑轨、木块
推拉、物体被撞倒、重复撞击或持续摇晃。技术门禁未能识别这组语义失败。
