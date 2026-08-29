# Batch 44 — 系统互动音效统一声音家族 A/B 验收计划

## 1. 目标

在不覆盖 production 音频的前提下，用两套真正不同、但各自内部统一的 Rust DSP 声音家族重渲染 Batch 42 的 10 个固定事件。用户一次性判断哪套能同时保持事件语义并形成同一产品的声音风格。

## 2. 两个候选家族

- `coherent-clear-resonant-v1`：清晰谐波声源、圆润瞬态、快速清洁包络、紧凑空间、短阻尼尾音；
- `coherent-soft-tactile-v1`：触感非谐波声源、柔和接触瞬态、触感落位包络、窄而偏干空间、材质阻尼尾音。

两套在 authority 规定的五个共享维度全部不同，不是 pitch/gain/EQ-only 变体。同一套内 10 个事件使用同一 family fingerprint 与五维 ID。

## 3. 冻结事件

固定 toggle_on、toggle_off、panel_open、panel_close、hover、progress_increment、workflow_step_advanced、delete_commit、denied、achievement。每对候选使用同一个 event-structure ID、相同帧数和相同事件强度目标，只更换完整声音家族。

## 4. 自动门禁

- 2 个 family × 10 个事件，固定 20 条；
- PCM24、48 kHz、stereo、无削波；
- 双轮 byte-stable；
- 20/20 audio hash 唯一；
- 每个 family 只有一个 fingerprint 与一套五维 ID；
- A/B 五个共享维度全部不同；
- 每个事件 A/B 结构 ID 与帧数一致；
- A/B 不得退化为近乎相同波形；
- 机器不能授予语义或套装资格。

## 5. 人工验收

评审页匿名显示套装 A/B。用户逐事件分别判断语义、结构、舒适度和单条可用性，最后分别判断两套的风格统一、事件区分和整套可用性，并选择 A/B/都可/都不可。

提交本身不自动晋级。没有完整套装通过时停止，不追加第三套；如有一套通过，后续只把该 family 迁入 production 并执行一次生产字节回归，不再重新发明事件声音。
