# Batch 0 子 Agent 任务书：编曲与质量合同冻结

## 1. 任务目标

只实现计划 `00-development-plan.md` 的 Batch 0：以严格 JSON Schema、ADR 和离线 schema 回归测试冻结音乐生成 v2 合同。不得进入 Rust/TS/worker/UI/MCP 生产实现，不得生成或改写音频。

## 2. 必读顺序

1. `AGENTS.md`
2. `AI_README.md`
3. `knowledge/ai_memory/INDEX.md`
4. `plan/pop-arrangement-quality/00-development-plan.md`
5. `.claude/plans/music-quality-optimization-v1.md`
6. 现有 `schemas/music/music-design-plan.v1.schema.json`、`music-plan-quality-report.v1.schema.json`、质量 review/remediation schemas
7. `schemas/project/project-document.v1.schema.json` 和现有 schema 测试惯例

## 3. 冻结决策

### 3.1 正交维度

- `quality_policy`: `arrangement_guarded | candidate_only`
- `render_scope`: `full_song | section | layer`
- 持久化/schema 使用 `snake_case`；未来 IPC/MCP wire 显式映射到 `camelCase`。

### 3.2 模式权限（schema 必须用条件约束锁定）

- `simple`: 仅 `arrangement_guarded + full_song`，仅 balanced，不能 intentional minimal。
- `advanced`: 仅 `arrangement_guarded + full_song`，仅 balanced，不能 intentional minimal。
- `expert`:
  - `candidate_only + full_song/section/layer`；
  - 或 `arrangement_guarded + full_song`；
  - 唯一允许 `intentional_minimal_v1` 的模式。
- MCP 是 transport，不是可绕过上述权限的新模式；v2 request 必须声明 `product_mode`。

### 3.3 首批风格

使用可扩展的 `style_profile_id`，首批严格枚举：

- `rock-balanced-v1`
- `rnb-balanced-v1`
- `folk-balanced-v1`
- `rap-balanced-v1`
- `edm-balanced-v1`
- `mainstream-pop-balanced-v1`
- `pop-ballad-balanced-v1`

极简是独立密度轴 `density_profile_id=intentional-minimal-v1`，不是第八个风格；balanced 使用 `balanced-v1`。这样专家可在任一已支持风格上显式极简，简单/高级仍由条件约束锁死 balanced。

### 3.4 本地角色合同

每个 section 必须显式包含：

- `rhythm`
- `bass`
- `harmony`
- `motif_countermelody`
- `texture_space`
- `transition_fill`

每个角色至少有 `presence`（`absent | enter | continue | thin | exit`）、`activity`、`register`、`foreground_role` 和进入/退出方式。section 还必须有 48 kHz 整数 `start_frame/end_frame`、density band、active role floor/ceiling、非响度 `contrast_from_previous`、vocal space budget、transition windows、motif refs 和 expected observable evidence。

### 3.5 质量处置与抽卡

至少冻结：

- `planned`
- `rendered_pending_proxy`
- `proxy_rejected_needs_remediation`
- `proxy_inconclusive_pending_human_review`
- `proxy_passed_pending_human_review`
- `user_skipped_candidate`
- `human_accepted_for_project`
- `human_accepted_with_proxy_warning`
- `source_quality_90_candidate`

同一创作者可以在完整试听后接受普通项目候选；AI/机器不能成为 human reviewer。带 proxy 告警的接受必须使用 warning 状态。candidate lineage 必须支持新 seed/attempt、父 hash、旧候选不覆盖。

### 3.6 安全与事实源

- ProjectDocument 是 SSOT；合同只定义可嵌入 `timbre.music-arrangement` extension 的严格值。
- frame 范围遵守现有 safe integer 上限，section 连续/无重叠等跨字段不变量若 JSON Schema 无法完整表达，必须在 ADR 标明后续 Rust validator 责任，并为 schema 能表达的部分写测试。
- 外部请求不得接收路径、URL、worker、命令、SFZ 或任意 instrument ID。
- Prompt Writer 仍只能返回 prompt/lyrics 文本，不能成为参数控制器。
- 不在 schema 中硬编码本机 ModelPack ready；route readiness 是运行时事实。

## 4. 必须产出

1. 新 ADR：选择下一个未占用编号；记录渲染成功与质量通过分离、模式权限、Prompt Writer 边界、抽卡/人工边界、破坏性 v2 和 ProjectDocument SSOT。
2. `schemas/music/arrangement-intent.v1.schema.json`
3. `schemas/music/section-arrangement-plan.v1.schema.json`
4. `schemas/music/music-quality-disposition.v1.schema.json`
5. `schemas/music/music-generation-request.v2.schema.json`
6. `schemas/music/music-design-plan.v2.schema.json`
7. 复用现有 Node/Ajv 测试体系的新定向测试与最小有效夹具；不得复制一套新的 schema runner。

若 `$ref` 解析需要 schema registry，优先复用项目既有做法；不得为了省事放宽 `additionalProperties`。

## 5. 禁止范围

- 不修改 `outputs/**`、`.project-evidence/**`、既有音频、memory、plan 主文件。
- 不修改 Rust/TS/Python 生产代码、worker、MCP、IPC、桌面 UI。
- 不下载素材/模型，不联网，不运行 GPU。
- 不改写任何 v1 schema 的既有语义；新版本做加法。
- 不清理或覆盖共享脏工作树中的他人修改。

## 6. 测试要求

至少覆盖：

1. 每个新 schema 的最小有效样例。
2. unknown field、缺字段、非法 enum、超长文本、unsafe integer/frame、end<=start 可表达边界。
3. simple/advanced 对 candidate-only、section/layer、intentional minimal 的拒绝。
4. expert 对 candidate-only 三种 scope、guarded full-song、intentional minimal 的接受；expert guarded section/layer 的拒绝。
5. 七个 style profile 的接受和未知风格拒绝。
6. 六个 section 角色缺一即拒绝。
7. human accepted 状态必须有 `reviewer.kind=human`、`listened_complete=true`；机器/AI reviewer 拒绝。
8. `human_accepted_with_proxy_warning` 必须含 proxy warning；无警告拒绝。
9. source-quality-90 不得由普通单人接受样例伪造，使用现有 review 引用边界。
10. v2 request 不含路径/命令字段；旧音乐请求形状不能通过 v2 schema。

运行并报告：

```powershell
npm.cmd run check:workspace
npm.cmd test
git diff --check -- docs/adr schemas/music tests/js tests/fixtures
```

若全量测试失败，先判断是否为本任务引入；不得修改无关失败来“做绿”。

## 7. 回报格式

完成后必须报告：

- 实际改动文件；
- 关键 schema/ADR 决策；
- 运行命令与结果；
- 未能由 JSON Schema 表达、留给 Rust validator 的不变量；
- 共享工作树中观察到但未处理的无关变更；
- 禁止区域确认。
