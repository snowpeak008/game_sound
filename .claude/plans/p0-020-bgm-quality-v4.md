# P0-020 BGM 质量调优 v4 — sft 高质量渲染档 + int8 量化 + 乐团编制（Codex 执行 Plan）

> Leader: Claude（规划/验收/兜底下载） · Worker: Codex（改脚本/caption/生成/QA） · 日期: 2026-07-31
> 目标：榨出 RTX 3060 Ti 8GB 上 ACE-Step 1.5 的**极致音乐质量**——规划与渲染都拉满、乐团级编制。
> **不下 green/yellow/red 结论、不 commit。sft 下载由 leader 兜底，你无需联网。**

## 1. 背景与定调（leader 已查证 + 用户裁定）

- v3（turbo DiT + 1.7B LM + thinking）用户盲听：**"能看出想表达什么，但乐器搭配混乱、不协调，听来听去就三五种乐器"**。
- Leader 诊断（已取证）：三代全程用 **turbo** 渲染档；turbo 是蒸馏加速档，**丢失了声部融合/音色协调/混音能力**，多声部塞进去就糊成几坨 → 听感只有三五种、不协调。**LM 规划没问题，问题在渲染层。**
- 用户要求：**要这张卡的极致，规划+渲染都最好，乐团级乐器数量。** 不接受"关 thinking 只看渲染"的妥协。
- 方案：渲染档 **turbo→sft 高质量档**；用 **int8 量化** 把它塞进 8GB；保 1.7B LM + thinking + 全 CoT 做丰富规划；**orchestral caption** 求乐团编制；步数提到 50–60。

## 2. 关键事实（leader 已查证）

- sft `model.safetensors` = **4.46GB，与 turbo 同尺寸/同参数量** → sft + 1.7B LM 显存 ≈ v3(~8.7GB)；**叠加 int8 量化后 DiT 砍到 ~2.2GB，8GB 会比 v3 更宽裕。**
- 代码原生支持所需全部开关（在 `tools/music/run_acestep_spike.py` + ACE pipeline）：
  - `--quantization int8_weight_only`（DiT 量化，省显存的钥匙）
  - `--thinking --lm-model-path acestep-5Hz-lm-1.7B --lm-backend pt`
  - 全 CoT：`--use-cot-metas --use-cot-caption --use-cot-language --use-constrained-decoding`（默认已开，确认别关）
  - 显存分时：`--lm-offload-to-cpu`、`--offload-dit-to-cpu`、`--vae-device cpu`
- **但 spike 脚本把 DiT 档钉死在 `acestep-v15-turbo`**（第 1 行文档、L352-354 required 校验、L421 `config_path="acestep-v15-turbo"`）。**换 sft 必须改脚本。**
- checkpoint 根：`offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22/`
- 生成用 ACE venv：`offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe`，`PYTHONUTF8=1`。

## 3. sft 下载（leader 负责，你别碰）

- Leader 已后台启动 sft 下载到 `<checkpoint根>/acestep-v15-sft/`（独立 repo `ACE-Step/acestep-v15-sft`，ModelScope）。进度见 `.project-evidence/tests/P0-020/variants-v4/sft-download.log`。
- 你**不要下载 sft**。开始 T2 生成前先确认 `acestep-v15-sft/model.safetensors` ≈4.46GB 且 config.json 齐全（leader 也会通知放行）。

## 4. 任务分解

### T1 — 改造生成脚本（支持 sft + 量化 + 完整 thinking）
- 基于 `run_acestep_spike.py` 复制为 `tools/music/run_acestep_v4.py`（或加参数，**不破坏原 turbo 脚本**）。
- 改动点：
  1. DiT 档参数化：`config_path` 从 `acestep-v15-turbo` 改为可传 `acestep-v15-sft`；required 文件校验同步改为校验 `acestep-v15-sft/{config.json,model.safetensors}`。
  2. 确认量化开关 `--quantization int8_weight_only` 真正传入 pipeline 且生效（metrics 里能看到 quantization=int8_weight_only）。
  3. 确认 thinking + 1.7B LM + 全 CoT 参数透传，运行后 `lm_loaded=true`、`thinking=true`。
  4. 显存策略：`--lm-offload-to-cpu`、`--vae-device cpu` 打开；`--offload-dit-to-cpu` 先**不开**（int8 后应有余量），OOM 再开。
- sft 的 config 若需要 repo 自带 code files（configuration_acestep_v15.py 等），sft repo 下载时已带，确认能被加载。

### T2 — 单首校准（探测 8GB 极限，先跑 1 首）
- 先只跑 **epic-cinematic**（最能体现乐团编制）。
- 参数：复用 v2/v3 的 seed(20260733)/bpm(100)/key(D minor)/duration(60)，**steps=60**，DiT=sft，int8 量化，thinking+1.7B LM+全 CoT，caption 用下方 §5 的 orchestral 版。
- 落 `variants-v4/epic-cinematic/`，记录：`ok`、峰值显存（是否 < 8GB / 是否溢出）、gen 秒、rtf、`quantization`、`lm_loaded`、`thinking`。
- **跑前 nvidia-smi 确认无残留占用**。
- **OOM 或失败 → 停下写 findings-v4.md 等 leader**（我会调量化档 int8→fp8_weight_only 或加 --offload-dit-to-cpu）。

### T3 — 校准通过后，补齐另两首
- `warm-piano-strings`（seed 20260731/84bpm/A minor）、`bright-acoustic-adventure`（seed 20260732/120bpm/D major），同 sft+int8+thinking+steps60，caption 用 §5 orchestral 版。
- GPU 严格串行，每首前 nvidia-smi 复核。

### T4 — 归一化 + source-only QA
- 每首归一化 `postprocess/normalized-24bit.wav`（48kHz 立体声 PCM24，峰值 −3 dBFS，与 v1/v2/v3 对齐），本地 FFmpeg。
- `analyze_bgm_candidate.py` 产 `audio-qa.json`（source-only），三项 assertions 须 true。

### T5 — 对比包 + 客观汇总 + findings
- `variants-v4/blind-listening-pack.json`：v4(sft+orchestral) vs v3(turbo+LM) vs v2(turbo) 同名对照三首。
- `variants-v4/v3-vs-v4-summary.md`：客观指标（渲染档、量化、步数、gen 秒、rtf、峰值显存、master RMS/peak），**不写主观**。
- `variants-v4/findings-v4.md`：改了脚本什么、量化是否生效、8GB 峰值显存实测、是否需要更激进量化/offload、产物路径；列出留给用户盲听的问题（乐器数量/协调性是否达乐团级？能否判 green？）。

## 5. Orchestral caption（乐团编制，英文；沿用三首方向升级）

> 复用各自 v2/v3 的 seed/bpm/key/duration，**只把 caption 换成下方乐团版**；保持 instrumental、`[Instrumental]` lyrics。

- **warm-piano-strings**（A minor/84bpm）：
  `warm emotional orchestral game soundtrack, full string section, solo grand piano, woodwinds flute and clarinet, harp arpeggios, soft French horns, lyrical cohesive arrangement, cinematic, no vocals`
- **bright-acoustic-adventure**（D major/120bpm）：
  `bright uplifting orchestral adventure, full orchestra, sweeping strings, playful woodwinds, triumphant brass, timpani and orchestral percussion, light acoustic guitar accents, warm cohesive mix, cinematic game soundtrack, no vocals`
- **epic-cinematic**（D minor/100bpm）：
  `epic cinematic orchestral, massive string ensemble, powerful brass section, taiko drums and orchestral percussion, subtle choir pad, sweeping dramatic and coherent arrangement, film-score quality game soundtrack, no vocals`

## 6. 验收标准
- sft 渲染档 + int8 量化生效（metrics 可证）；三首 `ok=true`、`thinking=true`、`lm_loaded=true`、steps=60。
- 8GB 无 OOM 跑通（峰值显存实测记录在案）；master + QA 齐全 assertions 全 true。
- 三代对比包 + summary + findings 产出。
- 全程离线（sft 由 leader 下）、不 commit、不下结论。

## 7. 遇到偏差
OOM / 量化不生效 / sft config 加载失败 / thinking 未生效 → **停下写 findings-v4.md，不擅自回退 turbo、不改档位、不联网**，等 leader 裁决（量化档与 offload 由 leader 调）。
