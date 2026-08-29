# SFX Production Platform Batch 7 — Provider 无痛替换与 MOSS-SoundEffect v2 验证计划

- 状态：Approved for source development
- 日期：2026-08-15
- 首选候选：`OpenMOSS-Team/MOSS-SoundEffect-v2.0`
- 冻结上游 revision：`e35df4d82fbe87fcd5d14e5d100e349c0c3c076d`
- 目标硬件：NVIDIA GeForce RTX 3060 Ti，8 GiB VRAM，Windows
- 发布状态：不构成模型质量、商用品质或发布批准

## 1. 本批结论与边界

这次替换可以做到用户侧无感，但不能把下载、运行时隔离和模型资格验证伪装成零成本。

“无痛替换”在本批有严格定义：

1. Desktop、Tauri、IPC、MCP 的 SFX 生产请求与响应合同不变；
2. `SfxProductionIntent`、ProjectDocument、候选身份、盲审、技术 QA、感知门禁、分层、mastering 和交付合同不变；
3. provider 私有 prompt、seed、steps、CFG、模型路径和显存策略不进入公共合同；
4. provider 的变化只发生在 verified ModelPack、planning adapter、内部 worker invocation 和 worker 实现；
5. 旧 Stable Audio 证据保持只读，不重写、不混入新模型分母；
6. 新模型默认所有 category `diagnostic_only`，必须通过相同固定分母门禁才可逐类别升级；
7. 不做静默 fallback。被选 provider 失败时任务明确失败，不暗中切回旧模型；
8. 回滚只更换已验证的 SFX ModelPack/selection，不回滚或迁移用户项目数据。

## 2. 为什么重新选模

Batch 6B/6C 已证明 Stable Audio 3 Small-SFX 不是 Timbre 的稳定通用 SFX 生产模型：

- 48 条真实样本中人耳可用 6 条，且全部集中在一个 machine-room ambience 场景；
- 180 条有界 prompt × seed × duration 搜索没有任何完整 category 达标；
- 自动感知门禁能够阻断差结果，但无法把不合格 provider 变成合格 provider；
- 因此不得继续追加 prompt、seed 或让用户无休止听审。

Batch 7 的问题不再是“怎么给旧模型写更长 prompt”，而是：

1. 找到权利、硬件和离线边界合格的新 provider；
2. 证明替换不改变产品合同；
3. 先由自动门禁淘汰不稳定候选；
4. 只有自动资格单元完整通过后才产生最多 6 组终校准盲听，不要求用户逐条验收。

## 3. 2026-08-15 候选筛选

| 候选 | 音效定位 | 权利/门禁 | 8 GiB 适配 | 决定 |
|---|---|---|---|---|
| MOSS-SoundEffect v2.0 | 专用 text-to-SFX；48 kHz；最长 30 s；中英文 | Apache-2.0；官方仓库无访问门禁 | 1.3B DiT；必须 text encoder/DiT/VAE 分阶段 CPU offload，并按真实短时长生成 | 首选 intake |
| Stable Audio 3 Medium | 通用 music+SFX；与现有 runtime 同家族 | Stability/Gemma 条款；官方权重有人工接受门禁 | FP16 可能运行，但 2B 模型与激活余量需实测 | 仅在用户完成条款接受后作为对照，不由 AI 接受 |
| TangoFlux | 通用 text-to-audio | 官方明确 non-commercial research only | 体积可测但权利不合格 | 淘汰 |
| AudioLDM 2 | 通用 text-to-audio | 官方 checkpoint 为 CC-BY-NC-ND | 可能运行但权利不合格 | 淘汰 |
| MMAudio | video/text-to-audio | 官方不保证预训练权重适合商用，训练数据权利不闭合 | 运行边界不是主要阻断 | 淘汰 |
| MOSS-SoundEffect v1 | 专用 SFX | Apache-2.0 | 8B BF16 不适合 8 GiB Windows 本地目标 | 淘汰 |

首选模型官方事实冻结如下：

- Hugging Face：<https://huggingface.co/OpenMOSS-Team/MOSS-SoundEffect-v2.0>
- GitHub：<https://github.com/OpenMOSS/MOSS-TTS/tree/main/moss_soundeffect_v2>
- revision：`e35df4d82fbe87fcd5d14e5d100e349c0c3c076d`
- license：Apache-2.0
- transformer SHA-256：`bda86e4d6730ff47cea47851d219880191e9d21d4d264b21a6ffe7cb2db9dfb0`
- text encoder shard 1 SHA-256：`169ad53ec313c3a34b06c0809216e4fc072cce444a5d4ff2b59690d064130ed5`
- text encoder shard 2 SHA-256：`912becff8d60672aa8628ef08c05898d9adf17c2ad4ae3caf99b065622fdeff9`
- VAE SHA-256：`07e6139ff33bd21ba8a7a7f40ed24aab13ac0d100cd686f8a9f3e03dc5251cb1`
- 官方权重磁盘体积约 10.4 GiB；不得把总磁盘体积误报成常驻 VRAM。

## 4. 一次性无痛替换重构

### 4.1 ModelPack identity

把产品层 SFX pack identity 从 provider 名称中解耦：

- 产品能力语义固定为模型无关的 SFX provider；为保证现有项目与安装零迁移，本批磁盘/选择层继续读取历史 pack ID `stable-audio-3-small-sfx`，但所有新分派只依据 verified runtime binding 的 `engine`，不得再依据该历史名称猜测 provider；
- runtime binding 的 `engine` 冻结为严格 enum：`stable-audio-3` 或 `moss-soundeffect-v2`；
- verified resolution 必须携带 engine、pack/version、manifest hash、worker entrypoint 和 model root；
- planning adapter factory 与 generation engine 必须从同一个 verified resolution 选择 provider，防止“用 A 的 prompt plan 调 B 的 worker”；
- selection 必须进入候选持久化 fingerprint，重启后重新闭合；
- 不扫描并择优多个模型，不允许隐式 fallback。

旧 `stable-audio-3-small-sfx` source-development 路径和物理 slot 名只作为显式 legacy compatibility 输入；待形成可回滚的 pack-ID alias/migration 合同后再单独更名，本批不以破坏性重命名换取表面上的“模型无关”。

### 4.2 Provider-neutral worker invocation

把内部 `EngineWorkerJob::StableAudio3` 改造成严格的 SFX provider invocation：

```text
SfxProviderInvocationV1
  provider_engine
  verified_pack_manifest_sha256
  model_root
  prompt
  duration_ms
  seed
  provider_owned_settings
  mastering_profile
```

`provider_owned_settings` 使用 tagged enum，不使用任意 JSON map：

- Stable Audio 3：`steps`、`cfg_milli`；
- MOSS v2：`steps`、`cfg_milli`、`sigma_shift_milli`、`cpu_offload=true`、`max_inference_ms`。

上层仍只提交模型无关 intent。公共 response 不出现 engine、model path、runtime revision、GPU 名称或 provider controls。

### 4.3 Planner factory

新增 verified provider planner factory：

```text
verified SFX ModelPack resolution
  -> engine discriminator
  -> exact planning profile
  -> exact adapter
  -> capability + PromptPlan + runtime settings
```

factory 必须 fail-closed：

- engine 未知；
- engine 与 pack/profile/worker 不一致；
- model artifact 或 manifest hash 不一致；
- provider profile 未批准；
- category 未 qualification。

## 5. MOSS v2 运行策略

目标机不能把所有模块同时常驻 GPU。worker 必须：

1. 在独立 Python 3.12 runtime 中离线加载本地 model root；
2. 禁止 Hub/network fallback，固定 `local_files_only` 等价行为；
3. 先在 GPU 运行 Qwen3 text encoder，得到正/负 prompt embedding；
4. 将 text encoder 移回 CPU并清理 CUDA cache；
5. 将 DiT 放入 GPU，按实际请求时长而不是固定 30 秒 latent 运行；
6. 将 DiT 移回 CPU并清理 CUDA cache；
7. 将 VAE 放入 GPU解码，随后执行现有 48 kHz PCM24/mastering/audit；
8. 输出峰值 allocated/reserved VRAM、初始化/生成耗时、revision 和 artifact hashes；
9. 任一步 OOM、NaN、timeout、shape/channel/rate 不符都 fail-closed，计入真实分母。

首轮 smoke 只允许 1.5 s、3 s、10 s 三种时长各一个固定 seed。显存硬门槛为峰值 reserved < 8,192 MiB；不得依靠占满后偶然成功。

## 6. Prompt compiler

MOSS v2 使用模型原生自然 caption，不复用 Stable Audio 特有模板。首轮只保留两个冻结投影：

- `moss_natural_event_v1`：核心声源、动作、材质、视角、空间、时间形状；
- `moss_isolated_layer_v1`：单一 layer role，明确不是 finished effect。

时长由 provider runtime 的 `seconds` 与官方训练格式中的 duration suffix 同时闭合。negative prompt 只有在真实 mutation 证明有效后才标记 supported；否则为 `unsupported_no_effect`。

## 7. 无用户逐条听审的验证顺序

### 7.1 自动 smoke

- 三个时长、三个固定场景、一个 seed，共 3 条；
- 验证 runtime、VRAM、WAV、hash、determinism 和无网络；
- 任一失败则停止，不扩大样本。

### 7.2 自动 qualification pilot

- 复用 Batch 6A 的 8 个 frozen scenarios；
- 每场景 3 个 frozen seeds；
- 每个 category 固定 6 条，共 24 条；
- 复用 CLAP semantic margin、Audiobox aesthetics、signal/structural gate；
- runtime failure 与 gate rejection 全部计入分母；
- 不因看到结果追加 seed。

只有某个 category 的两个场景、每场景三个 seed 全部自动通过，才允许该 category 进入人耳终校准。

### 7.3 有界人耳终校准

- 不是 48 条逐个验收；
- 只从自动全通过 category 产生最多 6 组 provider-blind A/B；
- 若没有 category 自动全通过，则用户试听为 0，直接判定 provider 不合格；
- 人工记录仍为 human-only，AI 不代填。

## 8. 测试矩阵

### Rust

- public request/response 与 provider replacement 前 byte-equivalent；
- ModelPack engine enum、unknown/mismatch/tamper/restart mutations；
- planner factory 选择与 worker invocation 同源；
- Stable Audio 与 MOSS settings tagged enum strict decode；
- no fallback、真实分母、route 仍 unqualified；
- engine/result/path/provider identity 不从 public polling 泄露。

### Python

- offline-only import/load；
- staged CPU offload 顺序 spy；
- duration 不扩成固定 30 秒；
- CUDA OOM/NaN/timeout/invalid waveform fail-closed；
- mono 48 kHz 到现有 PCM24/mastering 的 round-trip；
- deterministic seed 与 artifact hash。

### Node/Ajv/Desktop

- 现有 Batch 0–6 strict contracts 全部不变；
- ModelPack runtime schema 接受两个已知 engine，拒绝 unknown/null/casing/nested future；
- Desktop 不出现 provider 名、模型旋钮或模型路径；
- route qualification 不因“安装成功”自动升级。

## 9. 退出条件

本批只有同时满足以下条件才可称为“换模成功”：

1. 上层公共合同和用户项目零迁移；
2. MOSS v2 在 8 GiB 目标机完成三个时长 smoke，无 OOM、无联网；
3. 24 条自动 pilot 使用固定分母完成；
4. 至少一个 category 的两个场景 × 三 seeds 全通过自动门禁；
5. 如触发人耳终校准，最多 6 组完成且达到该 category provisional threshold；
6. category route 仅按资格报告逐项升级；
7. Rust workspace、focused Python/Node、Desktop build、fmt/check/diff 全通过；
8. 独立 review P0/P1/P2 全为 0。

若第 4 条不满足，结论是“新模型仍不合格”，不是继续无界调 prompt。随后转入 category-specific supply chain：UI deterministic synthesis、impact/foley 专用素材或模型、ambience 独立生成路线；自动感知门禁继续作为共同筛选层。

## 10. 当前执行顺序

1. 冻结本计划和官方 revision/hash；
2. 抽离 provider-neutral runtime resolution、planner factory 与 worker invocation；
3. 建立独立 MOSS v2 staging runtime/ModelPack，不覆盖 Stable Audio cache；
4. 运行 8 GiB smoke；
5. smoke 通过才运行 24 条自动 pilot；
6. 自动 category 全通过才请求最多 6 组人耳终校准；
7. 独立 review 后决定是否切换生产 SFX ModelPack。
