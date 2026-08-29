# SFX Production Platform Batch 13 — Woosh-Flow 质量优先实施报告

- 状态：技术 smoke 已完成；音质尚未授予资格
- 执行日期：2026-08-16
- 模型：Sony AI Woosh-Flow public v1.0.0
- 当前用途：内部学习与质量验证，不对外发布、不用于商业盈利

## 1. 本批实际完成内容

1. 冻结了“音质优先于商业发布许可、provider 热替换和产品集成”的当前开发边界。
2. 从官方 GitHub release 下载 `Woosh-Flow.zip`，支持断点续传；下载未进入浏览器默认下载目录。
3. 对归档执行精确字节数、SHA-256、安全成员集合和路径检查，只允许安装 Flow 的配置与权重。
4. 实现 8 GiB Windows/RTX 3060 Ti 的分阶段 GPU residency：文本 conditioning 在 CPU，Flow DiT 与 Woosh-AE 分时进入 GPU。
5. 固定一条 Batch 11 同输入“木材燃烧”技术 smoke，记录 ODE 次数、耗时、显存峰值、WAV 合同、mastering 指标和所有父级哈希。
6. 保持技术通过与人工音质通过完全分离；当前 `human_quality_reviewed=false`、`internal_stable_quality_granted=false`。

## 2. 官方归档闭包

| 项目 | 冻结值 |
|---|---|
| release | `v1.0.0` |
| source revision | `f6ff658efc6d63dee9959964cd75c63415910a19` |
| archive bytes | `1253883744` |
| archive SHA-256 | `f748c70972798ca09f98fe49e505e700ccfe4d38b3b12b955a06cb89aa0e024c` |
| Flow config SHA-256 | `139444a21f3c831688bd81af55f7d9e576d466293d6c6d5dcadca8e976e70d58` |
| Flow weights SHA-256 | `4e2eafa2f9063934859888a2edd25ad4485f82dca4caaa7720f98d832f7ca39b` |

仓库检出的 Flow 配置使用 CRLF，release 归档使用 LF。安装器只在换行归一化后逐字节相同时，才允许原子替换为官方字节；任意语义差异仍 fail-closed。该正反边界已有测试。

## 3. 固定技术 smoke

| 项目 | 实际值 |
|---|---:|
| scenario | `wood-fire-burning` |
| seed | `304253` |
| target duration | `5000 ms` |
| CFG | `4.5` |
| ODE | `dopri5`, `rtol=atol=0.001` |
| ODE function evaluations | `68` |
| generation wall time | `28.599 s` |
| GPU peak allocated | `1452147712 bytes` |
| GPU peak reserved | `1474297856 bytes` |
| 8 GiB ceiling | PASS |
| technical QA | PASS |

原始与 mastered 文件均为 48 kHz、2 声道、24-bit PCM、240000 frames。原始文件出现 2 个满幅样本；明确的 `ambience_natural` mastering 后为 0 clipping samples、峰值 -6.0 dBFS。该结果只证明技术运行和交付合同闭合，不证明燃烧语义、自然度或最终项目可用性。

## 4. 证据

- runner：`tools/sfx/run_woosh_flow_smoke.py`
- tests：`tests/python/test_sfx_batch13_woosh_flow.py`
- result：`outputs/sfx-batch13/woosh-flow-technical-smoke-v1/result.json`
- raw SHA-256：`26c16de2fb7348bbf094f44873c719bd8ba5ca2d805977e29a2454db41a9e28e`
- mastered SHA-256：`c1e5fd11ab84d01ab8007ba7c3561614de4e034de3dc83488c2b87606bd8512d`
- result payload SHA-256：`883a477581166c45a9fc0221da10e781f861810e3cfaa02447a75ccd57b0d1e3`

验证结果：Batch 13 focused tests `9 passed`；Batch 11 + Batch 13 合并回归 `13 passed`；Python compile 与 scoped `git diff --check` 均 PASS。

## 5. 封顶 Flow/DFlow 对照已就绪

技术 smoke 通过后，严格复用 Batch 11 的固定序号 `1, 3, 5, 7, 9, 11`，生成 6 条 Woosh-Flow 对照音频；没有增加场景、seed 或候选预算。

- Flow 生成：`6/6` terminal，`6/6` technical QA PASS
- ODE function evaluations：`62, 68, 74, 110, 68, 68`
- 单条耗时：`17.950–25.062 s`
- 每条 GPU peak reserved：`1474297856 bytes`
- 木材燃烧重复运行的 raw/mastered SHA-256 与首次 smoke 完全一致
- generation manifest payload SHA-256：`5cf308f033c9355b3707ead8be9a74bd4500d1d110b2b021ed63c7db0b8d8010`

盲测公共包使用中性 package ID 和目录名，不含 provider/model 身份；Flow 在 A/B 各出现 3 次，12 个评审 WAV 均重新核对源哈希。提交只允许通过项目本地 HTTP 服务直接写回项目目录，不使用浏览器下载。

评审前冻结的唯一推进规则为：Flow 的生产可用数至少比 DFlow 多 2 条、偏好净胜至少 2 组，且语义通过数与事件结构通过数均不得退步。满足时也只进入分类稳定性 pilot；不满足则停止扩大 Flow 并转向下一模型。任何结果都不会自动授予稳定质量资格。

## 6. 当前结论与下一关

Woosh-Flow 已证明可在当前 RTX 3060 Ti 8GB 机器上稳定完成单条完整推理，且显存余量充分。当前不能声称它比 Woosh-DFlow 音质更好，也不能授予稳定音效产出资格。

下一关固定为小型、一次性的 Flow/DFlow 同输入盲测。只复用既有代表场景与 DFlow 产物，不扩展 12/48 大批次，不在看到结果后补 seed。只有这个最小对照明确显示 Flow 改善，才进入按类别稳定性验证；否则停止增加 Flow 推理成本，转测下一候选模型。

## 7. 人工盲测最终结论

用户已完成 6/6 组评审。解盲后 Flow 为 2/6 可用、0 次单独胜出；DFlow 为 3/6 可用、1 次单独胜出；另有 2 组双方可用、3 组双方都不可用。Flow 相对 DFlow 的生产可用、偏好胜出、语义通过、事件结构通过差值分别为 `-1, -1, 0, -2`，未通过预冻结门槛。

最终 disposition 为 `do_not_expand_flow_and_move_to_next_model_candidate`，`internal_stable_quality_granted=false`。详细证据见 `BATCH13-woosh-flow-vs-dflow-blind-review-analysis-report.md`。
