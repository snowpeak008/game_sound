# P0-020 BGM 质量调优 v2 — Codex 执行 Plan

> Leader: Claude（只规划/验收） · Worker: Codex（执行） · 日期: 2026-07-31
> 本 plan 只做**免下载**的质量迭代与证据整理。**不下 green/yellow/red 结论、不 commit、不联网。**

## 1. 背景（已由 leader 查证的事实）

- P0-020 用本地 **ACE-Step 1.5 turbo** 生成游戏 BGM，已证明是**真·GPU 推理**（加载 model.safetensors、峰值显存 ~7.2GB、GPU 利用率 89%），非硬编码。
- **v1 三首**（`variants/clear-pluck-marimba` `clear-bell-synth` `clear-piano-pizzicato`）= 8 步 + "稀疏干冷" caption。用户盲听反馈：**有节奏，但乐器少、非常规乐器、难共情**。
- 诊断根因：
  1. **8 步 turbo 速度档** → 细节/质感受限；
  2. **LM「thinking」未启用**（`lm_loaded=false`）→ 无编曲/和声规划，导致乐器稀少、组合怪异；
  3. **caption 矫枉过正**（sparse/dry/no-X 堆砌）→ 单薄难共情。
- **v2 三首**已由 leader 生成（30 步 + 常规乐器情绪化 caption），在 `variants-v2/`：
  - `warm-piano-strings`（A minor/84bpm, seed 20260731）
  - `bright-acoustic-adventure`（D major/120bpm, seed 20260732）
  - `epic-cinematic`（D minor/100bpm, seed 20260733）

## 2. 现实约束（重要）

- 离线 checkpoint 目录只有 `acestep-v15-turbo` + `vae` + `Qwen3-Embedding-0.6B`（text encoder）。
  **没有 LM(0.6B) 权重、没有 base 高质量档。** → 开 thinking / 换高质量档需补 ModelPack，**需用户授权下载，本 plan 不做**。
- **绝对离线**：只用 `offline-cache` 已有文件，禁止任何下载/联网。
- **GPU 独占串行**：RTX 3060 Ti 8GB 一次只能一个 ACE 进程。开跑任何生成前先 `nvidia-smi` 确认无 ~6GB 占用的 python。FFmpeg 后处理不占 GPU。
- 生成脚本：`tools/music/run_acestep_spike.py`（用 `offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe` 跑，`PYTHONUTF8=1`）。参数见 v2 attempt.json 复用即可。
- 证据统一放 `.project-evidence/tests/P0-020/` 下，该目录默认不提交。

## 3. 目标

把**免下载杠杆**（步数 / caption / bpm-key / seed）拉满，产出可供用户 A/B 盲听的**新旧对比包**，并量化"步数"对质量的边际贡献，为 P0-020 的 go/no-go 提供客观证据。

## 4. 任务分解

### T1 — 校验 v2 生成批次
- 确认 `variants-v2/{warm-piano-strings,bright-acoustic-adventure,epic-cinematic}` 三首各有 `<uuid>.wav` + `acestep-metrics.json`（`ok=true`, `inference_steps=30`）。
- 汇总每首 init/gen 秒、rtf、峰值显存、seed/bpm/key/caption 到一张表。

### T2 — v2 归一化 + QA（leader 已降范围：跳过 loop 产物）
> **Leader 决策 2026-07-31**：仓库无可复用脚本一次性产出 v1 的 5 件 loop/postprocess 产物（Codex 已逐一排查确认，记录在 findings-v2.md）。当前目标是让用户盲听判断**音色**；loop/intro/outro 属音色获认可后的工程化步骤，过早做是浪费。故 T2 降范围。
- 把 v2 三首各归一化为 `postprocess/normalized-24bit.wav`（48kHz 立体声 PCM24，峰值 −3 dBFS，与 v1 master 对齐）。**授权直接用本地 FFmpeg**（离线、确定性），或复用 `run-vocal-quality-pack.mjs` 的 normalize helper，二选一，报告用了哪个。
- 用 `tools/music/analyze_bgm_candidate.py` 对每首 source 产 `audio-qa.json`（source-only，不传 loop wav）；assertions（48kHz / 时长≥60s / 峰值未削顶）须 true。
- **跳过** intro / loop-crossfade / outro / loop-with-handles —— 留待音色被用户认可后另开任务。

### T3 — 步数消融（隔离"步数"的贡献）
- 取 v2 里 leader 指定的方向 `warm-piano-strings` 的**完全相同 caption + seed（20260731）+ bpm/key**，额外跑 `steps=8` 与 `steps=50` 两版，与已有 `steps=30` 组成三点对比。
- 目的：量化步数对质量/耗时的边际收益，判断 30 是否甜点、8 步是否确实是 v1 差的元凶之一。
- 只需原始 wav + metrics（不必全套后处理），放 `variants-v2/_ablation-steps/steps-08/` 和 `steps-50/`。
- **GPU 串行**：一个跑完再跑下一个。

### T4 — 盲听对比包 + 客观汇总
- 生成 `variants-v2/blind-listening-pack.json`：列出 v1 三首 + v2 三首（+消融三点）的 `normalized-24bit`（消融用原始 wav）路径、caption、seed、步数、bpm/key、关键 QA 指标，配好 A/B 配对。
- 生成 `variants-v2/v2-vs-v1-summary.md`：**只列客观指标对比表**（步数、gen 秒、rtf、RMS、seam delta 等），**不写主观好坏结论**。

### T5 — findings 草稿（只记事实，不判定）
- 写 `variants-v2/findings-v2.md`：做了什么、参数、产物路径、指标、已知约束（缺 LM/缺 base 档），并列出**留给用户盲听 + leader 决定**的问题：v2 是否显著优于 v1？能否判 green？还是必须补 LM 模型？
- **禁止**写 green/yellow/red、禁止 commit。

## 5. 验收标准

- v2 三首全套后处理 + QA 齐全，assertions 全 true。
- 消融三点（8/30/50 步）metrics 齐全。
- `blind-listening-pack.json` + `v2-vs-v1-summary.md` + `findings-v2.md` 产出。
- 全程无联网、无新增下载、无 commit；GPU 无 OOM，所有 python 进程正常退出。

## 6. 遇到偏差

plan 与代码现状不符（如找不到复用脚本、参数不兼容、显存 OOM）→ **停下记录到 findings-v2.md，不擅自改 plan、不联网找替代**，等 leader 决定。
