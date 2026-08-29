# Batch 0 独立验收任务书

## 1. 角色

你是独立 reviewer，不是原实现者。先只读审查和运行测试，不修改文件。目标是判断 Batch 0 是否可以作为后续 Rust/Application 实现的冻结合同；发现问题必须给出严重级别、复现和最小修复建议。

## 2. 必读

1. `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`
2. `plan/pop-arrangement-quality/00-development-plan.md`
3. `plan/pop-arrangement-quality/BATCH0-contract-freeze-brief.md`
4. Batch 0 新增的 ADR、schemas、tests/fixtures
5. 相关既有 v1 schemas、ProjectDocument schema、Prompt Writer 合同

## 3. 审查重点

### P0/P1 红线

- 简单或高级可通过 schema 获得 candidate-only、section/layer 或 intentional minimal。
- 专家 guarded 可以使用 section/layer，或非专家可以使用 intentional minimal。
- MCP/外部请求能传路径、URL、命令、worker、SFZ 或任意 instrument ID。
- AI/机器能构造 human accepted/source-quality-90。
- ProjectDocument SSOT、48 kHz frame 或 Prompt Writer text-only 边界被破坏。
- 新 schema 放宽/改写现有 v1 语义，或旧音乐 payload 能被 v2 静默接受。

### P1/P2 完整性

- 七个风格族缺失或只是无约束字符串。
- 六个 section 角色不完整，角色进入退出/密度/非响度 contrast/vocal space/transition/motif/observable evidence 未冻结。
- 质量策略与渲染范围仍被混为一个字段。
- 抽卡 lineage 不能表达新 attempt/seed/父 hash/用户跳过/接受。
- `human_accepted_with_proxy_warning` 不要求 warning，或普通 accepted 不要求 human + full listening。
- schema 与 fixtures/tests 不一致；`$ref` 只能在特定 cwd 偶然工作。
- unknown fields、safe integer、array/text limits、安全 ID/path 边界不足。
- ADR 未明确 JSON Schema 无法表达的跨 section 不变量由后续 Rust validator fail-closed 承担。

## 4. 必跑验证

```powershell
npm.cmd run check:workspace
npm.cmd test
git diff --check -- docs/adr schemas/music tests/js tests/fixtures
```

另外使用真实 Ajv/项目测试 helper 对关键正反例做独立复验，不只相信原作者测试名称。不得修改 fixtures 来让测试通过。

## 5. 输出格式

1. 结论：`PASS` 或 `FAIL`。
2. Findings：按 P0/P1/P2，给文件、行号、可复现 payload/命令、影响、最小修复。
3. 测试命令与结果，包括 skipped/ignored。
4. 禁止区域与工作树范围确认。
5. 若 PASS，列出仍明确留给 Batch 1 Rust validator 的跨字段不变量，避免把“schema pass”误写成全部安全完成。

不要因“以后 Rust 会校验”而放过本可由 schema 条件或边界表达的问题。
