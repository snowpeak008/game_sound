# P0-020 v4 采纳配置复现重跑(供用户盲听)— Codex 执行 Plan

> Leader: Claude(规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 目的:用**与 v4 accepted 完全相同的配置重新生成三首**,给用户一份全新产出的可听版本,同时验证采纳配置可复现。
> **禁止改 plan 本身;禁止改 `.project-evidence/tests/P0-020/variants-v4/` 下已有 accepted 产物;禁止任何下载/联网。**

## 复现依据(逐首回放,别自己发挥参数)

三首 accepted 的完整成功参数各记录在其 `acestep-attempt.json` 的 `args` 里:

| 变体 | accepted attempt.json |
|---|---|
| warm-piano-strings | `.project-evidence/tests/P0-020/variants-v4/warm-piano-strings/final-sft-nothinking/acestep-attempt.json` |
| bright-acoustic-adventure | `.project-evidence/tests/P0-020/variants-v4/bright-acoustic-adventure/final-sft-nothinking/acestep-attempt.json` |
| epic-cinematic | `.project-evidence/tests/P0-020/variants-v4/epic-cinematic/no-thinking-gpuvae/acestep-attempt.json` |

关键不变量(三首一致,必须保持):`dit_config_path=acestep-v15-sft`、`inference_steps=30`、`quantization=none`、`thinking=false`(不加载 LM)、`vae_device=gpu`、`offload_dit_to_cpu=false`、`duration=60`。各首的 `seed / bpm / keyscale / caption / lyrics=[Instrumental]` 也**原样沿用**对应 attempt.json 里的值(caption 从该文件读,别改写)。

## 步骤

### T1 — 逐首复现生成(GPU 严格串行)
用 `tools/music/run_acestep_v4.py`(ACE venv:`offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe`,`PYTHONUTF8=1`)。
- 对三首,各读取其 accepted `acestep-attempt.json` 的 `args`,**逐字段原样重放**,只把 `output` 改为新目录:
  - `.project-evidence/tests/P0-020/variants-v4-rerun/warm-piano-strings/`
  - `.project-evidence/tests/P0-020/variants-v4-rerun/bright-acoustic-adventure/`
  - `.project-evidence/tests/P0-020/variants-v4-rerun/epic-cinematic/`
- 每首生成前 `nvidia-smi` 确认 GPU 空闲,串行跑,避免 OOM。
- `max_runtime_seconds` 沿用 accepted(900)。预期每首 ~17–23s 生成(不含模型加载)。

### T2 — 后处理为可听 master + QA
对每首 raw wav,复用 accepted 那套确定性 FFmpeg 后处理(`volume=-3dB, aresample=48000 → pcm_s24le`),输出 `<rerun 目录>/normalized-24bit.wav`;再用与 accepted 相同的 `audio-qa.json`(source-only)脚本产 QA(48kHz/≥60s/未削顶断言)。

### T3 — 复现核对
把 rerun 三首的 `acestep-metrics.json` 关键字段(`dit_config_path/inference_steps/quantization/thinking/lm_loaded/vae_device/seed/generation_seconds/rtf`)与对应 accepted 逐一对比,写 `.project-evidence/tests/P0-020/variants-v4-rerun/rerun-vs-accepted.md`:
- 配置字段应**完全一致**;
- 若确定性成立,rerun raw wav 应与 accepted **逐样本一致或极接近**(报告二者 md5 是否相同,或 boundary/RMS 差值);若不一致,如实记录(说明该 pipeline 非严格确定性,这本身是有用信息)。

## 收尾
- 生成完成后**不要** open_folder(leader 来开给用户);把三首 rerun `normalized-24bit.wav` 路径 + T3 复现结论 report 给 leader。
- 用 `update_task_binding(id=ea2432f1-2365-48c2-83a2-2bafb7add322)` + `report_to_leader(workerId=ea2432f1-2365-48c2-83a2-2bafb7add322)` 汇报:三首 metrics(步数/耗时/RTF/显存)、master 路径、与 accepted 的一致性结论、有无 OOM。
- 遇到 OOM 或单首 >5min 无完成,**立即停下** report 给 leader,别反复重试烧 GPU。
