# Phase 2：第一方程序化音效引擎与 CLI

## 1. 目标

开发真正属于 Timbre 的本地、可复现、可测试音效生成内核。它不是 ChipTone 包装器，也不是一个通过换参数冒充多风格的全能振荡器。

## 2. 代码结构

建议：

- `crates/sfx-procedural-domain`：score、参数、相位审计；
- `crates/sfx-procedural-engine`：独立 renderer 实现；
- `crates/sfx-procedural-cli`：安全 CLI 与 receipt；
- `schemas/sfx/procedural-*.schema.json`：每个机制独立 schema；
- `tools/sfx/`：只放开发期 fixture/build helper，不承担生产 authority。

CLI 采用 `render --request <managed-json> --output <staging-wav> --receipt <staging-json>`。不接收 shell 字符串、任意代码、网络 URL 或外部插件。

## 3. 机制路线与 MVP 选择

以下三族是长期路线，不是同批交付承诺。Phase 2A 根据 current theme status、event brief 与 `next_authorized_action` 只选择一个合法机制；如果当前没有允许生成的 event/theme，就先停在 reference/ontology/material research，不能为了测试 CLI 随便选一个事件。

### 3.1 带限数字事件

面向明确的数字/复古交互瞬态。使用相位连续振荡、带限谐波、受控噪声与事件专属包络。禁止通用“激光”sweep preset；频率运动必须对应 score 中的状态变化。

### 3.2 接触—模态响体

面向木、瓷、玻璃、金属等接触与同一物体衰减。接触激励、模态频率/阻尼、辐射和空间分开建模；两阶段必须共享同一物体状态，避免“敲一下再加一段 bell”。

### 3.3 连续机械状态

面向按钮、卡扣、膜片、弹簧、拨片等连续状态转移。状态积分和辐射输出分离；相位转换必须来自同一状态模型。

每个 renderer 有独立 source hash、score source kind、参数域和机器审计；不得只通过 preset ID 区分。

Phase 2B 的其余机制只有在首个纵切得到 Q1 人耳结论后才进入。若 Q1 是 wrong causal logic、same-family 或 architecture failure，先返回 score/engine research；不得同时铺开另外两族来增加候选数量。

## 4. 确定性与输出

- 固定 seed 或 `seed:null` 的确定性无随机实现；
- 48 kHz、PCM24、mono/stereo 明确；
- 整数 frame 计时；
- 同平台同 closure 重跑必须 byte-identical；
- 不做 loudness normalization；
- renderer 输出 engine-native raw 和相位/辐射 receipt；
- 后续 delivery-safety processing 创建新 artifact。

## 5. 机器门禁

门禁只验证：

- score/renderer/engine source hash 一致；
- phase 数量、时间范围、连续状态和 energy transfer；
- 非静音、无削波、边界、有效时长、DC、采样格式；
- declared onset 与实测 onset 在容差内；
- 多 phase 时没有缺失必要阶段或额外独立撞击。

任何门禁都不能输出“好听”“商用”“像魔法”。

## 6. 首个纵切

只选择一个冻结系统事件和一个机制，完成：Catalog/root target → 现有 system event score → Rust `SystemInteractionCandidatePipeline` → 第一方 renderer → receipt → managed artifact → 现有 blind review pack。

技术 package 完成后形成 Q1 停点。用户授权 G5 时立即复用 Phase 8/existing system authority 启动一次 exact review；pass/reject 都由原 authority 持久化，Phase 2 自己不写资格。用户不授权时只结束为 `first_party_vertical_technical_complete_review_pending`。不得为取得 pass 自动换 seed或补另一机制。

## 7. clean-room 边界

- 不反编译/反射/抓取 ChipTone、GameSynth、DSP 或 Krotos；
- 不复制其 UI、preset 名称、参数表或文件格式；
- 只使用公开学术/通用 DSP 知识和项目自有设计合同；
- 每个外部学习来源记录 licence、source hash、learned concepts 与 forbidden copying；
- 若加入第三方源码依赖，先过独立 license intake。

## 8. 完成标准

- MVP 只要求被选择的一种机制有严格 score fixture 和 byte-stable renderer test；
- CLI 在断网环境运行；
- 错 schema、错 hash、越界路径、重复执行与源码漂移 fail closed；
- 至少一条真实 WAV 完成技术闭包并可供人工试听；
- review package 已准备；若 G5 已授权则保存一份 exact Q1 响应，否则明确 review pending；
- 其余两种机制保持 backlog；只有 Q1 没有触发当前 architecture/topology 的停止规则且用户明确授权扩展，或用户另行授权不用于增加候选的 engineering-only 研究，才可开发。
