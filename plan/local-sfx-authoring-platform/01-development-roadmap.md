# Timbre 本地音效创作平台开发计划

> 本文件把 [00-complete-architecture-design.md](./00-complete-architecture-design.md) 转成可执行顺序。
>
> 状态：仅授权编写计划；未授权下载、购买、安装、激活、联网验证、渲染或训练。

## 1. 开发策略

采用“最薄合同 → 一条第一方 system 纵切 → 立即人耳判定 → 一条人工/自有 source → 最小组合器 → 产品入口”的关键路径。闭源自动化和开放 benchmark 是可选轨，不再夹在核心价值交付之前。任何阶段失败都必须停在自己的边界，不能通过临时脚本、网页自动化或模型 fallback 绕过。

开发仍分为十个编号文件，但只有核心轨是顺序阻塞；可选轨按用户授权独立进入：

| 顺序 | 轨道 | 文件 | 最小目标 | 是否阻塞核心 MVP |
|---:|---|---|---|---:|
| 0 | 核心 + 按需 | [02-phase-0-fact-license-installation-baseline.md](./02-phase-0-fact-license-installation-baseline.md) | 先冻结仓库/第一方事实；第三方只在进入对应轨前 JIT 冻结 | 是（仅 0A） |
| 1 | 核心 | [03-phase-1-contracts-engine-registry.md](./03-phase-1-contracts-engine-registry.md) | 只实现纵切需要的 Tranche A 合同 | 是 |
| 2 | 核心 | [04-phase-2-first-party-procedural-engine-cli.md](./04-phase-2-first-party-procedural-engine-cli.md) | 一个事件 × 一个机制 × 一个 renderer × 一次 exact review | 是 |
| 3 | 核心 | [05-phase-3-manual-authoring-intake.md](./05-phase-3-manual-authoring-intake.md) | 导入自有/合法本地音频并完成 normalization closure | 是 |
| 4 | 可选 | [06-phase-4-gamesynth-local-adapter.md](./06-phase-4-gamesynth-local-adapter.md) | 在合法安装后做一个有界本地 render；否则诚实 blocked | 否 |
| 5 | 可选 | [07-phase-5-uisfx-local-benchmark.md](./07-phase-5-uisfx-local-benchmark.md) | 只对一个已存在目标事件做 2–4 项 benchmark | 否 |
| 6 | 核心 | [08-phase-6-layer-graph-processing-workbench.md](./08-phase-6-layer-graph-processing-workbench.md) | source eligibility + 1–4 层最小组合器 | 是 |
| 7 | 核心 | [09-phase-7-desktop-local-orchestration.md](./09-phase-7-desktop-local-orchestration.md) | 三个最小工作区 + 私有 IPC；公开 MCP 延后 | 是 |
| 8 | 横切核心 | [10-phase-8-listening-qualification.md](./10-phase-8-listening-qualification.md) | 在 Q1/Q2 即时复用，不等待全部平台完成 | 是 |
| 9 | 核心/扩展分账 | [11-phase-9-e2e-hardening.md](./11-phase-9-e2e-hardening.md) | 先验收 core profile，再分别验收可选轨 | 是（core profile） |

横向验收见 [12-validation-matrix-and-acceptance.md](./12-validation-matrix-and-acceptance.md)，需要用户或外部权限的停点见 [13-decision-gates-and-authorization.md](./13-decision-gates-and-authorization.md)。

## 2. 里程碑

### M0：事实可相信

Phase 0A 完成：当前仓库、现有 authority、第一方实现边界和本机基础事实可相信。第三方对象只保存足以判定 `not_selected | missing | requires_jit_intake` 的最小记录；选择该轨时才执行 Phase 0B exact intake。没有必要为尚未选择的软件先做完整 DLL/runtime closure。

### M1：第一方闭环成立

Phase 1A–2 完成。一条现有 authority 允许开发的 system event 能通过一个第一方 renderer 在断网环境生成确定性 48 kHz PCM24、留下完整 receipt，并在 G5 授权后立即得到一次 exact 人耳结论。reject 也算闭环完成，但会阻断同机制扩展。

### M2：本地来源与最小组合成立

Phase 3 与 Phase 6 MVP 完成：

- 一个用户自有、自己录制或合法工具导出的 real non-system source；
- normalization、rights、source eligibility 与 1–4 层组合 closure；
- 一个 final composition exact review，或明确停在 source/mechanics 阻断点。

GameSynth 与 UI SFX 不属于 M2 前置条件。这样用户无需先购买软件或下载外部仓库，也能验证本地平台是否真的有用。

### M3：综合处理分级成立

Phase 6–7 完成。工程完成状态分三档：

- `general_compositor_mechanics_complete`：fixture 只证明层图、处理与持久化机制，不代表真实来源已接入；
- `core_single_source_integration_complete`：至少一个真实的非-system general/game source 已取得 `usableAsLayer=true`，并完成层图、处理和持久化；
- `multi_source_integration_complete`：至少两个不同 source kind 的真实音频进入同一因果层图。

第一方完整 system cue 只能完成 system renderer/internal-graph 工程闭环，不计为 general compositor source。缺少合法的非-system source 时，Phase 6 必须停在 mechanics 档；fixture 不能满足任一真实 integration 档。

### M4：可选多引擎轨成立

用户选择的 Phase 4/5 轨分别完成或诚实阻断。GameSynth、UI SFX、Tsugi/Krotos 任一缺失都不反向否定核心 MVP。

### M5：质量资格成立

Phase 8 是横切 gate，不是最后才执行的阶段。资格与 integration tier 正交：`qualifiedExactCellCount=0..n`。Q1 在首条第一方 system candidate 后执行；Q2 在首个 composition master 后执行。一个事件通过不外推整套主题，一个引擎通过不外推所有声音。

### M6：开发验收成立

Phase 9 和横向矩阵完成。源码开发阶段可交付；安装包、签名、分发和正式 release 仍属于后续授权。

## 3. 依赖图

```text
Phase 0A -> Phase 1A -> Phase 2A -> Q1 exact system review
                 |
                 +-> Phase 1B -> Phase 3 -> Phase 6A/6B -> Q2 final review
                                                        -> Phase 7 -> Phase 9 core

Optional: Phase 0B(GameSynth) -> Phase 4 -> Phase 9 adapter profile
Optional: Phase 0B(UI SFX)    -> Phase 5 -> comparison evidence only
Deferred after Q1: Phase 2B additional first-party mechanism families
```

Q1 不等待 Desktop、GameSynth 或组合器。若用户判定 wrong causal logic、same-family 或 architecture failure，立即按 Phase 8 stop rule 返回 score/engine research，不继续铺开其余两类 renderer。Phase 6A 实现独立 layer-eligibility gate；完整 system cue 仍禁止作为 general/game layer。

## 4. 每阶段统一交付格式

每个阶段只产出与本阶段实际跨越的边界相关的内容：

1. 一个冻结的 stage brief 与明确 non-goals；
2. 只有现有合同无法表达已证明 gap 时才新增 strict schema/typed contract；
3. 只有跨进程/owner 边界时才新增 port/adapter；
4. focused 测试只运行实际涉及的语言；public cross-language contract 才要求 Rust/Node/Python oracle；
5. 实施报告，记录真实完成项、失败项和 authority；
6. milestone 或高风险权利/authority 变更做独立审查；普通内部小批不强制每次双审；
7. session history 与当前状态更新；
8. `git diff --check`、format/check 和适度 workspace 回归。

没有真实音频的阶段不得用 fixture 冒充 end-to-end。没有许可证的工具不得以 fake adapter 证明 production 可用。

## 5. 编号与分批原则

本目录定义逻辑阶段，不抢占现有 Batch 80–88 的历史编号。实际实施时从当时仓库下一空闲 Batch 号开始，每个逻辑 Phase 可拆成若干 Batch：

- A：合同和测试；
- B：实现；
- C：真实运行/人工听审；
- D：独立审查与修复。

一批只解决一个可验证问题。禁止在同批同时下载工具、改变合同、生成候选、人工验收和晋级生产。

## 6. 总体验收门槛

核心 MVP 的验收只要求：

- 所有运行时音频均在本地生成或从用户本地合法工具显式导入；
- 第一方 CLI 没有对 ChipTone/商业工具的逆向依赖；
- 一个工具缺失不会让系统自动切换到另一个生成器；
- 每个音频原件与派生物可通过 SHA、frames、算法和来源重建谱系；
- 1–4 层 composition 的每层有 phase 和 causal role；
- ProjectDocument 重启后保持唯一事实；
- 人工 reject 能永久阻止同字节重新包装；
- 权利未知的资产不进项目交付、不进声音库、不进训练集；
- 最终报告明确 `qualifiedExactCellCount`，允许为 0。

完整多引擎档再额外要求：被用户选择的 GameSynth/UI SFX/商业人工工具各自完成或诚实阻断、至少两个真实 source kind、扩展处理器和 16 层性能证据。未选择的可选轨不计缺陷。

## 7. 预算原则

计划不预先承诺购买任何软件。按以下 batch timebox 控制前期投入：

- Phase 0A：1 个只读 Batch；
- Phase 1A：1 个合同 Batch；
- Phase 2A：最多 2 个实现/architecture attempt，随后必须 Q1；
- Phase 3 + Phase 6 MVP：2–3 个 Batch；
- 每个可选 adapter 单独申请预算，不能占用核心 timebox；
- 高级 processor/16 层扩展只有 Q1 或 Q2 出现 solid/high 信号后才进入。

另形成三张独立预算：

- 开发工时与测试预算；
- 可选第三方许可预算；
- 人工试听和参考资产预算。

当多个方案质量证据并列时，不能由 Agent 因价格或个人偏好单选。应保留并列者，向用户申请预算或缩小明确范围。

## 8. 当前起点

- 本仓库已有 ProjectDocument、SFX provider、review、postproduction、48 kHz WAV QA 与系统音效合同，可复用但需版本化扩展；
- 当前现行系统音效没有完整合格主题，不能把历史机器通过当成平台质量起点；
- SA3 Medium/Small-SFX 的 UI/魔法盲听结果不足以支持继续 Prompt 迭代；本计划不恢复该路线；
- GameSynth、Tsugi DSP、Krotos、外部 UI SFX 尚未作为本地 provider 完成当前仓库 intake；
- 第一方 clean-room CLI 尚未建立；当前最小目标是一个机制的真实纵切，不是同时完成三个引擎族。
