# Batch 23 — 系统交互 material-first 有限诊断实施报告

## 0. 状态

- 实施状态：`ready_for_bounded_human_diagnostic`；
- 固定分母：5 组 / 10 条；
- Rust 双运行：完成；
- 自动门槛：PASS；
- 资格：`qualification_granted=false`。

## 1. 实施变化

候选 B 不再使用 Batch 22 的 `0.68 * tonal carrier + semantic layer` 作为统一结构，而按事件直接合成 material-first 声源：

- hover：带限空气边缘、软触点和极低电平共振；
- select：接触瞬态、178/296 Hz 实体模态、短按压过程和轻微回弹；
- progress_tick：接合、300 ms 移动过程和落位共振，总时长 720 ms；
- toggle_on：触点、225 ms 机构摩擦和锁止；
- notification：360/455 Hz 阻尼双段共振，限制高次泛音。

所有候选均由 Rust 确定性生成，不使用 Python 声音事实源、外部素材、模型、CUDA、seed 或多候选筛选。

## 2. A/B 绑定

每组 A 的音频 SHA 与 Batch 22 人工页逐项完全一致：

- hover：`db4fc3bd5705978c427a36a69804395f3dacefd7f9ac221db82e325e99855817`；
- select：`7184304addfc82a571ec7ce4609be97ca012908b2cf573a80e2206c8f5d837f2`；
- progress_tick：`34fba8c23032d84df7a0e8edff69a467fa886210e009c81ea820239b82916259`；
- toggle_on：`37f5137abd0b694f7d20187921d58f750b3d562a512e6b6c22d1fd75775d2306`；
- notification：`2f4f6b4aebb7720f2bdd54e2af2a5918de970d9c8996096016127cc2c53861ad`。

页面不公开 A/B 的架构身份，只在 private answer key 中记录。页面不得授予资格。

## 3. 自动结果

- 10/10 48 kHz、stereo、PCM24；
- 10/10 technical pass；
- 10/10 双运行 byte-stable；
- 5/5 Batch 22 baseline hash binding；
- 10 unique audio SHA；
- 10/10 clip count=0；
- DC 与峰值安全预算全部通过；
- automatic gate：PASS。

权威输出：`outputs/sfx-batch23/system-interaction-material-first-diagnostic-v1/`。

## 4. 解释边界

本轮只回答“material-first 是否值得进入正式 v3 开发”。即使 B 胜出，也不会直接授予系统音效稳定质量；需要按 Batch 23 计划的成功条件分析后，再决定是否另立 v3 生产计划。

## 5. 最终人工结果

- 新方案 B 单独胜出：0/5；
- hover/select/progress 的 B 语义通过：0/3；
- A 平均舒适度：2.8；
- B 平均舒适度：2.6；
- B 新增结构错误：toggle_on；
- 唯一明确改进：notification，B 舒适度 5、语义/结构/可用均通过；
- 最终 disposition：`material_first_rejected_evaluate_hybrid_or_asset_backed_architecture`；
- `material_first_route_granted=false`；
- `qualification_granted=false`。

详细证据见 `BATCH23-system-interaction-material-first-diagnostic-human-analysis-report.md`。
