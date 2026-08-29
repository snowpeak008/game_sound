# Timbre 1.1 源码开发记忆

更新时间：2026-08-27

## 当前事实

- Timbre 当前开发身份是 `1.1.0`，仍处于源码开发阶段。
- 用户明确不做安装包、MSI、签名或发布准备；只需要根目录 `Timbre.exe` 方便测试。
- portable runtime + external ModelPack 源码分离已完成：软件可在没有模型时启动并查询状态；music/SFX 各自独立准入，只有对应 ModelPack 经目录、manifest、catalog pin、hash、binding 和兼容性只读验证后才可生成。
- portable 模式只读取 EXE 邻接 runtime/modelpacks，绝不回退仓库 `offline-cache`；现有 `offline-cache` 只由显式 `sourceDevelopment` legacy adapter 使用，以保持源码开发体验。
- 专家模式唯一允许联网的能力是 Prompt Writer。远端只返回 `prompt`/`lyrics` 文本，不能控制参数、模型、运行时或生成音频。
- AceStep 音乐、Stable Audio 3 音效、SFZ 支撑层和所有音频后处理都必须本地执行；无在线下载和网络 fallback。
- Prompt Provider API Key 存入 Windows Credential Manager；文件与 IPC 只保留/返回 `hasApiKey`。
- 简单模式当前有 1 个纯器乐、8 个独唱、6 个合唱选择。人声与合唱由 Rust 层强制启用 LM thinking。
- SFZ 产品支撑层当前有 5 个封闭预设，覆盖 16 件已授权映射乐器。采样 `choir-pad` 仅用于 `sacred-choral` 的非歌词、非独唱背景层。
- 外部编排 V1 已完成。stdio MCP 保留原 11 个工具，并新增只读 `get_model_runtime_overview`，当前总数为 12；总控使用 `submit_music_job` / `submit_expert_music_job`、`requestId` 幂等、`workflowId` 关联、`get_job` 轮询和 `deliveredArtifact` 获取最终 WAV 地址/bytes/SHA-256。
- 总控不能传绝对输出路径。MCP 启动时以 `TIMBRE_CONTROLLER_OUTPUT_ROOT` 注册可信根，工具侧只能使用公开 `rootId=controller` 和安全相对 `.wav` 路径；默认冲突失败，明确 `replace` 才执行带备份恢复的原子替换。
- GUI/MCP 默认统一使用仓库 `app-data`，也可通过绝对路径 `TIMBRE_DATA_DIRECTORY` 覆盖；同一数据根只有一个进程能持有，防止两个 ProjectDocument 写者或 GPU 队列并存。永久 Named Pipe 服务与 GUI/MCP 双客户端架构仍延后。
- 遗留 `queued/running` 任务会在重启后转成并持久化为 `JOB_INTERRUPTED`；相同请求重试返回原 `jobId`，同 ID 不同负载返回 `GENERATION_REQUEST_CONFLICT`。
- 最新模型分离验收：Rust workspace 174 项通过，真实 SA3 GPU e2e 1 项保持 ignored；Node 273 项通过、1 项因环境 EPERM 跳过；workspace check、desktop production build、Python compileall、strict Ajv 与 diff check 均通过。Clippy 对本机 1.96.1 Windows 工具链报告组件 `not applicable`，未联网改动工具链。
- 桌面 crate 继续默认启用 Tauri `custom-protocol`。根目录 `Timbre.exe` 本轮未重建或覆盖；既有文件大小 15,618,560 bytes，SHA-256 `da6b3e219a18cbe4aaa113611e67c4b8536cf6eac00f4239b330622386f6dcf5`，隐藏启动 5 秒持续响应且无 Vite 1420 连接，测试后无进程残留。MCP server 既有 release 文件位于 `target/release/timbre-mcp-server.exe`。
- 系统音效新标准已进入实施：28 槽 Catalog、旗舰 required profile、DAG、空 validated action library 与四层 gate registry 已 strict schema/Rust/Ajv 闭合。Batch 70 后现行 A 级锚点只有 `dry_tactile/item_docked` 1 个；`clean_digital/data_sync_completed` 已被用户撤销商业参考资格。完整主题为 0、validated atomic actions 为 0。
- Batch 65 的相位裁切与 Batch 66 的相位重渲染均已被人工判定为不具备独立动作身份，四个名称退回完整事件内部 phase。Batch 67 已增加 action-ontology strict contract、冻结禁用身份、Rust/Ajv ontology→score 门禁与 exact ontology hash 入库绑定。Batch 68/69 的 `clean_digital/service_link_established` 虽通过机器闭包并正确绑定 Catalog `connect`，但 Batch 70 被用户以“后段无逻辑、不可商用”明确否决；8803 已关闭，不自动重试。
- Batch 71 的 `chip_retro/menu_item_selected/select` 单相位根候选虽通过 machine preflight、phase legibility 与 radiation，仍被用户以“质量非常差的一声电子音，”高置信度否决：事件清晰、主题身份、舒适、重复适用、生产可用均 false，仅因果连贯 true。该候选已成为第 10 条永久负向回归；calibration 仍只有 `dry_tactile/item_docked`，reference corpus 仍为空，sealed holdout 仍须独立人工或外部评审者构造。`chip_retro` 没有锚点或支持事件，8804 已关闭，不自动生成下一条声音。
- 用户随后明确质疑是否形成真实的音效设计增强，并授权 Batch 72 同一 `menu_item_selected/select` 三风格比较。当前候选为双稳态 `polymer_dimple`、触点连续传能至同一瓷片的 `porcelain_point`、以及 Gray-code 地址→开关电容锁存的 `raster_logic`；三者使用不同 Rust renderer/source/score/WAV 与状态架构，machine/phase/radiation 全部通过，严格 comparison package `system_root_comparison_2ef5e9ab902af0a6` 正在 8805 等待人工六维与同族关系提交。机器结果未增加锚点、supported inventory、regression 或 calibration，不自动续做。

- 模型生成 SFX 的新质量/适配路线已完成 Batch 80 / 表中 Phase A 事实冻结：现有 SA3 Medium 与 Small-SFX post-trained 只在 D staging 可运行，dossier 仅授予 `core_weights_only`，portable ModelPack 仍 missing；Medium-base、Small-SFX-base、`pytorch_lightning` 与 `dill` 缺失，训练 preflight 未运行。MOSS/Woosh/Tango 同 closure 的历史停止结论不得靠重下载或换 Prompt 重写；DFlow 相同 WAV 在 Batch 11/12/13 出现人工标签冲突，统一不可用于 calibration/preference/training；SAO 1.0 与 AudioLDM-S-full-v2 仍未 intake。两个 strict DomainPlan 和 8 项 provider-neutral benchmark 已落盘，外部 commitment map 阻止篡改后自签名；Prompt compiler/provider seed mapping 属后续合同，全部 generation/training/qualification/production authority=false。Batch 73–79 的输出已逐文件冻结但没有 strict response，只可记 unadjudicated；Batch 72 同样仍无人工响应，不得用 machine pass 代填。
- Batch 81 / 表中 Phase B 已完成模型生成 SFX 的执行合同闭包：attempt 在首次推理前必须先落盘并 fsync 独立、严格绑定 attempt/request/runtime/seed 的 inference-start record，推理开始或已有音频后禁止 retry；result 分离 model-native raw、48 kHz delivery input 与 delivery final；training parent、inference host 和 adapter 身份不可合并或自报资格。盲听采用 public→sealed control→outer package→human response→post-review reveal 五层无环 DAG，public 不泄露模型/adapter/prompt/seed，人工 pass 只由六维、scope 四字段、tier、confidence 和完整重复播放机械派生。个体 item 绑定原始 delivery-final，pair 单独绑定 attenuation-only matched WAV；receipt input/output 不能混用，unresolved 不得产生 adapter win。当前全是合同测试夹具，没有真实生成、训练、adapter 或人工资格，所有 authority=false。
- Batch 82 / 表中 Phase C 已完成不改变外部状态的准备：现有 SA3 Medium/Small-SFX post-trained 的 16 条 Prompt 与 80 个 provider-specific seed 槽已由 benchmark facts 确定性冻结，Agent 不得听后改写；codec validation 固定每 scope 8 pair 且要求 8/8，两个 holdout 固定每域 24 slot、独立 custody、commitment→一次 reveal→retire，当前都无真实 pair/commitment。新增 nonce-bound blind pre-review builder。只读确认 Medium-base/Small-SFX-base 与训练依赖缺失；现 worker 在持久化 `raw_waveform` 前已将 44.1 kHz 模型输出重采样到 48 kHz，因此旧 raw 不具 model-native 身份且不能无 rerender 补回。Batch A–C 现停在 Phase 3 用户授权边界；未下载、推理、生成、训练或提交人工答案。
- Batch 83 已在用户“只枚举 gated exact 清单、不下载权重”的授权下完成 metadata-only intake：Medium-base `b32993f...` 与 Small-SFX-base `cc5ddb9...` 均为 18 files / 6 LFS pointers / 12 Git blobs；exact bytes 分别为 14,287,669,242 与 4,763,959,688，14 个共享 content identity 可去重 1,223,183,090。partial clone 的 LFS object count 均为 0，Batch 输出只有 JSON；没有接受 gated 条款、下载权重、加载模型、推理或训练。下一步仍须用户另选具体 base checkpoint 并授权条款/下载路径/预算。
- Batch 84 的 Round A1 已完成人工判定：SA3 Medium/Small-SFX post-trained 共 16/16 technical complete、0 retry；用户 V3 响应严格绑定后，Small-SFX 在 UI/magic 分别触发 4/4 与 3/4 systematic-wrong-class 停止线，两个 scope 均停止。Medium UI/magic 都是 2/4，虽然大多数声音仍被判为杂音、尖锐电子音、音量小或技能逻辑不完整，未获任何质量资格，但按预登记规则进入对称 A2。旧 8810 服务已关闭。
- Batch 85 A2 两组 response 已严格保存：A2 UI/magic 的唯一人工高质量谓词均为 0/4，Round A 合并后 Medium 为 UI 1/8、magic 0/8，没有质量资格。UI `select` 出现跨 seed 冲突；两个 scope 都只有 Medium 一个 survivor，按动态 cutoff 进入 Round B。8811 已关闭。
- Batch 86 固定执行 Medium 的 UI/magic 各 4 tasks × trials 3/4/5，共 24 slots；实际为 23 technical complete + `dismiss_t4` 1 个 durable non-retryable storage-exhaustion failure，不补 seed、不重跑。为保留证据并释放空间，Batch84/85/86 与 target 已物理迁移到 D 盘 `.codex-offload/ca07`，原 C 工作树路径用 junction 保持，未删除 Codex sessions 或无关数据。Round B 人工结论已经完成：UI 11/11 reject/high，四任务全部0/3；magic总计0/12，charge缺命中、launch缺飞行/材料/逻辑、activation/summon主要为杂音与尖锐噪声，四任务也全部0/3。两个 scope 均 `do_not_advance_round_b_zero_of_three`，8812 已关闭；codec gate、base download、adapter training、qualification 与 production 均未授权。
- Batch 87 进一步对 `select` 与 `charge_release_impact` 做同 Medium、同 seed/参数的 prompt-only 消融，各增加一条自然描述且只生成一次。用户判定 UI 自然/结构化两条都不合格、声音小、质感一般；魔法自然版像进度条、结构化版只有蓄力，两者都缺释放与命中且无魔法关联感。用户未提交页面六维表单，所以只冻结逐字 conversation observation，不代填 tier/confidence/训练标签。结论是 Prompt 写法会改变表面方向，但不是充分修复变量；结合 Batch 86 三 seed 失败，不再继续同 host 的 Prompt 文字迭代。Batch 87 无 qualification/training/production，8813 已关闭；下一项有效假设是模型/adapter/codec ceiling 与领域数据路线。
- Batch 88 没有绕过 Round B 0/3 停止线下载 base 或训练 adapter，而是以 Batch52 `dry_tactile/item_docked` 唯一 A 级正锚点做一次确定性 SA3 Medium autoencoder round-trip。模型权重、源人审、原声/仅重采样/codec 重建与 PCM16 audition 均已哈希绑定；机器只观察到无时移/削波与高波形相关性，不授予听感通过。原始人工 response 绑定有效但内部矛盾，现保持不可变；用户随后追加澄清“三条几乎没有差别 ，没有新增污染，但是材料是否保留我无法判断，我不知道更改了什么”。有效语义为重采样透明=true、无新增 artifact=true、材料保留=uncertain；终态=`inconclusive_material_preservation`、negative codec evidence=false、training label=false，8814 已关闭。该单锚点不是 Batch82 8-pair正式 codec gate，魔法域仍因无合格正样本 blocked，所有训练/资格/生产 authority=false。
- 已新增并优化 `plan/local-sfx-authoring-platform/00`–`13` 的本地音效创作平台设计与开发计划。它把第一方 clean-room 程序化 CLI、依法安装的 GameSynth、本地人工/自有 source intake、UI SFX exact-license blind benchmark、因果层图、现有 ProjectDocument/review/postproduction 和人工资格按 owner/authority 整合，不是网络 API 或启动器。优化后的核心顺序为 `Phase 0A 最小事实 → Phase 1A 最薄合同 → Phase 2A 单事件/单机制/单 renderer → Q1`，不再先造完整平台；自有/人工 source 是核心 Phase 3，GameSynth/UI SFX 是按需可选轨；composition MVP 限 1–4 层与基础编辑，16 层、高级 processor、复杂 Desktop 和公开 MCP 延后。system interaction 仍唯一经过现有 Catalog/Rust candidate pipeline/review；engine operational state 与 exact qualified cells 分离，general/game source 先过带唯一 writer/机械谓词的 `usableAsLayer` gate 再 composition，完整 system cue 本计划禁止作为 layer，最终 master 另过 exact qualification。全计划 `trainingIntakeAuthority=false`。当前只完成文档，没有下载、安装、联网、生成、训练或发布；下一授权边界为只读 Phase 0A。

## 继续开发时不得回退

- 不把专家模式重新扩为“AI 生成参数”或“远程生成音乐”。
- 不把 API Key 写回 `providers.json`，不让 Provider DTO 序列化明文密钥。
- 不开放调用方指定乐器、SFZ 路径、可执行文件或命令。
- 不开放调用方指定任意绝对输出路径；只能在进程注册根下交付安全相对 WAV。
- 不让 GUI 与 MCP 作为两个独立写者同时占用一个数据根；需要并存时应先实现未来的单服务多客户端架构。
- 不把采样合唱或免费 SFZ 暴露为独唱/主旋律音源。
- 不让 portable 模式读取仓库 `offline-cache`，不在模型缺失时创建 Job、启动 worker、占 GPU 或提前调用专家 Prompt Writer。
- 不启动打包工作；`bundle.active=false` 是当前明确决策。

## 权威实现说明

产品基线见 `plan/timbre-1.1/00-development-baseline.md`；总控合同见 `plan/external-orchestration-v1/01-controller-integration.md`。历史 1.0 完成说明和 2026-07 PX 记录只作背景，不代表当前开发状态。

## 已实施的源码分离与仍延期的输出

- 软件/模型分离的源码合同、运行根、ModelPack inspection、生成前 admission、每 Job 重验、IPC/MCP 状态和桌面提示已经实现。
- 无模型时 desktop/MCP 可构造并报告 music/SFX 双 missing；缺失、损坏、不兼容或不可读只阻断对应能力。专家模式在任何真实 Prompt Writer 请求前先检查本地音乐 ModelPack；Provider 测试连接仍可独立使用。
- 默认生产 trust catalog 仍为空，因为本轮没有获准制作真实发布 ModelPack 或 catalog pins；未来输出阶段必须注入真实不可变 pins，不能伪造签名信任。
- 软件最终仍计划作为一个不含模型权重的 portable RAR；每个大模型按独立 ModelPack/版本各自形成一个 RAR，均未在本轮制作。
- 未来输出暂存根为 `D:\WorkWork\Assist\music_and_sound\BBBBILD_SOUND`。当前只记录，不向该目录放置文件、不制作 RAR、不移动模型。
- 权威计划、工程规范、四批任务书、返修与独立复验记录见 `plan/model-runtime-separation/`。
