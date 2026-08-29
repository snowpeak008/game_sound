# 真实乐器叠加层 · 多轨集成(总览)

> 1.1 实施更新（2026-08-08）：产品预设已由 3 套扩为 5 套，新增 `organic-rhythm` 与 `sacred-choral`，现覆盖 `instrument-map.csv` 中全部 16 件已授权映射乐器。SSO `choir-pad` 只在 `sacred-choral` 中作为非歌词、非独唱背景层使用。当前权威基线见 `plan/timbre-1.1/00-development-baseline.md`。

> 2026-08-08 用户拍板方向:把已验收的 SFZ 乐器/合唱管线接进产品,作为**叠在 AceStep 之上的真实乐器支撑层**(不是独立成路)。模板驱动编排先行,AI 编排后续。

## 决策依据(为什么是"叠加层"而非"纯采样独立")

- SFZ 天花板:免费采样无真 legato,做不了暴露独奏/主旋律(记忆 real-instrument-track-sfz-ceiling)。
- 独立成路 = 要用一个扛不了主旋律的调色板去解决整首编排,逆着天花板顶。
- 叠加层 = AceStep 扛主旋律,采样只做**铺底/群奏/无独奏**——正是 SFZ 唯一擅长、也是已验收 demo 证明的事;顺带治 AceStep 最大的病(音色像合成器)。
- 两个方向共用同一个"文本→多轨 MIDI 编排"大脑,叠加层是纯采样独立的**在建跑道**,先跑通再说。

## 现状盘点(接入前)

- **产品**:Tauri + MCP 双入口。音乐=AceStep sft(`workers/music/worker.py`),音效=SA3(`workers/sfx/worker.py`),都已真出声。
- **分层**:DTO(`deny_unknown_fields`+`validate`)→ `GenerationEnginePort`(单派发线程,一 job 一 WAV)→ 基础设施包 Python worker → IPC Tauri 命令 → 前端。红线全在 application 层。
- **已验收素材(在 `workers/instrument-render/`,未接产品)**:16 件乐器 + SSO 合唱调色板、授权清单(`instrument-map.csv`/`license-inventory.csv`)、混响/混音(`render_enriched_demos.py` 用 pedalboard)、3 段 ensemble 场景(温暖/史诗/氛围)。
- **关键发现**:`render_enriched_demos.py` 已含确定性模板编排(和弦族 C/Am/F/G + 调性 + 速度 → MIDI → sfizz → 混响 → 混音)。编排大脑原型已存在,本集成主要是"抽取硬化 + 对齐 + 接线",不是从零造。

## 对齐策略(叠加层如何跟 AceStep 对齐)

**不分析 AceStep 音频抽和弦**(太难)。正解:让两边服从同一栅格——`MusicGenerationParams` 里已有的 `key`/`bpm`/`duration_seconds`/`structure` 同时驱动 AceStep 和采样铺底。对齐退化成整数采样帧的事。

## 四阶段(每阶段独立可验收,产物不 commit,Claude 验收 Codex 执行)

| 阶段 | 名称 | 一句话 | 产品接线 |
|---|---|---|---|
| **P1** | 叠加层 worker | 抽取模板编排→sfizz→混响→混音成独立 stdio worker,3 预设 | 否(纯 worker) |
| **P2** | DTO + application 契约 | `MusicGenerationParams` 加可选 `instrument_layer`,红线层校验 | 契约层 |
| **P3a** | 层 worker 产品混音模式 | 层 worker 加可信 underlay 输入+gain,渲层→叠 underlay 之下→输出成品,吐 infra 兼容 result 信封 | 否(Python) |
| **P3b** | 基础设施两段编排 | AceStep 出 WAV(暂存)→调层 worker 混音→成品;跨段取消/超时/清理;真实端到端 | 是(核心) |
| **P4** | 产品入口(简单模式) | 简单模式一个"叠加真实乐器层"预设选择,默认关 | 是(UI) |

> P3 拆两小批降风险。关键集成约束:infra 的 `EngineWorkerResult` 是 `deny_unknown_fields` + 固定字段(engine/sample_rate_hz/channels/sample_width_bits/frames/bytes/sha256/elapsed_seconds/initialize_seconds/generation_seconds/gpu_peak_*/gpu_name/runtime_revision/model_revision);产品模式下层 worker 的 **stdout result 载荷必须严格等于这些字段**,富审计信息(style_preset/stems/exposed_solo)只进 sidecar manifest 文件。对齐/采样率:AceStep 与层都是 48kHz/2ch/24bit,层按 underlay 的实际帧数整数帧对齐(不足补静音、超出截断)。

## 全局红线(每阶段都带)

- **音乐仍只 sft,turbo 永禁**;叠加层绝不碰 dit/turbo/vae/offload;AceStep 的 GPU VAE 不变。
- **DTO `deny_unknown_fields` + `validate` 守一切**;翻译层(专家模式)输出仍过 DTO。
- **预设→乐器映射内部化 + 授权门控**:调用方只传 allowlist 里的 `preset` id,**绝不传路径/instrument_id/命令串**;未知/空授权阻断激活(镜像 SFX 安全文本校验 + `SFX_MODEL_PACK_ID` 模式)。
- **采样层只做支撑,绝不暴露独奏**(SFZ 天花板);混音策略把层压成支撑电平,不盖过 AceStep 主体。
- **基础设施红线 AI 碰不到**;每阶段独立可验收;产物不 commit 留用户耳验。

## 遗留说明

- 101 个 App.tsx 结构快照测试是双模式重构遗留(记忆 dual-mode-music-generation-shipped),非本功能回归,P4 不为它背锅。
- 专家模式/AI 自动选预设 = 后续阶段,本轮不做(先证明模板端到端跑通)。

阶段细节见本目录 `BATCH*` 简报。
