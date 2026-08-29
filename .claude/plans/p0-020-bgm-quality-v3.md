# P0-020 BGM 质量调优 v3 — 补 1.7B LM + 启用 thinking（Codex 执行 Plan）

> Leader: Claude（只规划/验收） · Worker: Codex（执行） · 日期: 2026-07-31
> 本 plan **仅授权一次联网下载**（1.7B LM 权重），除此之外**绝对离线**。
> **不下 green/yellow/red 结论、不 commit。**

## 1. 背景（leader 已查证的事实 + 用户裁定）

- v2 三首（30 步、`lm_loaded=false`、无 thinking）用户盲听：**"好一点，但仍然混乱"**。
- Leader 据此定调：**turbo + 无 LM 是质量天花板**，混乱根因是缺 LM「thinking」→ 无编曲/和声规划。
- **用户已授权下载 LM 模型**，档位选定 **`acestep-5Hz-lm-1.7B`**（ACE 官方默认质量档，`DEFAULT_LM_MODEL`）。
- 本轮目标：补 1.7B LM → 开 `--thinking` → 用**与 v2 完全相同的 caption/seed/bpm/key** 重生成三首，隔离「LM thinking」单变量对质量的贡献，供用户盲听 v3(thinking-on) vs v2(thinking-off)。

## 2. 关键避坑（leader 已读代码验证，务必遵守）

1. **不要用 `ensure_lm_model("acestep-5Hz-lm-1.7B")`** —— 1.7B 不在 `SUBMODEL_REGISTRY`（只有 0.6B/4B），该函数会返回 `Unknown LM model` 失败。
2. **不要用 `download_main_model` / `ensure_main_model`** —— 会重下整个主 repo，覆盖已有 turbo/vae/text-encoder。
3. **正确下载方式**：1.7B 是主 repo `ACE-Step/Ace-Step1.5` 的子目录，用 modelscope 局部拉取：
   ```python
   from modelscope import snapshot_download
   snapshot_download(
       model_id="ACE-Step/Ace-Step1.5",        # 若该 id 在 ModelScope 不存在，先搜实际 id 再下
       local_dir=r"D:\WorkWork\Assist\music_and_sound\offline-cache\models\ACE-Step1.5\19671f406d603126926c1b7e2adc169acbcade22",
       allow_patterns=["acestep-5Hz-lm-1.7B/*"],
   )
   ```
   落位到 checkpoint 根，与 `acestep-v15-turbo/`、`vae/` 平级，**不碰已有文件**。
4. **HuggingFace 不可达**（实测 000），**只能走 ModelScope**（实测 200）。venv `modelscope 1.34.0` 支持 `allow_patterns`+`local_dir`。
5. **8GB 显存必须 offload**：turbo DiT 峰值 ~7.2GB + 1.7B LM 同卡会 OOM → 生成时加 `--lm-offload-to-cpu`；GPU 严格串行，跑前先 `nvidia-smi` 确认无 ~6GB python 占用。

## 3. 环境（leader 已验证）

- checkpoint 根：`offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/`
- 生成脚本：`tools/music/run_acestep_spike.py`，用 `offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe`，`PYTHONUTF8=1`。
- spike 已内建：`--thinking`、`--lm-model-path acestep-5Hz-lm-1.7B`、`--lm-backend pt`、`--lm-device`、`--lm-offload-to-cpu`。开 thinking 时会校验 `{lm_model_path}/config.json|model.safetensors|tokenizer.json`，缺则报 `MUSIC_LM_ASSET_MISSING`。
- 需要 `ACESTEP_CHECKPOINTS_DIR` 指向 checkpoint 根（若 spike 不自动解析），确认 `--lm-model-path acestep-5Hz-lm-1.7B` 能被解析到上述子目录。
- 证据统一放 `.project-evidence/tests/P0-020/variants-v3/`（gitignore，不提交）。

## 4. 任务分解

### T1 — 下载并校验 1.7B LM
- 按 §2.3 方式只拉 `acestep-5Hz-lm-1.7B/` 子目录到 checkpoint 根。
- 校验子目录含 `config.json` + `model.safetensors`（或分片 index）+ `tokenizer.json`，记录总大小与文件清单。
- **只下这一个子目录**，不得触发主 repo 全量下载。若 ModelScope repo id 不是 `ACE-Step/Ace-Step1.5`，先搜到真实 id 再下，把用到的 id 记进 findings。

### T2 — 环境/显存预检
- `nvidia-smi` 确认无 ~6GB 占用的残留 python。
- 干跑一次参数解析（或最小 smoke）确认 `--lm-model-path acestep-5Hz-lm-1.7B` 能定位到已下载权重、不再报 `MUSIC_LM_ASSET_MISSING`。

### T3 — thinking-on 重生成三首（隔离 LM 单变量）
- 从 `variants-v2/{warm-piano-strings,bright-acoustic-adventure,epic-cinematic}` 各自 `acestep-attempt.json` **原样复用** caption / seed / bpm / key / duration / steps(30)，**唯一新增** `--thinking --lm-model-path acestep-5Hz-lm-1.7B --lm-backend pt --lm-offload-to-cpu`。
- 落到 `variants-v3/<同名>/`，各产原始 WAV + `acestep-metrics.json` + `acestep-events.jsonl`。
- **验证 thinking 真生效**：metrics/events 里 `lm_enabled=true`（或等价字段）为真；记录 LM init 秒、planning 产出、峰值显存、gen 秒、rtf。
- **GPU 串行**：一首跑完再下一首；每首前 `nvidia-smi` 复核。

### T4 — 归一化 + source-only QA（沿用 v2 T2 降范围口径）
- 每首归一化为 `postprocess/normalized-24bit.wav`（48kHz 立体声 PCM24，峰值 −3 dBFS，与 v1/v2 master 对齐），用本地 FFmpeg（离线、确定性）。
- `tools/music/analyze_bgm_candidate.py` 对每首 source 产 `audio-qa.json`（source-only，不传 loop）；三项 source assertions（48kHz / ≥60s / 未削顶）须 true。
- **跳过** loop/intro/outro（留待音色被认可后另开）。

### T5 — 三代盲听对比包 + 客观汇总 + findings
- `variants-v3/blind-listening-pack.json`：列出 **v3(thinking-on) / v2(thinking-off) / v1** 各三首的 master 路径、caption、seed、步数、bpm/key、关键 QA 指标，配好按变体名对齐的三点对比（隔离 thinking 变量）。
- `variants-v3/v2-vs-v3-summary.md`：**只列客观指标**（LM init 秒、gen 秒、rtf、峰值显存、master RMS/peak 等），**不写主观好坏**。
- `variants-v3/findings-v3.md`：做了什么、用的 ModelScope repo id、参数、产物路径、指标、thinking 是否确证生效、已知约束，并列出**留给用户盲听 + leader 决定**的问题：v3 是否显著优于 v2？能否判 green？

## 5. 验收标准
- 1.7B LM 子目录落位正确、文件齐全，未触发主 repo 全量重下、未覆盖已有 turbo/vae。
- 三首 v3 生成 `ok=true` 且**确证 thinking 生效**（`lm_enabled=true`）；master + source QA 齐全，assertions 全 true。
- `blind-listening-pack.json` + `v2-vs-v3-summary.md` + `findings-v3.md` 产出。
- 除 T1 一次 LM 下载外全程离线；无 commit；GPU 无 OOM，所有 python 进程正常退出。

## 6. 遇到偏差
plan 与现状不符（下载落位异常 / `--lm-model-path` 解析不到 / 显存 OOM / thinking 未生效）→ **停下记录到 `findings-v3.md`，不擅自扩大下载范围、不改档位、不换在线替代**，等 leader 决定。
