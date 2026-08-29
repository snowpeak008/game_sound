# Batch 30 — 普通通知增益均衡与单元资格恢复计划

- 状态：`completed_cell_promoted_no_additional_human_review`；

## 0. 边界

只对 Batch 29 人审通过的 B 做 +1.5 dB 固定增益，使峰值从 -9.5 dBFS 到 -8 dBFS。禁止改变样本时序、包络、频谱、时长、声道关系或触点数。

只恢复 `notification × neutral_clear--balanced`，其他 notification 风格继续 blocked；confirm、error、warning 不变。

## 1. 实现

1. production renderer 使用 `notification-crisp-dsp-v1.1`；
2. 新增事件×风格单元 override authority；
3. Rust 在 event 与 style 同时闭合后才放行；
4. Ajv request/response 对 notification 强制 style 为 neutral clear；
5. Desktop 选择 notification 时只显示 neutral clear；
6. 自定义 resolver 若解析为 notification + 其他 style，必须 fail closed。

## 2. 自动退出

- production 未量化波形算法与人审 B 相同；PCM24 量化后相对 B 的 +1.5 dB 映射误差不超过 2 LSB，相关性至少 0.999999999；
- 峰值 -8 dBFS、无削波、active RMS 合格；
- 两次生产渲染逐字节一致；
- 3 × 16 原正式组合哈希不变；
- notification 另外 15 风格的 Rust/Ajv/Desktop mutation 全部拒绝；
- 无新增人工试听。
