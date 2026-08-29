# SFX Production Platform Batch 11 — Woosh-DFlow 基础能力验收实施报告

- 状态：Human review complete；部分通过，仅持续声景进入后续稳定性验证
- 日期：2026-08-16
- 结论边界：runtime 已闭合；音质、类别稳定性、生产资格和商业资格均尚未授予

## 1. 冻结输入

- 计划：`outputs/sfx-batch11/woosh-dflow-basic-acceptance-plan-v1.json`
- 文件 SHA-256：`c662885f66421da670fbb7faa825aad4aabf09f3b4d8c9619f0f99e442b0555f`
- payload SHA-256：`ce46244a75c2fd440d83a75e34400b7c43e015a803601a52a9258a7fcd5a8c17`
- 分母：魔法/科幻/技能 4 + UI/电子/警报 4 + 持续声景 4 = 12
- 固定参数：5 秒、501 latent frames、4 steps、CFG 4.5、renoise `[0, 0.5, 0.5, 0.3]`
- 规则：每场景一个预先冻结 seed，不追加、不删失败、不按结果改 Prompt

## 2. 官方运行时与权重

- 官方来源：`SonyResearch/Woosh` release `v1.0.0`
- source revision：`f6ff658efc6d63dee9959964cd75c63415910a19`
- 独立 runtime：Python 3.13.13、PyTorch `2.8.0+cu128`、Transformers `4.57.3`
- CUDA：12.8；目标 GPU：RTX 3060 Ti 8 GiB
- RoBERTa：仅缓存官方 `roberta-large` config/tokenizer；生成所用文本 encoder 参数来自 `TextConditionerA` 官方权重
- 下载压缩包 SHA-256：
  - `Woosh-AE.zip`：`d6f77e3792ee43c21da580f39d6576e0da3e4b46b949223259adf36036c1f9af`
  - `TextConditionerA.zip`：`68a777b9ac28aa5daf6017b21af9a3659de75074ea14dac65f5231a42c375193`
  - `Woosh-DFlow.zip`：`26cfe732500e3952c58aaaf433d29d75b46d42afe5e52f49430d6093eabfdb04`
- 生成 manifest 已逐项冻结三组 config/`weights.safetensors` 的 bytes 与 SHA-256。
- 权重许可：CC BY-NC；仅用于本次非商业源码研究，不能据此进入商业产品或公开发布 ModelPack。

## 3. 8 GiB 推理闭包

Runner 使用分阶段迁移，而不是同时把文本 encoder、DiT 和 AE 全部放进 GPU：

1. CPU 上完成 Prompt conditioning；
2. 仅将 DFlow DiT 和 conditioning 移入 GPU，执行四步 denoise；
3. latent 移回 CPU 并释放 DiT；
4. 仅将 Woosh-AE 移入 GPU解码；
5. 输出移回 CPU，执行既有分类 mastering 与 PCM24 审计。

真实结果：

- 12/12 terminal；
- 12/12 generated；
- 12/12 technical QA passed；
- runtime failure 0；
- 单条生成约 2.27–4.37 秒；
- 峰值 CUDA reserved 约 1430 MiB；
- 12 条均为 48 kHz、stereo、PCM24、240000 frames。

因此 Woosh-DFlow 的 Python/CUDA/权重/离线 tokenizer/8 GiB 推理链已经闭合，不再属于“环境未完成”。该结论只描述技术运行，不评价声音好坏。

## 4. 生成与人工审核资产

- 生成目录：`outputs/sfx-batch11/woosh-dflow-basic-acceptance-v1/`
- generation manifest SHA-256：`6ee17e03241366268ae6afd8eb2eb74d052d9bfda0e2ab26d76b28c10955444c`
- manifest payload SHA-256：`74af068df25d346c58ea3dfc0a2bcbe54f54bf193ed943b8c41e87107a2be228`
- 审核目录：`outputs/sfx-batch11/woosh-dflow-basic-acceptance-review-v1/`
- review manifest SHA-256：`a4d57b2dc3546d769b7074e488f6b174e38f14d2b579d8e5319815a035f89d19`
- review page SHA-256：`faf6fec36e5b2f5ce10d2280801f3bf2531b0869d0cbc079d80656e7b7a33e40`
- 审核项：固定全部 12 条，没有自动挑选或隐藏失败。

审核标签为：`semantic_identity`、`event_structure`、`unwanted_content`、`timbre_comfort`、`production_usable`。审核完成后再按组汇总；当前 `qualification_granted=false`。

## 5. 验证

- Batch 11 Python focused tests：3 passed；
- Plan payload/hash tamper 与 seed-extension mutation 会被 runner 拒绝；
- 审核包严格要求 12/12 均为 generated，runtime failure 不会被包装成人工候选；
- 审核页面确认包含 12 个 canonical section 和不追加样本声明。

## 6. 下一步

用户已一次性完成全部 12 条基础验收，严格分析结果为：

- 魔法/科幻/技能 2/4 可用：未达到 advance 门槛，当前 round 不追加 seed；
- UI/电子/警报 1/4 可用：`do_not_advance`，继续 deterministic DSP；
- 持续声景 3/4 可用：仅该组进入 2 场景 × 3 seed 稳定性 pilot；
- 总计 6/12 生产可用，语义 9/12、结构 8/12、平均舒适度 3.50/5；
- 详细证据见 `BATCH11-woosh-dflow-basic-capability-acceptance-analysis-report.md`。
