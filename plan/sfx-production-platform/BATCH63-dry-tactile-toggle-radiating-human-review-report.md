# Batch 63 — dry-tactile radiating toggle human review report

## 结论

`MARGINAL / NOT PROMOTABLE — 修复没有消除人耳感知的隔挡与水下传声感。`

精确试听包 `system_review_2c8154dbf6ba4443` 的人工判断为高置信度 `marginal`，没有授予 internal stable quality：

- event clarity：通过；
- causal coherence：通过；
- comfort：通过；
- repetition suitability：通过；
- production usability：失败；
- dry-tactile theme cohesion：失败。

人工原始反馈是：“仍然像是隔着东西的闷感，这次像是在水里听声音，这个音效是从水里传过来的”。原始 `human-response.json` SHA-256 为 `ae7ec9c6d96a33462fb572cc8b3b3a5fe4b4e65456cc0fd1b0fa1f8024653f44`。

## 证据绑定

- package id：`system_review_2c8154dbf6ba4443`；
- candidate score SHA-256：`0765891b8fb43ee076a58d6da4ca5fabd4d596eb7f44646a48f61b1da0e34ec9`；
- renderer source SHA-256：`569a7c5d38fcc0be6d8af238593ff7e1b9ce8714487a370d4329e2258b744efa`；
- candidate WAV SHA-256：`c29be386fa4d7e37c8b433a35b5c03b3268714f16e19b8d15ff22b2ba323e0d8`；
- preflight receipt SHA-256：`02440783a58d50650dfaa0470d27b5fb2a602e8b3455347b5aee6aef0d863014`；
- accepted anchor WAV SHA-256：`cf780365b3b37917165556fb9eb75367b261a0202fcf609de053e3917cada44b`；
- production reachable：false。

## 为什么机器门禁仍然误放行

Batch 63 的一阶 300 Hz high-pass energy share 从旧候选的约 21 milli 提高到 517 milli，crest 从约 9.98 dB 提高到 16.43 dB，但这两个指标不足以证明“开放、近场、干爽”的传输质感。

对最终候选与 accepted anchor 的完整 FFT 重算显示：

| 频段/指标 | accepted `item_docked` anchor | Batch 63 candidate |
| --- | ---: | ---: |
| 0–120 Hz energy | 2.969% | 34.598% |
| 120–300 Hz energy | 88.497% | 37.960% |
| 300–800 Hz energy | 6.998% | 27.322% |
| 800–1500 Hz energy | 0.463% | 0.118% |
| 1500 Hz 以上 | 1.073% | 约 0.002% |
| global spectral centroid | 约 279.9 Hz | 约 218.3 Hz |
| spectral flatness | 约 0.005281 | 接近 0 |

一阶 high-pass 具有宽缓过渡带，会把 300–800 Hz 的窄带共振大量计入“高频辐射”，却没有识别候选缺少 800 Hz 以上的短时接触细节、频谱极窄以及 120 Hz 以下能量过多。用户听到的“水下传声”与这一窄带、低重心、几乎无宽带接触细节的结果一致。

因此 Batch 63 的 radiation gate 只证明“没有继续直接输出极端低频 modal displacement”，不能证明人耳所需的清晰材质辐射。`causal_radiation_passed=true` 仍是必要诊断，但不再被解释为感知质量成立。

## 停止决定

- 本候选禁止进入 production registry 或 theme qualification；
- 不再对同一 WAV 或同一纯窄带 modal 架构请求人工验收；
- 不通过提高音高、加 EQ、缩短尾音或继续抬高现有 high-pass/crest 阈值重试；
- `dry_tactile × toggle_engaged` 再次暂停，遵守“两次架构修复仍未达到 solid”的停止规则；
- 下一步先研究并离线验证：由真实接触力变化触发的短时宽带微接触激励、模态 Q/阻尼、120 Hz 以下能量约束、真实 800 Hz 以上瞬态能量以及窄带/tonality 污染；
- 新门禁必须先用 accepted anchors 与 Batch 62/63 rejected artifacts 校准，能够同时接受真实 anchor、拒绝两个失败样本后，才允许生成新的有界试听包。

