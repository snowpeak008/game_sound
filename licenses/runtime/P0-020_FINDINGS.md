# P0-020 ACE-Step BGM 候选结论

## 结论

P0-020 BGM 在本机 `RTX 3060 Ti 8GB / 16GB RAM` 上以 **`acestep-v15-sft` 高质量档、30 steps、`quantization=None`、`thinking=false`、不加载 LM、GPU VAE** 的离线配置生成 60 秒、48 kHz stereo PCM24 BGM。2026-07-31 用户盲听接受三首：`warm-piano-strings`、`bright-acoustic-adventure`、`epic-cinematic`。

因此，P0-020 层面的 BGM 生成判定为**技术通过（green-at-P0-020）**，采纳配置固化为 BGM 首选 preset。这不是最终 public provider green：仍需 P0-027 综合 provider decision、P0-029 Phase 0 审查，以及人工听审/法务确认。若后续质量、权利或稳定性审查失败，BGM provider 必须保持 blocked/yellow，而不能仅凭本次生成成功进入发布 registry。

## 2026-07-31 v4 最终采纳（sft 无 thinking）

三首采纳候选使用完全一致的运行配置：

- `dit_config_path = acestep-v15-sft`（非 turbo 蒸馏档）。
- `inference_steps = 30`。
- `quantization = None`。
- `thinking = false`。
- `lm_loaded = false`。
- `vae_device = gpu`。
- `offload_dit_to_cpu = false`。
- 峰值 CUDA reserved 约 `7,279,214,592` bytes（约 6.78 GiB，可在 8GB 显卡内运行）。
- 输出为 60 秒、48 kHz stereo PCM24，三首 source QA 均为 true。

| 变体 | Accepted 目录 | Seed | Gen 秒 | RTF | Master RMS dBFS | Peak dBFS |
|---|---|---:|---:|---:|---:|---:|
| `warm-piano-strings` | `.project-evidence/tests/P0-020/variants-v4/warm-piano-strings/final-sft-nothinking/` | 20260731 | 22.360 | 0.373 | -19.472 | -3.000 |
| `bright-acoustic-adventure` | `.project-evidence/tests/P0-020/variants-v4/bright-acoustic-adventure/final-sft-nothinking/` | 20260732 | 17.557 | 0.293 | -21.977 | -3.000 |
| `epic-cinematic` | `.project-evidence/tests/P0-020/variants-v4/epic-cinematic/no-thinking-gpuvae/` | 20260733 | 17.220 | 0.287 | -21.140 | -5.682 |

三首的 caption、BPM 与 key 来源见 `.project-evidence/tests/P0-020/variants-v4/orchestral-inputs.json` 的 `items[]`；该文件顶层 `generation_defaults` 是旧 v3 配置，不是本轮采纳配置。

反直觉结论是：治本的是从 turbo 切换到 sft 渲染档，并**关闭** LM/thinking，而不是开启 LM。v3 开启 LM/thinking 后反而出现更明显的重复和机械感，RTF 约 3.1；int8 量化拖慢，CPU VAE 是性能黑洞。`sft + 无 thinking + GPU VAE + quantization=None` 是本机 8GB 显卡上的最优可行解。

sft 档 provenance 记录在 `.project-evidence/tests/P0-020/variants-v4/sft-download.log`：2026-07-31 经授权从 ModelScope `ACE-Step/acestep-v15-sft` 拉取。ACE-Step 1.5 的 MIT 商用许可沿用 `licenses/runtime/acestep-p0-020-runtime.v1.json` 记录。详细迭代证据见 `.project-evidence/tests/P0-020/variants-v4/final-summary.md` 与 `.project-evidence/tests/P0-020/variants-v4/findings-v4.md`。

## Loop handle 候选

本轮生成了 normalized intro/loop/outro 派生产物：

- `intro.wav`：0-8 秒。
- `loop-with-handles.wav`：6-54 秒，包含 loop core 前后各 2 秒 handle。
- `loop-crossfade.wav`：从 8-52 秒核心段生成，2 秒交叉淡化，渲染后 42 秒。
- `outro.wav`：52-60 秒。

自动 QA 位于 `.project-evidence/tests/P0-020/audio-qa-normalized.json`。`loop-crossfade.wav` 可连续解码 10 次，边界最大单样本差约 -86.15 dBFS；seam window RMS delta 约 -20.63 dBFS。该指标只能证明工程层面的 loop candidate 和解码稳定性，不能替代人工听审或音乐性判断。

## 人工听审反馈

2026-07-14 用户听审了首个 normalized BGM 技术候选，结论是：音乐有清晰节奏感，但乐器声音组合不够清晰、不够好，整体声音不好听。该反馈说明当前样例只证明 rhythm/structure 有可用信号，不满足 BGM 音色质量或配器质量要求。

因此，首个样例不能标记为质量通过，也不能作为 BGM provider green 的代表样例。下一轮 P0-020 变体应重点控制配器密度和音色：

- 使用更少、更明确的乐器层。
- 避免 dense pads、失真、糊成一团的宽频纹理和过长混响。
- 优先测试清晰 pluck / bell / piano / light percussion / simple bass 的组合。
- 每个变体仍需保留 60 秒、48 kHz、normalized master、loop candidate 和 QA。

## 2026-07-14 变体批次

> [SUPERSEDED 2026-07-31] 本段为 v1/v2 turbo 阶段历史。clear-piano-pizzicato 方向已被 v4 sft 采纳配置取代，不再作为推荐方向。

根据上述反馈，本轮新增 3 个更清晰配器方向的 60 秒变体，全部使用 `vae_device=gpu`、8 inference steps、48 kHz stereo，并生成 -3 dB normalized 24-bit master、crossfade loop 和 QA。汇总文件位于 `.project-evidence/tests/P0-020/variant-summary.json`。

| 变体 | Seed | 方向 | Normalized master | Loop candidate | 自动 QA |
|---|---:|---|---|---|---|
| `clear-pluck-marimba` | 20260714 | marimba/pluck/simple bass/light drums | `.project-evidence/tests/P0-020/variants/clear-pluck-marimba/postprocess/normalized-24bit.wav` | `.project-evidence/tests/P0-020/variants/clear-pluck-marimba/loop-assets/loop-crossfade.wav` | peak -3 dBFS；10x loop decode OK；boundary delta -51.28 dBFS |
| `clear-bell-synth` | 20260715 | bell synth/short pluck/minimal electronic drums | `.project-evidence/tests/P0-020/variants/clear-bell-synth/postprocess/normalized-24bit.wav` | `.project-evidence/tests/P0-020/variants/clear-bell-synth/loop-assets/loop-crossfade.wav` | peak -3 dBFS；10x loop decode OK；boundary delta -62.93 dBFS |
| `clear-piano-pizzicato` | 20260716 | staccato piano/pizzicato/upright bass/hand percussion | `.project-evidence/tests/P0-020/variants/clear-piano-pizzicato/postprocess/normalized-24bit.wav` | `.project-evidence/tests/P0-020/variants/clear-piano-pizzicato/loop-assets/loop-crossfade.wav` | peak -3 dBFS；10x loop decode OK；boundary delta -62.99 dBFS |

这些变体目前只通过工程 QA，尚未人工听审。下一步需要用户按音色清晰度、好听程度、节奏可用性和 loop 听感给出排序或淘汰意见。

2026-07-14 第二轮用户听审结论：

- `clear-piano-pizzicato` 是本批相对最好，属于“可优化”的方向。
- `clear-bell-synth` 比首个失败样例略好，但改善有限。
- `clear-pluck-marimba` 基本接近上一轮失败体验，不是有效方向。

> [SUPERSEDED 2026-07-31] 本段为 v1/v2 turbo 阶段历史。clear-piano-pizzicato 方向已被 v4 sft 采纳配置取代，不再作为推荐方向。

流程决策：P0-020 当前不进入开放式音乐打磨。Phase 0 的目标是判断 provider 风险，不是把一首音乐优化到可发布。ACE-Step BGM 可记录为“技术可行、已有一个较优方向，但质量仍为 yellow”；后续应继续 Phase 0 其他任务。若之后要做 BGM provider green，再围绕 `clear-piano-pizzicato` 方向补受控样例、人工评分和更多时长/元数据覆盖。

## 许可与产品边界

本轮核对到 ACE-Step 1.5 官方 Hugging Face model card 标记 `MIT`，并声明 generated music 可用于商业用途；GitHub 仓库 LICENSE 也是 MIT。对应记录见 `licenses/runtime/acestep-p0-020-runtime.v1.json`，官方来源为：

- `https://huggingface.co/ACE-Step/Ace-Step1.5`
- `https://github.com/ace-step/ACE-Step-1.5/blob/main/LICENSE`

这使 ACE-Step BGM 在 P0-020 层面可以作为技术候选继续推进，但还不是最终 public provider green。仍需 P0-027 综合 provider decision、P0-029 Phase 0 审查，以及人工听审/法务确认。若后续质量、权利或稳定性审查失败，BGM provider 必须保持 blocked/yellow，而不能仅凭本次生成成功进入发布 registry。

## 已知限制

- CPU VAE decode 可成功但极慢：5 秒/1 step 诊断耗时约 697 秒；正式配置必须使用 GPU VAE decode。
- torchao INT8 路径仍因 `torch 2.7.1+cu128` 与 `torchao 0.16.0` C++ 扩展不兼容而不可作为本轮依赖。
- 本轮只覆盖一个固定 prompt/seed 的 60 秒 BGM 样例；完整 Phase 0 BGM 仍需要更多 15/30/120 秒、BPM/key/time signature、loop 主观质量与重复稳定性样例。
- v3（turbo + 1.7B LM CPU offload + thinking）与 sft + int8/CPU VAE 组合在本卡不可用：单首耗时超过 30 分钟，或结果重复、机械；详情记录在 `.project-evidence/tests/P0-020/variants-v4/findings-v4.md`。当前采纳配置规避了这两条性能与质量黑洞。
