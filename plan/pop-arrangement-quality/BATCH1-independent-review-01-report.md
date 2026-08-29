# Batch 1 独立审查 01 报告

> 结论：**FAIL — P0=0，P1=2，P2=3**。
> 审查为只读；临时 harness 只位于系统临时目录，未联网、未运行模型/音频/GPU，未修改 `outputs/**` 或 `evidence/**`。

## P1

### P1.1 Dispatcher 失败后形成永久“已计划、未派发”记录

位置：`crates/application/src/music_arrangement.rs` 的 `PrepareAndSubmitMusicGeneration::prepare_and_submit`。

独立复现：CAS 已持久化 record 后，注入 dispatcher `enqueue` 失败；以新 use case 模拟重启后用同一 request 重试。结果：

```text
first_is_error=true dispatch_calls=1 revision=1 arrangement_extension=true restart_replay=true
```

重试命中 fingerprint 后直接返回 `idempotent_replay=true`，不再派发。planned candidate 可以永久没有 job，而调用方被告知重放成功。

最小修复：建立持久化 `dispatch_pending/accepted` outbox；dispatcher 以同一 submission/candidate ID 保证幂等；enqueue 失败或 enqueue 后未确认都可重投，成功后再 CAS 标记 accepted。覆盖 failure、restart、并发 retry、crash-between-enqueue-and-ack。

### P1.2 其他 crate 可构造并持久化 source-quality-90

位置：公开可变/可反序列化的 disposition、record、extension；通用 `ProjectDocument::set_extension` 与 store `save` 不验证已知 key。

独立复现：外部临时 crate 取得正常 planned record，将 public `current_quality_disposition` 改为结构完整的 `SourceQuality90Candidate`，序列化 extension，经公开 `set_extension + save` 写回：

```text
external_persisted_status=SourceQuality90Candidate
subsequent_submit_error=PROJECT_DOCUMENT_PERSISTENCE_FAILED
```

这既写入了未授权 90 分状态，也让后续提交被污染文档锁死。

最小修复：敏感 persisted/final 类型改为只读投影或内部 raw envelope + validated constructor/transition；私有字段但保留 public `Deserialize` 仍不够。已知 extension 必须在 ProjectDocument schema 与 Rust store 写入边界做强类型验证；限制裸 `save`/CAS 绕过。Batch 1 在 trusted resolver 未实现时只允许 planned 与派发 outbox 状态，不允许 source90/human final transition。

## P2

### P2.1 v1_unverified helper 同时 fail-open 与错拒合法 v1

- 畸形输入 `{"schema_version":"1.0.0","unknown_only":...}` 被接受；
- 仓库 PX-084 已 schema-valid、含正常小数的 v1 被 canonical hash 以“不允许浮点”拒绝；
- 现有单测还把未知字段被接受当作预期。

最小修复：严格 v1 DTO/schema + 语义验证；未知/缺失/错误 shape 拒绝；使用与 v1 `number` 合同一致且跨运行稳定的 canonical/hash。覆盖 PX-084、畸形、unknown、幂等与只读。

### P2.2 ProjectDocument schema 未约束已知 B1 extension

`schemas/project/project-document.v1.schema.json` 仍接受：

```json
"timbre.music-arrangement": {"schema_version":"1.0.0","records":"not-an-object"}
```

最小修复：新增严格 arrangement extension schema，并让 ProjectDocument 对该已知 key 显式 `$ref`；未知 extension 仍可保留既有扩展性。

### P2.3 MusicDesignPlan v2 BPM schema/Rust 不一致

schema 的 `bpm_start/end` 是 `number`，Rust 是 `u16`。`120.5` 被 Ajv 接受、Rust 拒绝。

冻结取舍：advanced request 已是整数 BPM，compiler 也只生成整数，因此把 v2 musical form BPM 收紧为 `integer`，保留 30..300，并更新 ADR/Batch0 回归。

## 不列缺陷

layer target 可以指向 section 中 `presence=absent` 的冻结角色。现有合同只要求 target 命中真实 compiled section 且 role 属于六角色，没有要求 active；因此不报 finding。后续 route 不能把 plan-only target 误称为已有执行音频。

## 其余通过证据

- 五 DTO Rust serialize → Ajv2020 strict 全部通过；
- required/null/unknown/casing/enum，以及外部 seed/attempt/worker/path/SFZ 控制字段均正确拒绝；
- 36 组模式矩阵 `accepted=10, mismatches=0`；
- vocal/advanced projection、reference admission、真实 section target 通过；
- 七 profile 每个 100 次确定性且 function/density/role signature 不同；
- 七 profile 在 64、480001、MAX_SAFE_FRAME 均连续闭合；
- 两个独立进程 canonical hash 相同；128 并发 local identity 唯一；
- 正常 CAS conflict、generation extension 合并和磁盘重启通过。

## 命令

全部 exit 0：

- `cargo fmt --all -- --check`；
- `cargo check --workspace --locked --offline`；
- domain 13 passed；application 79 passed；infrastructure project_document 5 passed；
- Batch0 Ajv 18 passed；
- workspace check；
- npm 295 passed、1 个 Windows symlink 权限 skip；
- scoped `git diff --check`。

修复两项 P1 时必须建立真正可恢复、可去重的持久投递闭环，不能只改错误文案。
