# SFX Production Platform Batch 8 — Category-specific UI 确定性合成计划

- 状态：Approved for source development
- 日期：2026-08-16
- 首个范围：`ui`
- 生产资格：未批准；route 保持 `diagnostic_only`

## 1. 背景与决定

Batch 7 证明 provider 可以无痛热替换，但 MOSS-SoundEffect v2.0 在固定 24 条自动资格中只有 3/24 被接受，没有 category 达到 6/6。按 Batch 7 的失败出口，不再无界调 prompt 或继续追加 seed，而转为 category-specific supply chain。

UI 是第一个目标：确认、错误、切换等短促界面声具有明确轮廓、时长和频率关系，可以由冻结参数的确定性 DSP 合成，避免通用生成模型把它们变成噪声、音乐片段或不可复现的随机结果。

## 2. 不变量

1. 上层 `SfxProductionIntent`、候选、审核、mastering、交付和 public wire 不变。
2. 首轮仅生成 Batch 6A 已冻结的两个 UI scenario，每个三个共享 seed，固定分母 6 条。
3. seed 只允许有界微扰，不允许改变事件结构；不得在看到结果后追加 seed 或改阈值。
4. 输出为 48 kHz、stereo、PCM24 WAV，中心声像，无语音、无音乐床。
5. 复用冻结的 signal、CLAP semantic margin、Audiobox 与 UI structural gate。
6. 只有 6/6 自动通过才允许最多两个 scenario-blind 人耳终校准；否则用户试听为 0。
7. 自动门禁通过也不自动授予 production qualification，human-only 批准和独立 review 仍不可跳过。
8. 终校准固定选取既有有序 seed 集的中间 seed `130363`，每个 scenario 一条；该规则不读取单条分数，不允许挑最高分样本。

## 3. 分阶段实施

### 3.1 离线 pilot

- 冻结 renderer version、两个 scenario、三个 seed、时长与语义 caption；
- 标准库 DSP renderer 原子写入 WAV 与 hash-bound manifest；
- 同一 plan 重跑必须 byte-identical；
- plan 缺字段、重复 seed、额外 case、非法时长或 renderer drift 必须 fail-closed。

### 3.2 自动资格

- 6 条固定分母全部进入 signal、CLAP、Audiobox、structural gate；
- runtime failure 和 gate rejection 全部留在分母；
- 只有两个 scenario 的三个 seed 均通过，`automatic_qualification_pilot_passed=true`；
- 未通过时直接停止，不产生用户试听任务。

### 3.3 生产接入

只有 pilot 6/6 且最多两组人耳终校准通过后，才把 renderer 接入 provider-neutral planner/worker，并只升级 `ui` route。其他 category 继续 `diagnostic_only`，不得借 UI 结果一并升级。

## 4. 退出条件

1. renderer 与 manifest 的 deterministic/tamper tests 通过；
2. 6/6 固定自动资格完成且证据 hash 冻结；
3. 若自动资格失败，结论为 UI renderer 未通过，不继续无界调参；
4. 若自动资格通过，最多两组盲听完成且 human-only 记录闭合；
5. production adapter 接入后，公共合同、项目恢复和 blind review 无回归；
6. focused/full tests、fmt/check/diff 与独立 review 通过。
