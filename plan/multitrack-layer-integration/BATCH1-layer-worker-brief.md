# BATCH1 · 叠加层 worker(Codex 执行简报)

你是执行 worker。严格按本简报,不改 plan,不碰产品接线(P1 纯 worker,不动 crates/*、apps/*)。

## 目标

把已验收的模板编排→sfizz→混响→混音逻辑,从 `workers/instrument-render/render_enriched_demos.py` 抽取硬化成一个**产品化 stdio worker**:`workers/instrument-layer/worker.py`。它给定 `(style_preset, key, bpm, duration_seconds, structure, seed)` 产出**单个 48kHz PCM24 立体声 WAV**(真实乐器支撑铺底,叠在 AceStep 之下用)。本阶段**不接产品**,只做能独立跑的 worker + 自测。

## 先完整读

- `plan/multitrack-layer-integration/00-overview.md`(总览 + 红线)
- `workers/instrument-render/render_enriched_demos.py`(现成模板编排/混响/混音,抽取来源)
- `workers/instrument-render/sfizz_render.py`(sfizz 渲染包装 + 授权门控)
- `workers/instrument-render/instrument-map.csv` / `license-inventory.csv`(乐器目录 + 授权)
- `workers/music/worker.py` 和 `workers/sfx/worker.py`(stdio 协议范例)
- `workers/shared/engine_protocol.py`(共享协议:load_job/emit_started/emit_progress/emit_result/emit_error/inspect_pcm24_wav 等)

## 做什么

### 1. 新建 `workers/instrument-layer/`(与 music/sfx 平级)
- `worker.py`:走 `workers/shared/engine_protocol` 的 stdio 协议(和 music/sfx 一致):读 job → started → progress → result/error。
- `pyproject.toml`:依赖 sfizz 渲染 + pedalboard(参考 instrument-render 的依赖)。
- `README.md`:边界声明(纯支撑铺底、无独奏、授权门控、无网络/GPU/AceStep)。

### 2. 输入契约(job JSON,worker 侧校验)
```
{
  "style_preset": "warm-underscore" | "epic-orchestral" | "atmospheric-shimmer",
  "key": "D minor",            // 复用产品 key 语义
  "bpm": 112,                  // 30..300
  "duration_seconds": 30.0,    // 1..600
  "structure": "4",            // 1..99(段落数,复用产品语义)
  "seed": 1
}
```
- **只接受 allowlist 里的 `style_preset`**;未知预设 → `WorkerInputError`。
- **绝不接受**文件路径 / instrument_id / sfz_path / 命令串。预设→乐器映射**内部写死**。

**授权门控(重要修正)**:实测 `sfizz_render.py` **不读** `license-inventory.csv`——它只校验目录结构/角色/SFZ 存在,没有授权交叉核对。所以这里**不是"复用",而是要"建"这道真门控**(对应 `INTEGRATION_DESIGN.md` gate #1,不是宽松绕过):
  - 加载时,对预设内部用到的每个 `instrument_id`,读其在 `instrument-map.csv` 的 `(instrument_family, library_name)`,去 `license-inventory.csv` 交叉核对。
  - `license-inventory.csv` 的 `instrument_family` 可能是 `;` 分隔多值(如 `strings_section;brass_section;...`),匹配时需拆分:目录条目的 family ∈ inventory 行的 family 集合 **且** `library_name` 相等 **且** `license` 非空 → 通过。
  - 任一乐器**找不到匹配行 / 匹配行 license 为空** → 阻断激活(`RenderConfigurationError`/`WorkerInputError`),不渲染、不近似替代。
  - 复用 `sfizz_render.py` 现成的结构校验(header 精确、无空列、角色白名单、id 唯一、SFZ 存在)作为**第一道**,授权交叉核对是**新增的第二道**。二者都过才激活。
  - 实现方式:可在 instrument-layer worker 内新增一个 license 核对函数,或抽 `sfizz_render.py` 的 `load_catalog` 后追加核对;**不要**去改 `sfizz_render.py` 放宽它现有行为。

**授权数据校正(leader 2026-08-08 决策,已执行)**:严格门控上线后抓到一处真实数据遗漏——`strings-section-pizzicato` 的 family=`pizzicato_strings`,但 `license-inventory.csv` 的 VSCO2 CE 行 family 集合漏列了它。判定:pizzicato 就是 VSCO2 CE 的一部分(路径 `vendor/VSCO-2-CE/ViolinEnsPizz.sfz`),而 VSCO2 CE = CC0 1.0(用户已认可的授权),授权本来就干净,只是标签遗漏。已由 leader 将 `pizzicato_strings` 补进 VSCO2 CE 行的 family 集合。**门控保持严格不放宽**(SSO"仅 choir"限制照样守)。这是补数据、非放宽授权。全 16 条目已复核,仅此一处遗漏。

### 3. 三个初始预设(从已验收 ensemble 场景固化)
- `warm-underscore`:钢琴 bed + 弦乐群 sustain + 单簧管铺层(对应 warm-layered-underscore)
- `epic-orchestral`:弦乐 sustain + pizz + 铜管 + 定音鼓 + 镲(对应 epic-orchestral-build)
- `atmospheric-shimmer`:弦乐 pad + 竖琴 + 颤音琴 + 钟琴(对应 atmospheric-shimmer-bed)
每个预设 = 一组内部乐器 + 和弦族/voicing 配方(直接复用 render_enriched_demos.py 里对应场景的配方)。

### 4. 编排 = 确定性模板(不是 AI)
- 复用现成的和弦族(C/Am/F/G 家族)+ voicing 逻辑,**转调到入参 `key`**、**按 `bpm` 定时值**、**按 `duration_seconds`/`structure` 平铺段落**生成 MIDI。
- 硬约束:**只做和弦铺底/群奏/无暴露顶声部旋律**(每个 stem 标 `exposed_solo: false`)。相同 `(preset,key,bpm,duration,structure,seed)` → 确定性可复现输出。

### 5. 渲染 + 混音
- 逐乐器 sfizz 渲染 stem(复用 `sfizz_render`,默认 sfizz 可执行文件路径同 instrument-render)。
- pedalboard 混响 + 专业混音(mid-side 立体声展宽保留 mono sum、电平平衡、峰值保护),复用 render_enriched_demos.py 的处理。
- 输出**单个 48kHz PCM24 立体声 WAV** 到 job 指定的 output_path。

### 6. 输出与健壮性(对齐 music/sfx worker)
- 用 `inspect_pcm24_wav` 校验:RIFF/WAVE 头、48kHz、PCM24、非空、时长≈duration_seconds。
- 临时相邻文件渲染 → 校验 → 原子提升到 output_path(参考 sfizz_render 的原子提升)。
- 响应取消;失败 emit_error 带稳定 code;进程退出清理临时文件。
- **绝不**访问 AceStep/GPU/网络/产品 DTO。

## 验收(我会亲自跑)
1. 对 3 个预设各跑一次(给定 key/bpm/duration/structure),都产出通过 `inspect_pcm24_wav` 的合法 WAV。
2. 未知 `style_preset` / 传路径 → 被拒(WorkerInputError),不渲染。
3. 空/未知授权的乐器 → 阻断激活。
4. 相同入参两次 → 字节级一致(确定性)。
5. stdio 协议 started/progress/result/error 与 music/sfx 一致。
6. manifest/日志里每个 stem 标 `exposed_solo: false`;无网络/GPU/AceStep 访问。

## 交付
- 产物**不 commit**,留我验收耳验。
- 完成后 PTY 报告:新增文件清单、3 个预设的样例 WAV 路径、确定性/门控自测结果。
- 有阻塞(比如某预设乐器授权不全)→ 停下报告,别用近似替代或宽松门控绕过。
