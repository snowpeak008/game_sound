# SFX Production Platform Batch 8 实施报告

- 状态：In progress — 自动 pilot 6/6 PASS；两项 human-only 终校准 2/2 PASS；production adapter 待接入
- 日期：2026-08-16
- 范围：确定性 UI synthesis
- 当前 route：`diagnostic_only`
- 当前资格：`ui` source-development 证据已授予；尚未激活 production route

## 1. 已完成

1. 新增冻结的 `procedural-ui-renderer-v1` pilot：复用 Batch 6A 的确认/错误两个 UI scenario 与三个共享 seed，固定分母 6 条，禁止 seed extension。
2. renderer 不依赖模型、Prompt、Python 虚拟环境、CUDA 或网络；仅用标准库生成 48 kHz、stereo、PCM24 WAV。
3. seed 只产生有界的音高、时序和电平微扰，不改变“上行双音确认”与“下降双脉冲错误”结构。
4. plan exact-key/identity/seed/scenario/时长校验、原子写入、artifact hash、signal audit 与 byte-deterministic 重跑已闭合。
5. 复用冻结 Batch 6C CLAP、Audiobox、signal 与 UI structural gate 完成真实 6 条自动评分；没有修改阈值或按结果挑 seed。
6. 终校准包固定选既有有序 seed 集的中间 seed `130363`，每个 scenario 一条，共两条；选择规则不读取分数。
7. 用户完成 append-only human response，两项均为 `pass`；浏览器输出保持 `qualification_granted=false`，由严格 finalizer 重新校验 package、score、audio hash、token/order、human identity 与决定后，才生成资格证据。

## 2. 自动资格结果

| 指标 | 结果 |
|---|---:|
| 固定 trial | 6/6 |
| runtime failure | 0 |
| signal QA | 6/6 |
| CLAP semantic margin | 6/6 |
| Audiobox | 6/6 |
| UI structural gate | 6/6 |
| 自动门禁接受 | 6/6 |

- generation manifest SHA-256：`30b7c8c24b0cf098d5b5a85d646808f55ca1d4a6e2e95448c95504432cbf050b`
- qualification report SHA-256：`ecfa6ec567de754347aa935a4a69799a11d360af435e2a23c27493655bb47158`
- qualification canonical payload SHA-256：`b8ca00b0b691ac9955d79bd2876b381532e2d5f955959532c4e999432c863538`
- 最低实际 CLAP semantic margin：`0.20327675342559814`；冻结门槛为 `0.09302336931228637`。
- Audiobox PQ/CU 最低值高于 `7.2`；冻结门槛为 `3.0`。

自动 pilot 首次让 `ui` 两个 scenario × 三个 seed 全部通过。随后固定的两个代表样本人工终校准 2/2 通过。

- human response SHA-256：`6a2d0bdb67740cbeb12cc581cefe88996804f2274399aa96efb4228ce43d9826`
- final qualification evidence SHA-256：`a58ebd7a3c64dcac578868aafd90137a8e78ef02a3b92f05fa06a2dc6e06b3a2`
- final qualification canonical payload SHA-256：`c8f19df5a90d99dd73c0c51c7f25f6a15889b486f0e50e40e0dab16e3e82e533`
- `human_review_complete=true`、`human_pass_count=2`、`qualification_granted=true`。

这里的 qualification 是 source-development 证据，不等于代码已切换 route；生产入口在 adapter、执行、恢复与 full regression 闭合前继续 fail-closed。

## 3. 当前剩余门禁

1. 实施 provider-neutral production adapter，并只绑定 `ui` qualification report；其它六类不升级。
2. renderer 必须继续保持 deterministic、offline、无模型依赖，production candidate 进入既有技术 QA、blind review、mastering 和 durable ledger。
3. production 接入完成后运行 full regression 与独立 review。
4. 用户不需要在每次生成时重复本轮终校准；只有 renderer/规则/资格场景发生版本变化时，才允许启动新的有界校准批次。
