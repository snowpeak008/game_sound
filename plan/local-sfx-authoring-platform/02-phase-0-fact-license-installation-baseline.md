# Phase 0：事实、许可与安装基线

## 1. 目标

在写任何适配器前，建立可复核事实，但避免为尚未选择的工具做昂贵 intake。此阶段只读，不下载、不安装、不登录、不接受 EULA、不启动许可证验证、不生成音频。

Phase 0 分成：

- **0A 核心基线**：只核当前仓库、现有 system authority、第一方 CLI 可复用代码、本机 OS/工具链和通用权利策略；这是 Phase 1 前置；
- **0B JIT adapter intake**：只有用户选择 GameSynth、Tsugi/Krotos 或 UI SFX 轨时，才对该 exact 产品/仓库冻结许可、文件清单和 runtime closure。未选择对象只写 `not_selected`，不扫描安装目录。

## 2. 必须调查的对象

| 对象 | 本阶段要回答的问题 |
|---|---|
| 第一方程序化引擎 | 仓库已有何种 renderer/DSP，可复用哪些安全和 WAV 基础 |
| GameSynth | 0A 仅记录官方入口/未选择状态；0B 才核安装、exact version、API 与 closure |
| DSP Fantasy/Sci-Fi/Motion/Action | 0A 仅记录 manual-only 策略；0B 才核用户实际持有产品 |
| Krotos | 0A 仅记录 manual-only/无破解；0B 才核 exact 产品与 DAW 依赖 |
| ChipTone | 只保留 reference-only 与 CC0 输出事实；不为核心下载 |
| UI SFX | 0B 才冻结 exact commit、依赖和被许可覆盖的目标 cue；不先 intake 全库 |
| Stable Audio 3 | 只引用现有 ModelPack/历史证据，不重新运行或下载 |

## 3. 计划产物

0A 只产出：

- `schemas/sfx/local-sfx-tool-fact.v1.schema.json`
- `schemas/sfx/qualification/local-sfx-tool-inventory.v1.json`
- `schemas/sfx/qualification/local-sfx-rights-matrix.v1.json`
- `plan/.../PHASE0A-local-core-fact-freeze-report.md`

选中 executable adapter 的 0B 才增加：

- `schemas/sfx/local-sfx-runtime-closure.v1.schema.json`
- `schemas/sfx/windows-os-module-trust-policy.v1.schema.json`
- `plan/.../PHASE0B-<adapter>-intake-report.md`

0A 事实记录只要求产品名、供应商、官方 URL、选择状态、已知许可/网络边界、最后核验时间和证据强度。`local-sfx-rights-matrix.v1.json` 在 0A 只是只读规划摘要，不是运行时 `SfxRightsDecisionV1`，不能给资产放行。只有 Phase 1B 的严格 rights schema、exact evidence bytes/hash 和 `SfxRightsPolicyPort` 才能产生可执行裁决。只有 0B 选中对象才要求安装根、文件 bytes/SHA、版本探测、exact license bytes、自动化证据与 runtime closure。

`local-sfx-runtime-closure.v1` 把两类信任边界分开：vendor/user-controlled closure 保存 executable、vendor DLL/plugin、配置、patch 及其 bytes/SHA；OS trust base 引用一个不可变 `windows-os-module-trust-policy.v1`。该 policy 保存 policy ID/version/canonical SHA、Windows build/architecture、允许的 canonical Windows roots、reparse/redirect 拒绝规则、文件 identity 重验、Microsoft embedded/catalog signature verifier、offline/cache-only revocation 模式和 servicing 重基线条件。任何 OS build/servicing 或 policy bytes 漂移都必须产生新 revision，不能静默沿用旧判断。

Phase 0 不启动进程，固定 `runtimeObservationStatus=not_observed_phase0`；它是必填枚举而不是自由文本。不得把静态清单写成已证明的运行时完整模块集合。

## 4. 权利矩阵

所有对象逐项填写：

- 能否安装到本机；
- 能否由个人用户自动调用；
- 能否在本地 server 使用；
- 能否公开提供生成服务；
- 能否把二进制或 patch 随 Timbre 分发；
- 能否把输出用于当前项目；
- 能否把输出卖成声音库；
- 能否把输出用于 ML 训练；
- 是否需要联网验证；
- 是否允许离线运行。

任何条件性允许还必须记录 source class、required notice/attribution、expiry、证据条款和 decision revision。`evaluation`、`source-development`、非商业/商业 final product、sound library、public service 与 ML training 分项判断，不能合并成一个 `projectUse`。

未知项写 `unknown_fail_closed`，不能用“看起来可以”推断。

## 5. 核验步骤

1. 0A 对照官方页面与现有仓库证据，不使用第三方转载作为权威。
2. 仅对 0B selected 对象检查本机目录；只记录元数据，不复制闭源文件到仓库。
3. 仅对 selected executable 使用普通文件、大小、SHA-256、签名和版本资源检查。
4. 仅对 selected API adapter 冻结版本、命令列表和 localhost 默认地址；不连接服务。
5. 仅对 selected 开源库冻结 commit、tree、license 文件和 dependency lock；不安装依赖。
6. 将现有代码能力映射为 `reuse | extend | replace | historical_only`。
7. 对 selected GameSynth 等闭源进程只冻结 vendor/user-controlled 静态清单与 OS trust policy；明确动态模块观察要到真实运行阶段完成。

## 6. 完成标准

- inventory 中每个计划对象都有 `selected | not_selected | missing | requires_jit_intake` 记录；
- 只有 selected executable 对象必须有 static closure、exact `runtimeObservationStatus` 和适用 trust-policy SHA；
- 没有把“已下载”写成“已验证可运行”；
- 没有把“可用于项目”写成“可训练模型”；
- GameSynth 的 public service 与 ML 训练限制被显式阻断；
- DSP 的联网验证和声音库限制被显式记录；
- Krotos demo 不被视为生产输出来源；
- ChipTone 没有官方 CLI 证据时保持 `reference_only`；
- 所有 generation/qualification/production authority 为 false，`trainingIntakeAuthority=false` 且没有训练 route。

## 7. 停止规则

出现以下任一情况即结束对应对象的 intake，不尝试绕过：用户未选择该轨、许可证不清楚、需要破解、安装包来源不可信、EULA 禁止计划中的自动化、必须把服务公开、签名/哈希漂移、网络行为超出项目策略。单个 0B 对象停止不阻塞 0A 或核心 MVP。
