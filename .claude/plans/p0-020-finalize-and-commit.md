# P0-020 结论回填 + 源码止血提交 — Codex 执行 Plan

> Leader: Claude(只规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 本 plan 分两个任务:A(回填 findings 定 green,低风险) → B(安全提交,需先出清单待 leader 审)。
> **禁止修改本 plan 本身。禁止跑任何模型/生成/下载。禁止改 `.project-evidence/` 下已有产物。**

---

## 背景(只读,别改)

P0-020 BGM 质量迭代已收口。用户 2026-07-31 盲听**接受**了 v4 三首。采纳配置(三首完全一致,已从各 accepted `acestep-metrics.json` 核实):

- `dit_config_path = acestep-v15-sft`(非 turbo 蒸馏档)
- `inference_steps = 30`, `quantization = None`, `thinking = false`, `lm_loaded = false`
- `vae_device = gpu`, `offload_dit_to_cpu = false`
- 峰值 CUDA reserved ≈ 7,279,214,592 bytes(~6.78 GiB,8GB 卡内)
- 输出 48kHz stereo PCM24,source QA 全 true

三首 accepted 产物目录 + 指标:

| 变体 | accepted 目录 | seed | gen 秒 | RTF | master RMS dBFS | peak dBFS |
|---|---|---:|---:|---:|---:|---:|
| warm-piano-strings | `.project-evidence/tests/P0-020/variants-v4/warm-piano-strings/final-sft-nothinking/` | 20260731 | 22.360 | 0.373 | -19.472 | -3.000 |
| bright-acoustic-adventure | `.project-evidence/tests/P0-020/variants-v4/bright-acoustic-adventure/final-sft-nothinking/` | 20260732 | 17.557 | 0.293 | -21.977 | -3.000 |
| epic-cinematic | `.project-evidence/tests/P0-020/variants-v4/epic-cinematic/no-thinking-gpuvae/` | 20260733 | 17.220 | 0.287 | -21.140 | -5.682 |

每个目录含 `<uuid>.wav`(raw 60s)、`normalized-24bit.wav`(master)、`acestep-metrics.json`、`acestep-attempt.json`、`acestep-events.jsonl`、`audio-qa.json`。captions/bpm/key 见 `variants-v4/orchestral-inputs.json` 的 `items[]`(**注意:该文件顶层 `generation_defaults` 是旧 v3 配置 int8/thinking/LM/cpu-vae,不是采纳配置,别引用它;采纳配置以上表和各 accepted metrics 为准**)。

迭代链(写文档时作为 supersede 依据):v1 turbo 8步→稀疏难听;v2 turbo 30步→仍混乱;v3 turbo+1.7B LM+thinking→更差(重复/机械,RTF~3.1);**v4 sft 无thinking无LM→接受**。综合汇总在 `variants-v4/final-summary.md` 与 `findings-v4.md`。

许可:ACE-Step 1.5 官方 MIT,允许商用,记录已在 `licenses/runtime/acestep-p0-020-runtime.v1.json`。sft 档下载 provenance:`.project-evidence/tests/P0-020/variants-v4/sft-download.log`(ModelScope `ACE-Step/acestep-v15-sft`,2026-07-31 授权拉取)。

---

## 任务 A — 回填 `licenses/runtime/P0-020_FINDINGS.md`(优先,低风险)

**目标**:把 canonical 结论文档从 7/14 旧 yellow 状态,更新为 v4 sft accepted 结论。**保留历史章节,不删,标注 superseded**。

具体改法:

1. **文首「## 结论」段**:改写为——P0-020 BGM 在本机 RTX 3060 Ti 8GB 上以 **`acestep-v15-sft` 高质量档、30步、quant=none、thinking=false、不加载 LM、GPU VAE** 的离线配置生成 60s/48kHz/PCM24 BGM,2026-07-31 用户盲听**接受三首**(warm-piano-strings / bright-acoustic-adventure / epic-cinematic)。P0-020 层面 BGM 生成判定为**技术通过(green-at-P0-020)**,采纳配置固化为 BGM 首选 preset。仍受 P0-027 provider decision / P0-029 Phase 0 审查 / 法务确认的下游门约束(照抄旧文档结尾那段边界话术,别丢)。

2. **新增章节「## 2026-07-31 v4 最终采纳(sft 无 thinking)」**,含:
   - 采纳配置全字段(见背景表)。
   - 三首 accepted 目录路径 + seed/gen/RTF/RMS/peak 表(照抄背景表)。
   - captions 来源指向 `variants-v4/orchestral-inputs.json` items[]。
   - **反直觉结论**一句:治本的是换 turbo→sft 渲染档并**关掉** LM/thinking,而不是开 LM;v3 开 LM/thinking 反而更差(重复/机械、RTF~3.1);int8 量化拖慢;CPU-VAE 是黑洞。sft+无thinking+GPU-VAE+quant none 是 8GB 卡最优可行解。
   - provenance:sft 档 ModelScope 下载日志路径 + MIT 商用许可沿用 v1 记录。
   - 引用 `variants-v4/final-summary.md`、`findings-v4.md` 为详细证据。

3. **旧章节 supersede 标注**:在「## 2026-07-14 变体批次」段和其后「流程决策」段各加一行前缀说明:`> [SUPERSEDED 2026-07-31] 本段为 v1/v2 turbo 阶段历史。clear-piano-pizzicato 方向已被 v4 sft 采纳配置取代,不再作为推荐方向。` **正文其余保留**,便于追溯。

4. 「## 已知限制」段:保留,并补一条:v3(turbo+1.7B LM CPU offload+thinking)与 sft+int8/CPU-VAE 组合在本卡不可用(单首 >30min 或重复机械),已在 `findings-v4.md` 记录;当前采纳配置规避了这两条黑洞。

**约束**:纯文档编辑,用词客观,不夸大成 public provider green(仍是 P0-020 层面技术通过)。不动任何 `.project-evidence/` 产物。改完打印 `git diff -- licenses/runtime/P0-020_FINDINGS.md` 摘要。

---

## 任务 B — 源码/文档安全提交(**分两步,第一步出清单必须暂停等 leader 审**)

工作树有 ~431 项未跟踪/改动,7/12 后未提交,有丢失风险。但里面混着证据、模型缓存、疑似垃圾文件,**禁止盲目 `git add -A`**。

### B1(先做,做完停):产出 commit manifest,不提交

1. 跑 `git status --porcelain` 全量,把条目分成四类,写到 `.claude/plans/p0-020-commit-manifest.md`:
   - **COMMIT-源码**:`crates/**`、`apps/desktop/src/**`、`tools/**`、`workers/**`、`unity/**`、`tests/**` 等真实源码/脚本(含 `tools/music/run_acestep_v4.py`、`tools/music/**`)。
   - **COMMIT-文档**:`plan/**`、`docs/**`、`licenses/runtime/P0-020_FINDINGS.md`、根级 `*.md`(README/DEVELOPMENT_PLAN 等已跟踪的改动)。
   - **SKIP-证据/缓存**:`.project-evidence/**`、`offline-cache/**`、`baselines/**`、`.ccpanes/**`、`_trash/**` —— 确认这些已被 `.gitignore` 覆盖;**若未覆盖,先补 `.gitignore` 再说,绝不提交模型权重/大二进制**。
   - **SKIP-疑似垃圾/待定**:根目录里 `0`、`1695s`、`50MB`、`` ProviderRequest` ``、`ProviderRequest\`` 之类怪名文件 —— 一律列入待定,**不提交、不删除**,交 leader/用户裁决。
2. 对 COMMIT 两类,核出总文件数、总体积、有无 >5MB 的单文件(列出来,防止误提大二进制)。
3. **停在这里**,用 `report_to_leader` 汇报 manifest 路径与四类计数,等 leader 指令。**B1 阶段不得执行任何 `git add`/`git commit`。**

### B2(**仅在 leader 批准后**):按批提交

1. 确认 `.gitignore` 已排除 SKIP 两类(必要时该 `.gitignore` 改动单独一个 commit)。
2. 按 leader 批准的清单窄范围 `git add <明确路径>`,分主题多次 commit(如:`chore: track ACE-Step BGM tooling`、`docs: finalize P0-020 BGM findings (v4 sft green)`、`feat: phase1 editor + domain scaffolding` 等,按实际内容拆)。
3. 每次 commit 前 `git status` 复核暂存区不含 SKIP 类。commit message 结尾按仓库约定加 Co-Authored-By(见项目 CLAUDE.md/无则省)。
4. 全部完成后 `git log --oneline -10` + `git status --short | wc -l` 汇报剩余未跟踪数(应只剩 SKIP 类)。

---

## 收尾(worker 必做)

- 用 `update_task_binding(id=<WORKER_ID>)` 置 completed,`report_to_leader(workerId=<WORKER_ID>)` 上报:A 是否完成、B1 manifest 路径、B2 是否已提交(还是在等批准)。
- 若中途遇到 plan 假设与现实不符(如 `.gitignore` 未覆盖 evidence、怪名文件其实是有用文件),**停下等 leader 裁决**,别自行发挥。
