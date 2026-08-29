# Batch 24 — 系统交互 hybrid / asset-backed 实施报告

## 0. 当前状态

- 状态：`completed_failed_human_gate`；
- 固定人工包：4 组 / 8 条；
- 自动门槛：PASS；
- `qualification_granted=false`。

## 1. 来源与许可

- 来源：Kenney `Interface Sounds 1.0` 官方包；
- 官方页面声明：100 files、Creative Commons CC0；
- archive SHA-256：`f2193d072726d6758a5f7871b2dcc54dcce0d5c35c6f0a62f92549b327c81232`；
- 包内 License SHA-256：`f7966c773bbed0eca6a9c75081c44a178b38eae112724dbb5fdfbd4192d118a9`；
- source registry 冻结 12 个候选 OGG 的逐文件 SHA；
- pinned FFmpeg 将它们确定性 canonicalize 为 48 kHz、stereo、PCM24；
- canonical source index 记录 source/canonical 双哈希和音频特征。

未把网络 URL、整个素材包或 OGG decoder 接入运行时；实验输入均来自本地 hash-bound canonical WAV。

## 2. Hybrid 实现

Rust 诊断 renderer 严格读取 RIFF/WAVE chunks，接受 PCM24 或合法 WAVEFORMATEXTENSIBLE PCM24，验证 sample rate、channels、byte rate、block alignment、data 长度和重复 chunk。

固定候选：

- hover：Batch 22 失败锚点 vs `click_002` source-backed candidate；
- select：Batch 22 失败锚点 vs `select_002` source-backed candidate；
- progress_increment：`tick_004` vs `click_001`；
- workflow_step_advanced：`scroll_002` vs `scroll_003`；
- `scroll_001` 因 >8 kHz 能量比例 0.5137、频谱质心约 8.94 kHz，在 source characterization 阶段排除。

Rust 仅做固定时长、低通软化、1 ms click-free fade、去 DC、目标峰值和 PCM24 输出；不合成按钮/薄片/鼓膜材质，不开放 seed 或候选选择。

## 3. 自动证据

- canonical source：12/12 合同、hash、clip/DC/duration 通过；
- review output：8/8 48 kHz、stereo、PCM24；
- technical：8/8；
- 双运行 byte-stable：8/8；
- source lineage：6/6；
- Batch 22 baseline binding：2/2；
- unique audio SHA：8/8；
- progress context duration：increment 250 ms，workflow step 1100 ms；
- automatic gate：PASS；
- 页面与服务器不具备资格授予能力。

## 4. 解释边界

本轮只判断：

1. 真实 CC0 界面源是否能解决 hover/select 的语义问题；
2. 拆分后的 progress_increment / workflow_step_advanced 是否比单一 progress_tick 更清楚；
3. hybrid/asset-backed 是否值得进入正式开发。

即使本轮通过，也不会直接把素材或新事件提升到产品入口；必须再建立正式 runtime pack、来源分发策略和资格 overlay。

## 5. 人工门禁结果

- 固定人工响应：4/4 组、8/8 条完整；
- hover：hybrid 语义通过但舒适度仅 1，用户指出质量差、响度不稳定；
- select：A/B 均语义失败且不可用；
- progress_increment：A/B 均语义失败且不可用；
- workflow_step_advanced：A/B 均语义和结构失败且不可用；
- B 平均舒适度 1.25，低于 A 的 1.50；
- `hybrid_route_granted=false`、`qualification_granted=false`；
- 本批不允许追加人工试听。机器 PASS 只证明文件和实现合同成立，不代表感知质量或事件语义成立。
