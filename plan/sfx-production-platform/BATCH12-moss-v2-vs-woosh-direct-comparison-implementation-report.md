# SFX Production Platform Batch 12 — MOSS v2 与 Woosh-DFlow 有界直接比较实施报告

- 状态：MOSS 生成、固定 6 组匿名 A/B 与结果分析全部完成
- 日期：2026-08-16
- 资格：`qualification_granted=false`

## 本轮边界

本轮复用 Batch 11 的 12 个需求、英文 Prompt、seed、5 秒时长和 mastering profile，使用 MOSS-SoundEffect v2.0 重新生成一次。没有根据结果改 Prompt、补 seed 或删除技术失败样本。

人工预算不是再听 12 条，而是按计划固定抽取 ordinals `1,3,5,7,9,11`，构成 6 组 provider-blind A/B。A/B 位置只由场景 ID 的冻结哈希排序产生，并强制保持 3/3 位置平衡；映射不读取音频、技术结果或历史人工评分。

## 执行结果

- model revision：`e35df4d82fbe87fcd5d14e5d100e349c0c3c076d`
- source revision：`58b20a0d5fcc6766658d50967a90a9d890009a46`
- 生成：12/12 `generated`
- runtime failure：0/12
- 技术 QA：10/12 pass
- 技术失败：ordinal 6、7，原因均为 `sub_bass_ratio`
- 平均生成耗时：20.234 秒/条（包含首条加载影响）
- peak allocated VRAM：约 3.73 GiB
- peak reserved VRAM：约 3.79 GiB

成功证据位于：

- `outputs/sfx-batch12/moss-v2-direct-comparison-v1-retry1/generation-manifest.json`
- `outputs/sfx-batch12/moss-v2-direct-comparison-v1-retry1/run-state.json`

## Windows eager 运行边界修复

第一次执行在正式 runner 内触发 `TritonMissing`。根因不是权重或 CUDA 缺失，而是 Windows 所需的 `TORCHDYNAMO_DISABLE=1` 过去只由外层 watcher 脚本注入，直接运行 runner 时没有闭合。

修复后，`run_moss_v2_qualification.py` 在导入 torch/MOSS 前自行冻结：

- `TORCHDYNAMO_DISABLE=1`
- `HF_HUB_OFFLINE=1`
- `TRANSFORMERS_OFFLINE=1`
- `HF_HUB_DISABLE_TELEMETRY=1`

首次失败目录 `outputs/sfx-batch12/moss-v2-direct-comparison-v1` 保留为诊断证据，没有覆盖或伪装成成功运行。干净重试写入独立的 `-retry1` 目录。

## 匿名人工包

- 公开页面：`outputs/sfx-batch12/provider-blind-direct-comparison-review-v1/review.html`
- 本地评审地址：`http://127.0.0.1:8766/`
- 持久响应：`outputs/sfx-batch12/provider-blind-direct-comparison-review-v1/human-response.json`
- 公开样本：6 pairs / 12 audio
- 选择规则：每个大组 canonical ordinal 1、3
- 页面不包含 provider、model、seed、源路径、技术分数或历史评分
- private mapping：`outputs/sfx-batch12/moss-v2-vs-woosh-private-mapping-v1.json`
- ordinal 7 的 MOSS 技术失败样本仍按冻结选择进入盲评，没有结果后筛样

每组只要求记录 A/B 各自的语义、结构、舒适度、生产可用性，以及总体偏好。页面通过项目本地服务提交并严格校验响应，成功后原子写入上述项目路径，不再使用浏览器下载。完成 6 组后直接形成模型比较结论，不追加 pair 或 seed。

## 验证

- Batch 12 focused Python tests：6 passed
- MOSS 12-trial retry：12/12 runtime complete
- review audio：12/12 从已哈希绑定的 mastered artifact 复制并重验
- A/B 位置：MOSS 3×A / 3×B
- 公开 HTML/manifest：无 MOSS/Woosh 身份字符串

人工响应已完成并解除匿名映射：MOSS 0/6 生产可用，Woosh 3/6 生产可用；Woosh 总体偏好 3 胜，MOSS 0 胜，另 3 组均不可用。最终分析见 `BATCH12-moss-v2-vs-woosh-direct-comparison-analysis-report.md`。本轮不授予 production qualification。
