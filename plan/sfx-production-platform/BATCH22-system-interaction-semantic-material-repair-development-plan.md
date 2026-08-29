# Batch 22 — 系统交互语义材质与质量修复开发计划

## 0. 状态与目标

- 计划版本：1.0；
- 当前状态：ready_for_implementation；
- 目标：修复 Batch 21 暴露的事件语义与音色质量问题，在不增加模型、网络或外部素材的前提下，形成可版本化、可自动验证、最多再进行一次固定 8 条人工终审的系统交互 renderer v2；
- 当前资格：`event_grammar_expansion_granted=false`、`system_interaction_stable_quality_granted=false`。

本计划不通过随机 seed、多候选筛选或反复人工试听寻找偶然好结果。所有声音必须确定性、byte-stable，同一合同只能产生一个权威输出。

## 1. 权威输入与不变边界

### 1.1 权威输入

- Batch 16：16 个基础 archetype 的一次性人工风格批准；
- Batch 16：现有 confirm/error/warning/notification × 16 balanced styles 自动矩阵；
- Batch 21：12 条固定事件人工响应；
- Batch 22 调查报告：事件层、style 层和 mastering 层根因。

### 1.2 不变边界

- 48 kHz、stereo、PCM24；
- 本地确定性 DSP，无 Python/CUDA/模型运行时依赖；
- 不访问网络，不引入外部音频或采样素材；
- style 不拥有事件音高方向、次数或顺序；
- 新事件在最终资格前不得出现在公开 Rust enum、IPC 或 Desktop 标准模板；
- v1 资格文件、音频、manifest 与公开四事件入口保持原样，v2 不覆盖历史证据。

## 2. 固定事件范围

v2 最终事件集合固定为 14 个，不在本计划内继续扩张：

1. confirm；
2. error；
3. warning；
4. notification；
5. hover；
6. select；
7. toggle_on；
8. toggle_off；
9. panel_open；
10. panel_close；
11. progress_tick；
12. delete_commit；
13. denied；
14. achievement。

修复重点固定为 9 个：

- 语义/可用失败：hover、select、progress_tick、delete_commit；
- 语法通过但舒适度 2：toggle_on、toggle_off、panel_open、panel_close、notification。

confirm、denied、achievement 作为人工质量锚点；error/warning 保持 v1 生产回归锚点。

## 3. v2 架构

### 3.1 单一权威事件注册表

新增严格的 `system-interaction-event-registry.v2.json`，每个事件必须包含：

- event ID、中文/英文稳定标签；
- target duration；
- intensity class 与精确 target peak；
- event-relative RMS/crest 范围；
- tonal pulses；
- semantic material layer；
- expected onset count；
- expected pitch/energy direction；
- event-relative body/tail windows；
- loop=false 与 repetition policy。

Rust constants、Desktop event union/labels、测试 fixture 均由该注册表生成或严格校验，禁止继续手写三份事件事实源。

### 3.2 事件语义材质层

在 `EventSpecV2` 中新增 `SemanticMaterial`，固定实现以下确定性结构：

| 事件族 | semantic material | 必须形成的可听线索 |
|---|---|---|
| hover | `AirEdgeTouch` | 极短空气边缘 + 软触点，不像完成音 |
| select | `TactilePress` | 高频触点 + 低频按钮实体回馈，只发生一次 |
| toggle | `SwitchLatch` | 启动触点、状态移动、落位，on/off 方向相反 |
| panel | `PanelMotion` | 短空气移动 + 三段展开/收束，不冒充奖励 |
| progress | `ProgressStep` | 一个可重复但本次只响一次的步进/棘轮线索 |
| delete | `DestructiveDissolve` | 短颗粒消解 + 低位终止，不像普通错误 |
| denied | `BlockedReturn` | 两次低位阻挡/回弹，保持 Batch 21 可用语义 |
| achievement | `RewardBloom` | 多段上行 + 受控闪光尾，保持 Batch 21 质量锚点 |
| tonal core | `TonalGesture` | confirm/error/warning/notification 的基础信息手势 |

semantic material 只定义动作结构和层时间，不定义风格材质。实际噪声颜色、谐波比例、瞬态软硬、空间和尾音仍由 Style DNA 调制。

### 3.3 Style DNA 运行时闭包

Rust `StyleControlsV2` 必须完整消费注册表的 9 个控制：

- brightness；
- transient hardness；
- attack；
- decay；
- modulation depth；
- stereo width；
- tail；
- saturation；
- texture。

新增生成器把 canonical registry/profile fingerprint 写入 Rust checked-in generated module。测试必须证明：

- 16 个 balanced profile 的 9 个值与 JSON 完全一致；
- 任何一个值改变都会改变 profile fingerprint 和至少一个对应 DSP stage；
- qualification overlay 仍只允许明确获批 profile；
- raw DSP controls 不进入公开 IPC/Desktop response。

### 3.4 实际音频处理层

只使用确定性本地算法：

- band-limited/oversampled oscillator 或 PolyBLEP，降低 square/triangle/quantized alias；
- 一阶/双二阶 low-pass、high-pass、band-pass，用 brightness 和 texture 控制真实频谱；
- 多层 transient：click/noise/body 分离，由 transient hardness 调制；
- click-free attack/release 与事件相对 tail envelope；
- saturation 前后固定 headroom；
- 确定性噪声由 `event_id + style_fingerprint + renderer_version` 派生，不开放 seed，也不生成候选。

### 3.5 事件级 mastering

移除单一 `TARGET_PEAK` 对全部事件的统治，事件注册表冻结 intensity class：

- subtle：hover、progress；
- normal：select、toggle、panel、notification；
- firm：confirm、error、denied、delete；
- attention：warning；
- reward：achievement。

每个事件使用精确 target peak 与 event-relative RMS/crest 范围。单脉冲事件的相对 amplitude 不得再被统一归一化悄悄抵消。所有最终峰值仍不得高于 -8 dBFS。

## 4. 开发阶段

### Phase A — v2 合同与生成代码

1. 新增 event registry v2 schema、canonical instance 和 negative fixtures；
2. 新增 style runtime codegen，关闭 9→6 控制维度漂移；
3. 生成 Rust 内部常量和 Desktop 预备类型，但不接公开命令；
4. 冻结 renderer version、registry hashes、event fingerprints。

退出：schema/Ajv/Rust 对 missing/null/unknown/enum casing/nested future/重复 ID/fingerprint tamper 全部一致拒绝。

### Phase B — 内部 Rust renderer v2

1. 在 application 内新增未公开的 v2 renderer；
2. 实现 semantic materials、真实 filters、anti-alias、9 维 style controls 和 event mastering；
3. v1 service 继续服务现有四事件，不调用 v2；
4. 通过 Rust-only review pack exporter 生成 WAV，Python 不作为声音事实源。

退出：14 × 16 balanced styles 可在 Rust 内确定性渲染，任何失败不回退 v1、不切换模型、不生成替代 seed。

### Phase C — 自动 224 条矩阵

固定 `14 events × 16 balanced styles = 224 WAV`，完整重跑两次。必须满足：

- 224/224 WAV contract；
- 224/224 clip count=0、DC within bound、finite samples；
- 224/224 event-specific peak/RMS/crest；
- 224/224 onset count 与方向 grammar 保持；
- 224 unique audio SHA-256；
- 两次运行 224/224 byte-identical；
- 同事件跨风格最大绝对相关度 < 0.97；
- 同风格关键事件对（hover/select、toggle on/off、panel open/close、progress/confirm、delete/denied、achievement/notification）最大绝对相关度 < 0.97；
- non-glitch styles 高频 alias proxy 低于冻结预算；glitch/pixel/arcade 使用独立但有限预算；
- event-relative tail 检查，不再使用全文件统一尾窗；
- v1 confirm/error/warning 的 neutral anchor hash 保持；notification 允许因质量修复产生 v2 新 hash，但必须记录 supersedes lineage。

任何一项失败，禁止生成最终人工页。

### Phase D — 固定 8 条最终人工终审

最终分母在开发前冻结为以下 8 条，不追加版本：

1. hover × neutral_clear；
2. select × neutral_clear；
3. progress_tick × neutral_clear；
4. delete_commit × neutral_clear；
5. toggle_on × neutral_clear；
6. panel_close × neutral_clear；
7. notification × luxury_glass；
8. achievement × cyber_glitch。

选择理由：前四条覆盖所有 Batch 21 失败；第 5–7 条覆盖低舒适度与单音质量；第 8 条覆盖多段事件在高纹理风格下是否仍保持语义。

用户只进行这一次终审，每条必须同时满足：

- target suitability/semantic identity=pass；
- event structure=pass；
- production usable=true；
- comfort >= 3；
- 全包平均 comfort >= 3.5；
- 8/8 固定分母完整提交；
- 页面与服务器不能自行授予 qualification。

### Phase E — 资格与公开提升

只有 Phase C 与 Phase D 全部通过后：

1. 创建 v2 non-circular qualification overlay，绑定 registry、renderer、224 matrix、human response 与 analysis hashes；
2. 将 14-event enum/resolver/IPC/Desktop 标准模板原子切换到 v2；
3. custom bounded resolver 增加 14 类中英文词汇，并继续对多事件描述 fail-closed；
4. 更新 Rust、IPC、Tauri、Desktop、Node/Ajv 合同；
5. v1 历史证据保留，v2 resolution 明确返回新 registry/qualification hashes；
6. production readiness 只能来自 overlay，不写入基础 registry。

若最终 8 条任一不通过，本计划结束为 FAIL：不创建 v2 qualification，不公开新事件，不追加第三个人工包。失败事件保持 blocked；公开产品继续使用现有 v1 四事件。后续若用户明确要求，可另开新计划决定缩减事件集合或更换声源架构。

## 5. 测试矩阵

### 5.1 Rust application

- 14 event IDs 与 exact registry binding；
- 16 balanced styles × 9 controls parity；
- semantic material unit tests；
- event peak/RMS/onset/direction/tail tests；
- byte-stable WAV tests；
- unsafe/malformed registry mutations；
- v1 service no-regression while v2 unqualified；
- qualification promotion only after exact evidence binding。

### 5.2 IPC/Desktop

- promotion 前新 enum 值严格拒绝；
- promotion 后 missing/null/unknown/enum casing/nested future 严格拒绝；
- standard dropdown 14 条顺序和标签与 registry 一致；
- custom resolver 中英文 exact/ambiguous/unsupported tests；
- 内存试听和用户主动导出保持，不自动下载；
- raw controls、路径、provider identity 不进入 response。

### 5.3 Python/Node 证据工具

- 224 matrix manifest/hash recomputation；
- event-aware technical metrics；
- fixed 8 review package and response binding；
- analyzer truth table；
- schema/Ajv strict mutation matrix；
- review server invalid denominator/order/package/purpose/qualification mutations。

### 5.4 全量回归

- focused Batch 14–17、21–22；
- `cargo fmt --all -- --check`；
- `cargo test --workspace --locked --offline`；
- `cargo check --workspace --locked --offline`；
- Batch 0–22 Node/Ajv relevant suites；
- `npm run check:workspace`；
- Desktop production build；
- scoped `git diff --check`。

## 6. 文件范围

计划内允许新增/修改：

- `schemas/sfx/qualification/` 下 v2 event/style runtime/qualification contracts；
- `crates/application/src/system_interaction_template*.rs` 及生成模块；
- `crates/ipc/src/lib.rs`；
- `apps/desktop/src/sfx-production/`；
- `tools/sfx/` Batch 22 generator/analyzer/review tools；
- `tests/python/` 与相关 Rust/Node tests；
- `outputs/sfx-batch22/` 新证据；
- `plan/sfx-production-platform/` Batch 22 报告。

禁止修改/覆盖：

- Batch 14–21 已有音频、人工响应、manifest 与报告；
- 历史资格文件；
- 模型缓存、法务证据、外部素材；
- 与系统交互音效无关的音乐/TTS/Unity 功能。

## 7. 完成定义

Batch 22 只有满足以下全部条件才算完成：

1. 三层根因均在生产 Rust v2 中关闭；
2. Style DNA 9 个控制与运行时完全一致；
3. 224 自动矩阵全绿且 byte-stable；
4. 固定 8 条人工终审达到 8/8、每条 comfort >=3、平均 >=3.5；
5. v2 qualification overlay hash closure 成立；
6. 公共 14-event Rust/IPC/Desktop 合同一致；
7. focused/full regression 全部通过；
8. `system_interaction_stable_quality_granted=true` 只出现在最终 evidence-bound overlay，不由计划、代码或 AI 预先声称。

