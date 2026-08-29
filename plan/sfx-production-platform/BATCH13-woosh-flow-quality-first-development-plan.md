# SFX Production Platform Batch 13 — Woosh-Flow 质量优先开发计划

- 状态：Approved for real execution（用户于 2026-08-16 明确要求开始开发）
- 当前主候选：Sony AI Woosh-Flow public v1.0.0
- 目标：内部学习型音效生成软件；当前不对外传播、不商业发布
- 第一优先级：实际音效质量

## 目标修正

模型权重的商业发布许可不再作为当前候选淘汰条件。许可证仍要记录并约束未来传播，但当前模型排序固定为：

1. 人工听感、语义和事件结构；
2. 本机稳定、可复现运行；
3. 自动技术 QA；
4. provider adapter 与对外发布能力。

当前“稳定质量资格”只表示可用于本项目内部稳定生成，不表示商业发布资格。

## 官方 intake

- release：`v1.0.0`
- source revision：`f6ff658efc6d63dee9959964cd75c63415910a19`
- asset：`Woosh-Flow.zip`
- bytes：`1253883744`
- GitHub official SHA-256：`f748c70972798ca09f98fe49e505e700ccfe4d38b3b12b955a06cb89aa0e024c`
- 下载只进入既有 `offline-cache/staging/woosh-v1.0.0-downloads/`
- archive 必须先完成 bytes/SHA/member/path 检查，再允许安装 `config.yaml` 与 `weights.safetensors`

## 技术 smoke

第一步只运行一条与 Batch 11 相同的木柴燃烧输入：

- seed：`304253`
- latent frames：`501`
- 目标时长：5 秒
- CFG：4.5
- ODE：`dopri5`
- `rtol=atol=0.001`
- mastering：`ambience_natural`

运行继续采用分阶段 GPU residency：CPU 文本 conditioning → 仅 Flow DiT 进 GPU → latent 回 CPU → 仅 Woosh-AE 进 GPU。技术 smoke 必须记录真实 ODE function evaluations、时间、显存峰值、WAV hash 和技术 QA；不得把技术通过称为质量通过。

## 质量验证边界

技术 smoke 成功后，下一阶段才建立 Woosh-Flow 与已验收 DFlow 的小型匿名质量对照。禁止直接生成新的 12/48 条大批次，也禁止按结果补 seed。人工预算必须在执行前冻结，并以最少样本回答“完整 Flow 是否实际改善质量”。

## 停止条件

- archive/hash/source/runtime 任一不闭合：停止，不生成；
- OOM、NaN、无声或 WAV 合同失败：先修技术链，不交给用户验收；
- Flow 没有明确改善：停止增加推理成本，转测 AudioX；
- Flow 明确改善：再按类别进入固定跨 seed 稳定性验证。

本批不进行 provider adapter、Desktop route 或商业发布开发。
