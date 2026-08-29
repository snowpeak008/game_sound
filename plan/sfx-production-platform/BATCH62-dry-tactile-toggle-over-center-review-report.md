# Batch 62 — dry-tactile over-center toggle human review report

## 结论

`MARGINAL / NOT PROMOTABLE — 事件逻辑成立，但辐射与材质表现不合格。`

本轮精确试听包 `system_review_62b964ac50158c94` 的人工判断为高置信度
`marginal`，且没有授予 internal stable quality：

- event clarity：通过；
- causal coherence：通过；
- comfort：通过；
- repetition suitability：通过；
- production usability：失败；
- dry-tactile theme cohesion：失败。

人工原始反馈是：“声音质量很闷，像是闷在一处，无法听到完整的声音，我似乎在隔着什么东西在听这个音效”。
原始 `human-response.json` SHA-256 为
`9efe017299128bf22e42f22d80fcfb17677355f101854779d0f74e2ba0cf35d4`。

## 已经解决的问题

Batch 60 只剩一次通用 click、听不出 press/travel/detent/seat 的问题没有再次出现。用户确认本轮
事件含义与因果顺序成立，因此“单一连续 over-center 状态 + 可听的 control_press / detent_engage
阶段”可以保留为正确事件架构，不再回退到增加独立撞击层或随机噪声层。

## 新暴露的机器门禁缺口

对同一试听包的 PCM 重算显示：

| 指标 | 已通过的 `item_docked` anchor | Batch 62 candidate |
| --- | ---: | ---: |
| spectral centroid | 约 280 Hz | 约 31 Hz |
| 300 Hz high-pass 能量占比 | 286 milli | 21 milli |
| crest factor | 20.13 dB | 9.98 dB |

候选 99% 以上能量集中在 300 Hz 以下。当前 modal renderer 输出的是谐振器位移；慢变接触力在二阶系统中形成巨大的低频/近直流位移，随后整体峰值归一化又放大了该慢变分量，压没了原本声明的中高频材质模态。这与人工听到的“隔着东西、发闷”完全一致。

这不是音高、响度或 EQ 微调问题，而是声学辐射变量选错：真实表面向空气辐射更接近速度/加速度响应，不能把低频位移直接当成输出波形。

## 停止与修复决定

- 本轮不进入 production registry，也不生成 promotion proposal；
- 不要求用户立刻重复试听同一问题；
- 保留 Batch 62 exact renderer、score、WAV 与人工响应，作为永久的“因果通过但辐射失败”回归样本；
- 下一步先在机器门禁中增加 exact renderer/event 的 high-pass 能量与 crest 下限；
- 新实现必须改用有物理意义的辐射输出并在离线测试中同时通过因果阶段与辐射门禁；
- 只有离线修复形成明显、可测量的架构变化后，才允许一次新的有界代表性试听。

