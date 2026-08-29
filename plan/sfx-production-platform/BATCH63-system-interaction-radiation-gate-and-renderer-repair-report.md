# Batch 63 — 系统音效辐射门禁与 over-center renderer 修复报告

## 结论

Batch 63 已把 Batch 62 人工发现的“事件逻辑正确，但声音闷、像隔着东西、材质不完整”固化成机器可阻断的失败类型，并完成一个不靠 EQ、音高或整体响度掩盖问题的离线架构修复。

本批没有生成新的人工试听页，没有请求用户重复验收，也没有授予新的 production cell 或主题资格。

## 人工结论闭包

Batch 62 原始候选保留为永久回归样本：

- package id：`system_review_62b964ac50158c94`；
- human response SHA-256：`9efe017299128bf22e42f22d80fcfb17677355f101854779d0f74e2ba0cf35d4`；
- event clarity、causal coherence、comfort、repetition suitability：通过；
- production usability、theme cohesion：失败；
- quality tier：`marginal`，confidence：`high`；
- production promotion：禁止。

旧 renderer 的因果阶段检查仍为 true，但现在会稳定得到：

- `causal_radiation_highpass_energy_below_contract`；
- `causal_radiation_crest_below_contract`；
- `passed=false`；
- `review_pack_allowed=false`。

这保证同一类失真以后不会再次进入试听包等待人工发现。

## 新增机器门禁

因果可听性 registry 新增可选、exact renderer/event 绑定的 radiation 合同：

- `minimum_highpass_300_energy_share_milli`：300 Hz 一阶高通后能量占完整能量的最低比例；
- `minimum_crest_millidb`：峰值相对 RMS 的最低动态余量。

门禁直接解码 renderer 实际生成的 48 kHz PCM24 WAV 并重算，不接受 renderer 自报数值。300 Hz 高通使用确定性一阶滤波器，不引入 FFT 依赖；它用于识别模态位移、控制包络或近直流慢变信号被误当成辐射音频的情况。

preflight receipt 新增独立的 `causal_radiation_passed`，不把“阶段可听”与“辐射清晰”混成同一布尔值。失败 receipt 允许保留真实的部分结果，例如 Batch 62 为 phase=true、radiation=false，但任何 `passed=true` receipt 必须两者都为 true。

当前 registry 原始字节 SHA-256：
`c0ff76ca11dde95827668b6b75bf81a4f4e2959b6d84c66b425a479ec99a8d71`。

## renderer 架构修复

Batch 62 的二阶 modal state 原本直接输出 displacement。慢变接触力在位移响应中产生巨大的低频/近直流分量，峰值归一化后压没了中高频模态，因此虽然事件顺序成立，人耳仍会听成“闷在里面”。

新 renderer `render_toggle_over_center_radiating_contact` 保留同一个 over-center switch state、同一 press→detent 连续能量转移和零噪声事实，但只把相邻 modal displacement 的差分作为 surface velocity 辐射出去。操作驱动从 declared onset 开始具有真实非零速度，避免数学平滑函数把按压起点延后。

冻结身份：

- renderer source SHA-256：`569a7c5d38fcc0be6d8af238593ff7e1b9ce8714487a370d4329e2258b744efa`；
- candidate WAV SHA-256：`c29be386fa4d7e37c8b433a35b5c03b3268714f16e19b8d15ff22b2ba323e0d8`；
- observed high-pass energy share：`517 milli`，合同下限 `120 milli`；
- observed crest：`16,428 millidB`，合同下限 `12,000 millidB`。

作为对照，人工否决的 Batch 62 旧候选约为 `21 milli / 9,977 millidB`，因此不是贴线放行，而是明确跨过了两个独立门槛。

## 验证

- timbre-application：169 unit tests + 27 integration tests，全部通过；
- Rust workspace：403 passed，0 failed；1 个需要空闲 NVIDIA GPU 的 Stable Audio 3 E2E ignored；
- Batch 57/58/61/62/63 Node strict contract：15 passed；
- Desktop production build：PASS，55 modules transformed；
- `npm run check:workspace`：PASS；
- `cargo fmt --all -- --check`、`git diff --check`：PASS。

## 人工边界与下一步

本批能保证已知的“低频位移冒充真实辐射、导致隔挡感与材质缺失”不会再次被放行，也能保证修复没有破坏事件阶段和 exact source/score/WAV 身份。它不能仅凭数值宣布审美与产品语义已经获得人类批准。

因此新候选目前只是一份 machine-approved、non-production 的离线修复证据。按照有界试听规则，不立即让用户继续验证；等积累到下一组真正新增且机器通过的代表性事件后，再安排一次小规模人工验收，而不是围绕同一 toggle 无限重试。

## 人工复验后的更正（2026-08-23）

随后进行的单候选人工复验仍得到高置信度 `marginal / not promotable`。用户继续听到“隔着东西”的闷感，并明确描述为“像是在水里听声音”。因此本报告中关于新指标能够代表“清晰辐射”的表述仅适用于阻断 Batch 62 极端 displacement 泄漏，不能外推为人耳感知质量保证。

完整复验结论与频带反证见 `BATCH63-dry-tactile-toggle-radiating-human-review-report.md`。该复验优先于本实施报告的预期判断；当前候选不得进入 production，现有 high-pass/crest 指标不得单独授权下一轮试听。
