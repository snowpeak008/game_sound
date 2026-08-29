# Batch 64 — clean-digital 凭据授权拓扑修复计划

## 目标与停止边界

本批只修复 `clean_digital / credential_verified`。Batch 54 候选被高置信度判为 `marginal`，原因不是音高不对，而是“短高位标记 → 较低稳定尾部”的两段内容与 accepted `data_sync_completed` 锚点相同，只做了音调和强调变化。

本批禁止调整旧候选的 carrier、响度、间隔、EQ 或尾音后再次提交。只允许一套新的连续相位锁定架构；若机器门禁失败，不生成试听页；若人工仍听成锚点变体或陌生电子效果，则停止该事件并返回词汇研究。

## 冻结事件 brief

- event：`credential_verified`；
- trigger：本地凭据或授权令牌校验成功；
- user-visible outcome：凭据被接受，受保护操作现在可以继续；
- prominence：中低、信息性、非庆祝；
- repetition：偶发；
- 文件时长：约 500 ms；有效动作目标约 330–420 ms；
- 因果阶段：`credential_alignment → authorization_lock`；
- 成功标准：先听到一段短促但连续的数字身份校准，随后同一信号收敛并锁定；没有第二个独立提示音，结束明确；
- 禁止误读：数据仍在传输、扫描、激光、魔法、警报、游戏拾取、旋律成功铃、上升音阶。

## 新架构

候选使用一个 `credential_phase_lock_state`，而不是两个独立 FM note：

1. `credential_alignment`：恒定主载波上的低指数非整数边带处于轻微相位偏差，形成一次短校准状态；
2. `authorization_lock`：同一 oscillator state 连续降低相位误差与边带复杂度，能量转入居中、稳定、快速衰减的授权锁定状态。

两个阶段共享一个 renderer helper 和 state model，transition 必须为 `continuous_transfer`。主载波不做扫频，不使用噪声，不叠加独立 closure hit。相对 accepted anchor，冻结的真实变化维度为：

- `phase_topology`：`separated_mark_then_settle` → `continuous_state_transition`；
- `energy_transfer`：独立重激励 → 连续转移；
- `material_motion`：两次 note-like action → 同一相位状态从偏差到锁定。

## 机器门禁

- exact event score、renderer source SHA-256 和 causal-audibility registry 三方绑定；
- 48 kHz stereo PCM24，确定性 byte-stable；
- 两个 phase 均有足够能量、有效时长、相对峰值，transition 对比不塌陷也不形成第二个孤立 hit；
- 实际 onset 不得重现 accepted anchor 的两次独立起音结构；
- Rust `passed=true`、`review_pack_allowed=true`、`causal_phase_legibility_passed=true` 后才允许构造单候选试听包；
- 机器只证明拓扑兑现，不批准语义、舒适度、主题一致或 production。

## 人工问题

人工只判断：是否听成“校准后稳定锁定”的一个连续授权事件；是否明显区别于 `data_sync_completed`；是否仍像扫描、技能、成功铃或只是音调变化；是否舒适、适合偶发重复并达到 `solid` 以上。一次提交后立即分析，不自动追加 seed 或参数变体。
