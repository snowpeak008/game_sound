# Batch 6C 自动 Prompt 与感知门禁执行报告

- 执行状态：6C-A / 6C-B / 6C-C 第一轮完成
- 自动 Prompt 搜索结论：`FAIL_CLOSED_NO_PROFILE_PASSED`
- 用户中间试听：0
- 新生产路由：未启用
- qualification：`false`

## 1. 本轮解决了什么

1. 新增三种 deterministic、模型原生的内部 caption profile：
   - `metadata_sfx_tagged`
   - `natural_sfx_caption`
   - `concise_event_caption`
2. 生成 Prompt 不再包含旧编译器中的 `Play`、`designed as`、`recognizable by`、`involving`、`forbidden`、`must not`。
3. 生成 caption、独立 evaluation caption、confuser captions、duration policy 分开建模并绑定 SHA-256。
4. 24 个 caption 经本地 Stable Audio 3 T5Gemma tokenizer 实测为 49–64 tokens，全部满足冻结的 24–64 token 预算。
5. 引入两个独立、固定 revision、固定 payload SHA-256 的离线 evaluator：
   - `laion/clap-htsat-unfused@8fa0f1c6d0433df6e97c127f64b2a1d6c0dcda8a`，Apache-2.0；
   - `facebook/audiobox-aesthetics@9b1dd8e5df9af7216e836a98974fe3b82c56ded6`，CC-BY-4.0。
6. evaluator 在 `HF_HUB_OFFLINE=1` / `TRANSFORMERS_OFFLINE=1` 下从本地目录完成真实 GPU 推理，未使用运行时下载。

## 2. 现有 48 条人工结果的自动复现

人工标注只有一个 positive scenario（machine-room ambience），因此不能诚实声称已估计跨 positive scenario 泛化。本轮采用 scenario-disjoint one-class holdout：

- threshold selection：只使用另外 7 个 scenario 的 42 条 human-negative；
- positive holdout：6 条 machine-room 音频整组隔离，positive 分数不参与阈值选择；
- CLAP negative boundary 上增加固定 `0.01` safety margin；
- 同时要求 signal QA、Audiobox `min(PQ, CU) >= 3.0` 与 category structural check。

结果：

- human-negative false accept：`0 / 42`；
- human-positive recall：`6 / 6`；
- calibration gate：`true`；
- positive generalization estimated：`false`。

这证明自动系统能够复现用户已经给出的失败边界，但不把一个 positive scenario 虚报成广义质量证明。

## 3. 新 Prompt × seed × duration 搜索

冻结矩阵：

- 8 scenarios；
- 3 caption profiles；
- 3 frozen seeds；
- UI / impact / foley：`target_ms`、1500 ms、3000 ms；
- ambience：10000 ms；
- 总数：`180`。

执行结果：

- generated：`180 / 180`；
- runtime failures：`0`；
- signal QA pass：`144 / 180`；
- combined automatic gate individual accept：`27 / 180`；
- 新人工试听：`0`。

按“同一 scenario/profile/duration 的 3 个 seed 必须全部通过；同一 category 的两个 scenario 必须全部通过”汇总：

| Profile | 通过 scenario | 通过 category | 全类别通过 |
|---|---:|---:|---:|
| `metadata_sfx_tagged` | 1 / 8 | 0 / 4 | 否 |
| `natural_sfx_caption` | 3 / 8 | 0 / 4 | 否 |
| `concise_event_caption` | 1 / 8 | 0 / 4 | 否 |

`natural_sfx_caption` 是本轮相对最好者，但仍只有 forest ambience、wood-crate impact、UI confirmation 三个 scenario 达到三 seed 稳定通过；UI error、stone impact、两个 foley 和 machine-room 等场景没有形成完整 category closure。

## 4. 结论

新的 Prompt 方法显著优于“让用户不断听、不断改”的工作方式，因为 180 条候选已经全部由机器生成和拒绝，用户没有参与中间循环。

但本轮数据也给出明确能力边界：仅靠这三种 Prompt 语法和时长搜索，当前 Stable Audio 3 Small SFX ModelPack 仍不能稳定覆盖任一完整 category。系统因此正确地：

- 不生成新的用户试听包；
- 不进入最多 8 组的 Batch 6C-D 最终校准；
- 不授予 prompt profile、category、provider 或 production route qualification；
- 保持 fail-closed。

后续不应继续无界扩写 Prompt。下一轮应优先比较新的模型/权重能力，或对未通过类别引入专门的结构化生成路线；同一套自动 evaluator 可直接复用，只有自动最差场景和 seed stability 全部通过后才允许一次最多 8 组的人耳终校准。

## 5. Evidence identity

- native prompt candidates SHA-256：`6bca61531f0e4f1218b78e0492d5f98c2f038c101edfb1cff2bffba0a57b6f40`
- perceptual calibration report SHA-256：`80f03bb47ea69ea4e2b01f8b0b6bcc0b9d2219891ba8e86c40d0332ed092a3d8`
- 180-trial generation manifest SHA-256：`ddff646569026ed16f47536408ca316f9c220ec50894528705ad44a762e7f08f`
- prompt-search score report SHA-256：`f32760cc8c0d3726fa7ad0334d68b802dd0da7ddac290853b8fab8f78893d9f5`
- CLAP weight SHA-256：`1cd3c601bc4afe0fa87be3de4c13dd2cfadd249fac1e29acf74a9b296c3219bb`
- Audiobox Aesthetics weight SHA-256：`a5a3c2412649cc2384ec525ffd5180ce6c4778f43bed6108e0a1303de04d014e`

## 6. 主要产物

- `.project-evidence/qualification/SFX-BATCH6C-automated-gate-v1/native-prompt-candidates.json`
- `.project-evidence/qualification/SFX-BATCH6C-automated-gate-v1/perceptual-calibration-report.json`
- `.project-evidence/qualification/SFX-BATCH6C-automated-gate-v1/prompt-search-score-report.json`
- `outputs/sfx-batch6c/native-prompt-search-v1/generation-manifest.json`
- `tools/sfx/calibrate_sfx_perceptual_gate.py`
- `tools/sfx/run_sfx_batch6c_prompt_search.py`
- `tools/sfx/score_sfx_batch6c_prompt_search.py`

## 7. 工程回归

- Rust workspace：343 passed，1 个 GPU-only E2E ignored；
- Batch 6C + Stage A Python tests：10 passed；
- `cargo fmt --all -- --check`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `npm.cmd run check:workspace`：PASS；
- `git diff --check`：PASS。
