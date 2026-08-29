# Batch 22 — 系统交互语义材质修复调查报告

## 1. 检查结论

Batch 21 的失败不是随机波动，也不是单纯音量或音高设置错误。当前 renderer 的事件层只能声明脉冲时间、时长、音高和相对幅度；真正的声源、瞬态、包络、空间和尾音全部由 style 层统一提供。于是 hover、select、progress、delete 在 `neutral_clear--balanced` 下本质上都是同一套正弦混合声改变音高和长度，无法形成用户要求的触觉、步进或消解含义。

本次仅检查、记录、分析和制定计划，没有修改公开 Rust/IPC/Desktop 生产入口，也没有授予新资格。

## 2. 证据闭包

- 固定人工分母：6 组 / 12 条；
- generation technical：12/12；
- generation unique hash：12/12；
- Batch 16 回归锚点：2/2；
- human response SHA-256：`31a9884d5cbd9c5eeb72faacd239d51e28f0dd9477b170c4bfa709c1c82e7234`；
- human analysis SHA-256：`5291a402ddb68dcbe52d50a4da89ae062417a60088b659552a262333c43fcc0f`；
- grammar accepted：8/12；
- production quality candidate（comfort >= 3）：3/12；
- mean comfort：2.416667/5；
- qualification：false。

失败事件为 hover、select、progress_tick、delete_commit；低舒适度但语法成立的事件为 toggle_on、toggle_off、panel_open、panel_close、notification。

## 3. 源码根因

### 3.1 事件层只有 tonal pulse，没有语义材质

`crates/application/src/system_interaction_template.rs` 的 `EventSpec` 只包含 `target_ms` 和 `pulses`，`PulseSpec` 只包含时间、频率和幅度。`render_samples` 对所有事件调用同一个 `source_sample(archetype, ...)` 与 `transient_sample(archetype, ...)`。

结果：

- hover 没有空气触碰或轻触边缘；
- select 没有按钮触点与低频实体回馈；
- progress 没有步进、棘轮或队列推进线索；
- delete 没有消解、折叠、碎散或移除终止线索；
- toggle/panel 虽靠上行/下行建立方向，但质感仍是简单音调。

### 3.2 所有生产事件被统一归一到同一峰值

Rust 使用全局 `TARGET_PEAK`，渲染结束后对整个事件统一峰值归一化。单脉冲事件中的 `amplitude` 会被最终归一化抵消，无法形成 hover < select、progress < complete 的真实响度层级。

Batch 21 实验阶段已为事件冻结不同峰值，但该能力尚未进入生产 Rust renderer。

### 3.3 Style DNA 注册表与运行时控制不闭合

`tools/sfx/build_system_interaction_style_registry.py` 声明 9 个控制维度：brightness、transient hardness、attack、decay、modulation、stereo width、tail、saturation、texture。

Rust `StyleControls` 只消费 6 个：attack、decay、modulation、width、tail、saturation。brightness、transient hardness、texture 没有进入运行时控制，注册表对有效设计的声明强于实际 renderer。

这不是 Batch 21 单条失败的唯一原因，但如果不修，后续 128 风格扩展会继续存在“注册表说有变化、运行时没有对应控制”的风险。

### 3.4 当前音色由硬编码振荡器直接输出，缺少真实处理层

- `neutral_clear` 是正弦 + 少量二次谐波；
- `precise_click` 实际是极短高次正弦，不是带频谱形状的触点瞬态；
- 注册表中的 filtered、texture、brightness 等命名没有对应统一滤波/纹理处理链；
- square、triangle、quantized 类风格没有统一抗混叠策略；
- 仅做去均值和 peak normalization，没有事件级 RMS/crest/intensity profile。

用户所说“只是单纯的简单声音”与该实现一致。

### 3.5 自动指标只能证明文件健康，不能证明事件含义

Batch 21 的 12/12 technical pass、unique hash 与低相关度均真实，但这些指标只证明没有静音、削波、重复文件或明显复制。它们无法判断 hover 是否像 hover、delete 是否像 delete。

此外，现有 tail energy 使用固定文件尾窗；achievement 的 `0.898486` 主要包含最后一个延长音，不等同于空间混响。下一版必须使用事件相对窗口，不能继续把通用 tail proxy 当作所有事件的同一语义指标。

### 3.6 公开合同仍只有四类事件

Rust enum、bounded text resolver、IPC DTO 和 Desktop TypeScript 只公开 confirm/error/warning/notification。Batch 21 新事件尚未污染公开生产入口，这是正确的 fail-closed 状态；修复应先在内部 v2 路径完成资格，再原子提升，不能边开发边暴露未通过事件。

## 4. 数据解释

通过事件并非简单由“脉冲更多”决定：toggle/panel 有 2–3 段仍只有舒适度 2，而 confirm/achievement 分别为 4。说明次数和方向可以承载语义，但高质量还需要瞬态材质、频谱厚度、事件层级和结尾收束共同成立。

notification 作为既有锚点本轮仍被标记可用，但舒适度只有 2；因此不得用“旧资格”掩盖当前听感反馈。旧 v1 可继续维持现状，v2 的 stable-quality 声明必须重新走资格闭包。

## 5. 修复方向

修复必须同时处理三层：

1. 事件层新增可识别的 semantic material/layer，不再只靠音高；
2. style 层全部控制维度真实进入 renderer，并保持 style 不接管事件方向；
3. mastering 层增加事件级 peak/RMS/intensity，不再全局统一归一。

执行方案见 `BATCH22-system-interaction-semantic-material-repair-development-plan.md`。

