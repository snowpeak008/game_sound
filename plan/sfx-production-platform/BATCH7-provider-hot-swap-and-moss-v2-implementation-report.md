# SFX Production Platform Batch 7 实施报告

- 状态：Implementation complete — 工程 intake PASS；生产资格 FAIL；`do_not_advance`
- 日期：2026-08-16
- 新候选：`OpenMOSS-Team/MOSS-SoundEffect-v2.0`
- 模型 revision：`e35df4d82fbe87fcd5d14e5d100e349c0c3c076d`
- 上游源码 revision：`58b20a0d5fcc6766658d50967a90a9d890009a46`
- 当前资格：未批准；全部 category 保持 `diagnostic_only`

## 1. 已完成

1. ModelPack runtime binding 已把 SFX provider engine 冻结为严格 enum：`stable-audio-3` 或 `moss-soundeffect-v2`；MOSS 要求隔离的 `python-3.12-worker`。
2. verified resolution 携带真实 engine；Desktop、MCP、planning adapter 与 generation engine 都从同一份 resolution 分派，不按路径或历史 pack 名猜测模型。
3. 新增 provider-neutral `EngineWorkerJob::SfxProvider`；MOSS 私有参数使用严格 tagged enum，包含 steps、定点 CFG、sigma shift、CPU offload 与按真实时长计算的 inference window。
4. 新增 MOSS worker：仅本地加载、四个大文件 hash 重验、分阶段 CPU/GPU onload、8 GiB 峰值门槛、现有 PCM24/mastering/audit 原子发布。
5. 新增冻结的 MOSS 自然 caption compiler。prompt 只由结构化 intent 派生；不允许看到生成结果后追加 seed、时长或措辞。
6. 新增 8 场景 × 3 seed＝24 条自动资格计划、可恢复 runner 和自动评分器。只有一个 category 的 6/6 全部通过既有 signal、CLAP、Audiobox 和 structural gate，才会产生最多 6 组后续盲听；否则用户试听数为 0。
7. 旧 Stable Audio 证据保持只读；MOSS 安装成功不会自动授予 route qualification，也不会静默 fallback。
8. 四个官方大文件已从冻结 revision 下载到项目内并逐个通过 byte size 与 SHA-256；VAE 的官方文件名冻结为 `vae/vae_128d_48k.pth`。
9. 隔离 Python 3.12.4 runtime 已安装官方 `torch==2.9.0+cu128`、`torchaudio==2.9.0+cu128`、`torchvision==0.24.0+cu128`、`transformers==4.57.1`、`diffusers==0.37.1` 与本地 MOSS package；`pip check` 无 broken requirements，`torch.cuda.is_available()` 为 true。
10. 真实加载暴露并关闭 DiT dtype bug：只把浮点 state 转为 BF16，保留 complex RoPE buffer；Worker、smoke、qualification runner 使用同一语义，并有 fake-module 与真实 Torch complex-buffer 回归测试。

## 2. 当前验证快照

- Rust workspace：348 passed，1 个真实 GPU E2E ignored。
- Batch 7 Python：10 passed。
- Batch 7 dtype 修复后 focused Python：11 passed；真实 Torch complex-buffer probe：PASS。
- focused Node/Ajv：19 passed。
- Desktop build：54 modules。
- `npm run check:workspace`：PASS。
- `cargo fmt --all -- --check`：PASS。
- scoped `git diff --check`：PASS。

以上只证明热替换边界、严格合同和验证工具成立，不证明 MOSS 的实际声音质量。

真实 RTX 3060 Ti 8 GiB smoke：3/3 PASS，30 steps，模型仅本地加载：

| case | 时长 | 生成耗时 | peak allocated | peak reserved |
|---|---:|---:|---:|---:|
| UI confirmation | 1.5 s | 21.69 s（含首次 CUDA warm-up） | 3.69 GB | 3.73 GB |
| wooden crate impact | 3.0 s | 9.10 s | 4.00 GB | 4.05 GB |
| forest ambience | 10.0 s | 12.21 s | 4.00 GB | 4.06 GB |

固定 24 条资格生成已从原子 checkpoint 恢复并完成 24/24，runtime failure 为 0。中途第 15 条受另一个本机 Forge 进程占满显存影响而安全停止；未完成 trial 没有发布，也没有错误计入模型分母。GPU 空闲续跑器在连续三次检测到显存占用低于 2 GiB 后从 14/24 继续，最终生成清单 SHA-256 为 `bb63a6bfa4f45d29c36a4d591c80b1c33736c5bc759d3049798603509568eab5`。

## 3. 自动资格结果

评分复用冻结的 Batch 6C CLAP、Audiobox、signal 与 structural gate，没有改阈值、追加 seed、删除失败项或按结果改 prompt。资格报告文件 SHA-256 为 `72db23faaf87c2961d65f6191c4698d8514bc8e76bd46b6ff57981522cd0a9b2`，内部 canonical payload SHA-256 为 `4f11494454552b427f59cf98f23cf7a93d49d39e03f8b4af0808c453e60d1a38`。

| 指标 | 结果 |
|---|---:|
| 固定 trial | 24/24 |
| runtime failure | 0 |
| signal QA 通过 | 22/24 |
| 自动门禁接受 | 3/24 |
| UI | 0/6 |
| impact | 0/6 |
| foley | 0/6 |
| ambience | 3/6 |
| 达到 6/6 的 category | 0 |

三个接受项全部来自 `ambience-machine-room-steady` 的三个固定 seed；同类的 `ambience-forest-light-wind` 为 0/3。24 条中 signal 失败 2 条、CLAP semantic margin 失败 21 条、Audiobox 失败 0 条、structural 失败 13 条；这些原因允许重叠。

因此：

- `automatic_qualification_pilot_passed=false`；
- `passed_categories=[]`；
- `user_listening_required=false`；
- `maximum_future_human_pairs=0`；
- `qualification_granted=false`；
- 所有 category route 继续保持 `diagnostic_only`。

## 4. 当前结论

用户侧替换已证明可以无项目迁移、无模型旋钮、无逐条人工验收；工程侧权重、隔离 runtime、8 GiB offload、断点续跑和自动评分均已闭合。但 MOSS-SoundEffect v2.0 没有让任何 category 达到冻结的 6/6 门槛，因此本轮结论是“热替换架构成立，候选模型生产质量不合格”。不得把 24/24 能生成误报成稳定音效产出，也不得继续用无界 prompt 调整或追加 seed 稀释失败。

按开发计划的失败出口，下一批转入 category-specific supply chain：优先用确定性合成闭合 UI，再分别评估 impact/foley 专用供给与 ambience 独立路线。Batch 7 尚待独立 review；review 不会改变本次冻结质量分母或把失败模型升级为生产 route。
