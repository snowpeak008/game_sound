# P0-013 候选许可审计结论

> 本文件是工程准入记录，不构成法律意见。正式对外发布仍需按发布时版本、发行地域和实际商业主体复核条款。

## 结论

截至 2026-07-11，审计器记录了 8 个候选，代码、权重、音色、依赖和输出五栏均已给出明确的 `approved`、`blocked`、`rejected` 或 `not_applicable` 结论，没有待解释状态。此次工作只读取公开元数据和许可文件，模型字节下载量为 0。

| 候选 | 能力 | 当前决定 | 主要理由 |
|---|---|---|---|
| llama.cpp `b9963` | Planner runtime | blocked | MIT 代码通过；Windows 构建、后端、第三方通知和 2026 安全公告留给 P0-014 |
| Qwen3-4B-GGUF Q4_K_M | Planner model | blocked | 官方 Apache-2.0 且不 gated；需 P0-014/015 完成运行时闭合和结构化输出验证 |
| Kokoro v1.0 | 英文 TTS | blocked | 代码/权重 Apache-2.0；必须排除 eSpeak GPL fallback，并在 P0-016/MG-003 完成音色审计与盲听 |
| Kokoro v1.1-zh | 中文 TTS | blocked | 模型卡声明中文数据获宽松授权；仍需逐音色来源、依赖和身份风险证据 |
| ACE-Step 1.5 | BGM | blocked | 官方代码与权重均为 MIT；完整 Python/CUDA 依赖、输出风险和 8 GB VRAM 实测留给 P0-020 |
| 内部 DSP + FFmpeg | SFX | approved_for_spike | 无模型/音色权利面；FFmpeg LGPL shared 构建已在 P0-008 审计 |
| Stable Audio Open 1.0 | SFX 备选 | blocked | gated；商业条件受 Community/Enterprise 条款与营收边界影响，MG-002 前不得下载 |
| eSpeak NG | 英文 fallback | rejected | GPL-3.0-or-later 与已批准的专有发行依赖政策冲突；固定使用 `fallback=None` |

## 版本与来源快照

- llama.cpp：GitHub API 在审计时返回最新 release `b9963`、revision `3e706dd55f56f59126c053c3db9cfc219a0a7074`；[MIT LICENSE](https://github.com/ggml-org/llama.cpp/blob/master/LICENSE)。
- Qwen3-4B-GGUF：官方 Hugging Face revision `bc640142c66e1fdd12af0bd68f40445458f3869b`；[模型页与 Apache-2.0 声明](https://huggingface.co/Qwen/Qwen3-4B-GGUF)。
- Kokoro 英文：revision `f3ff3571791e39611d31c381e3a41a3af07b4987`；[模型页](https://huggingface.co/hexgrad/Kokoro-82M)、[音色说明](https://huggingface.co/hexgrad/Kokoro-82M/blob/main/VOICES.md)。
- Kokoro 中文：revision `01e7505bd6a7a2ac4975463114c3a7650a9f7218`；[模型卡、完整 SHA 与数据来源声明](https://huggingface.co/hexgrad/Kokoro-82M-v1.1-zh)。
- Misaki：[Apache-2.0 G2P 仓库及 `fallback=None` 示例](https://github.com/hexgrad/misaki)。
- ACE-Step 1.5：模型 revision `19671f406d603126926c1b7e2adc169acbcade22`；代码 release `v0.1.8`；[MIT 代码许可](https://github.com/ace-step/ACE-Step-1.5/blob/main/LICENSE)与[官方模型页](https://huggingface.co/ACE-Step/Ace-Step1.5)。
- Stable Audio Open 1.0：revision `f21265c1e2710b3bd2386596943f0007f55f802e`，Hugging Face API 返回 `gated=auto`；[模型卡](https://huggingface.co/stabilityai/stable-audio-open-1.0)与[Community License 商业边界说明](https://stability.ai/news-updates/license-update)。
- eSpeak NG：[项目许可说明为 GPL-3.0-or-later](https://github.com/espeak-ng/espeak-ng)。

## 约束

- `approved_for_spike` 只允许技术验证，不等于发布批准。
- `blocked` 候选不会进入 ready registry；必须由 `next_task` 消除所有 blocker。
- Stable Audio 的条款接受只能由用户完成 MG-002，自动执行器不会点击、接受或下载 gated 权重。
- 生成音频即使没有模型许可附加限制，仍必须经过相似性、文本、表演者身份、第三方素材和项目权利检查。
