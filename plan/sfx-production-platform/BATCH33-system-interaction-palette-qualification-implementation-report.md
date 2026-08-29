# Batch 33 — 系统互动音效 Palette 自动资格与有界人工校准实施报告

## 1. 结论

Batch 16 已登记但未获资格的 112 个非 balanced profile，现已完成真实 Rust DSP 双轮自动矩阵：

- 每轮 16 archetype × 8 palette × 3 正式多风格事件 = 384 条；
- 384/384 技术门禁通过；
- 两轮 384/384 音频 SHA-256 完全一致；
- 单轮 384/384 音频 hash 唯一；
- 112/112 候选 profile 保持至少四项真实控制差、控制方向正确、三事件均非同音且通过最小差异/最大相关度门槛；
- 柔化、明亮、深色、紧凑、宽阔、克制、张扬 7/7 palette 均为 16/16 archetype 主声学方向通过。

自动门禁仅允许创建人工校准包，**没有**授予 production 资格。当前 production-ready profile 仍为 16，registered-unqualified 仍为 112。

## 2. 隔离候选运行时

新增 hash-bound 候选 runtime：

- `schemas/sfx/qualification/system-interaction-style-candidate-runtime.v1.json`；
- profile 数固定为 128；
- `qualification_granted=false`；
- `production_exposure_allowed=false`。

Rust 新增 doc-hidden qualification renderer，只供开发矩阵调用。原生产 runtime 仍只有 16 个 balanced profile，公开 request schema、Desktop picker 与 exact event/style production allowlist 均未扩大。Rust 单测证明 candidate renderer 可渲染非 balanced profile，而生产 renderer 对相同 style ID 继续 fail-closed。

## 3. 自动资格协议

版本化协议：`schemas/sfx/qualification/system-interaction-palette-qualification.v1.json`，文件 SHA-256：

`b61e8ea72ad559d829b9a26fcf412bbeab870c94eaf18bb690c765127a767acd`

其 strict Ajv schema 冻结 registry/runtime/qualification/event 四重绑定、精确事件/archetype/palette 顺序、384/336 固定分母、技术与差异阈值、七类主声学方向、`machine_scores_can_promote=false` 与 `production_exposure_allowed=false`。重复/reorder、分母缩小、阈值放宽、机器 promotion、候选 exposure 和 unknown field mutations 均被拒绝。

## 4. 真实矩阵与分析

- Run A：`outputs/sfx-batch33/palette-matrix-run-a`；
- Run B：`outputs/sfx-batch33/palette-matrix-run-b`；
- 分析：`outputs/sfx-batch33/palette-qualification-analysis-v1.json`；
- 分析文件 SHA-256：`4309618cb09093276edde868f155bbe3cc281627433d34c0b2e4937a2b44c17b`。

分析器重新解码每个 WAV，验证 48 kHz / stereo / PCM24、frames、peak、clip、DC、每个预期 onset 窗口与事件 direction；随后将每个候选与同 archetype、同 event 的 balanced 基准比较。自动分数只能淘汰，不能 promotion。

## 5. 有界人工校准包

自动门禁全部闭合后，系统从每个 palette 选择绝对相关度最高、最接近 balanced 的风险样本，而不是选择最容易通过的样本：

- package：`outputs/sfx-batch33/palette-calibration-review-v1`；
- 7 组 A/B、14 个 WAV；
- A 为已批准 balanced 基准，B 为候选 palette；
- review manifest SHA-256：`6a85e929a486712d947d9450db3c177fcf09b296ed593af547a5ff4de674304b`；
- 页面只通过本地审核服务器 POST 保存到项目，不使用浏览器下载目录。

人工需判断 B 的 palette 差异是否清楚、名称是否匹配、事件语义是否保持、是否无刺耳/浑浊/拖尾/空间副作用，以及是否可正式使用。人工响应本身仍固定 `qualification_granted=false`，后续必须由严格分析器按 palette 整组得出 disposition。

## 6. 验证快照

- Rust workspace：362 passed / 1 GPU-only ignored / 0 failed；
- focused application：4 passed；
- Batch 33 Node/Ajv：2 passed；
- Batch 17/27/32/33 combined Node：7 passed；
- Batch 16/33 Python：10 passed；其中 Batch 33：3 passed；
- Desktop build：55 modules；
- `npm run check:workspace`、`cargo check --workspace --locked --offline`、`cargo fmt --all -- --check`、`git diff --check`：全部通过。

未运行会改写 PX-088 evidence 的全量 `npm test`。

## 7. 2026-08-22 人工反例与包撤销

用户在未提交 palette 决策前停止试听：七组风险样本全部是 warning，且跨风格声音没有警告意味。该反馈证明自动 onset/direction/差异门禁不能替代跨风格事件语义门禁。

因此 `palette-calibration-review-v1` 已由 `human-package-rejection.json` 明确作废；本报告前文的自动 DSP/技术结果仍成立，但“允许使用该 warning 包完成 palette 校准”的结论被撤回。该包不得用于任何 promotion，审核服务器已关闭。

资格纠正转入 Batch 34：15 个 error 非 neutral 单元与全部 16 个 warning 单元立即 fail-closed，共回收 31 个单元；后续 palette 校准只能使用已完成 16 原型人工语义校准的 confirm。

## 8. 下一步

等待 Batch 34 资格范围纠正完成；用户当前不需要继续试听。后续若用户明确愿意继续，只创建基于 confirm 的有界 7 组校准。提交后：

1. 严格验证 response 与 pair/hash/固定分母绑定；
2. 单独判定七个 palette，失败组保持 unqualified 并只返修该组；
3. 只有人工通过的 palette 才进入 production overlay、Rust/IPC/Desktop/schema 扩展；
4. 继续保持 neutral-only 事件不因 style 扩展而被间接开放。
