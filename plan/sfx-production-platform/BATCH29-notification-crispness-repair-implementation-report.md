# Batch 29 — 普通通知干脆度单事件修复实施报告

## 0. 结论

状态：`completed_candidate_passed_gain_balance_required`。候选通过全部自动门槛和人工最低门槛；当前 `qualification_granted=false`，还需完成用户明确要求的确定性响度均衡与正式路径集成。

## 1. 根因纠正

旧版文件长 800 ms，但 95% 能量在约 175 ms 已结束，因此“不够干脆”不是简单长尾。修复针对：

- 起音延迟约 75 ms；
- 较慢的单次上行包络；
- 过长的空容器。

未采用机械裁尾或高频增强。

## 2. 固定 A/B

- A：Batch 28 notification，SHA-256 `b74784058fa64a6f63e91342e068460075efc9c46cc1498bc2e7d204be01095b`；
- B：`notification-crisp-dsp-v1`，SHA-256 `7d9fb7cab0038c4bd246636adea028393e5c1c2ed90fc6d417ff5d6869250d4b`；
- 两次独立生成的 index 与 A/B WAV 均逐字节一致；
- 模型、CUDA、Python renderer、外部素材均未使用。

## 3. 自动对比

| 指标 | A | B | 结果 |
|---|---:|---:|---|
| 总时长 | 800 ms | 280 ms | 缩短 |
| 起音 | 75.00 ms | 14.25 ms | 提前 60.75 ms |
| 95% 能量结束 | 174.81 ms | 61.19 ms | 提前 113.63 ms |
| 频谱重心 | 791.20 Hz | 661.59 Hz | 未变亮、未变刺耳 |
| 峰值 | -8.00 dBFS | -9.50 dBFS | 未变响 |
| 有效 RMS | -18.63 dBFS | -21.17 dBFS | 合格 |
| 触点数 | 1 | 1 | 语法保持 |
| 削波 | 0 | 0 | PASS |

## 4. 验证

- Batch 29 Python：2 passed；
- Rust example check：PASS；
- cargo fmt：PASS；
- git diff check：PASS。

人工只需判断 B 是否仍是一次普通通知，同时比 A 更即时、干脆，且不更尖锐。失败则本批结束，不追加版本。

## 5. 人工结果

- A：语义/结构/可用通过，舒适度 2；
- B：语义/结构/可用通过，舒适度 3；
- 用户明确描述 B“干脆利落”，但认为音量偏小、容易被忽略，放大后可成为正常音效；
- 成对选择 `both` 与 A 舒适度 2 的严格失败冲突，不用于恢复 A；
- B 被接受为修复锚点，只允许作纯增益均衡，不再改变包络、频谱、语义或结构。
