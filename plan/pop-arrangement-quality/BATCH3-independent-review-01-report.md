# Batch 3 路线能力与参考准入：独立复验 01

> 日期：2026-08-10  
> 审查者：不同于实现者的 Codex 5.6 Terra（max）子 Agent  
> 性质：只读、离线；未运行模型、GPU、worker、sfizz、FFmpeg 或真实音频  
> 裁决：**FAIL（P0=0，P1=2，P2=1）**

## 1. P1：ProjectDocument schema 遗漏必需 `execution_admission`

Rust 的 `InternalMusicSubmissionV1` 与 raw rehydrate 已把 `execution_admission` 作为必需私有事实；但 `schemas/project/timbre-music-arrangement-extension.v1.schema.json` 仍冻结在 Batch 2 形状。其 `internal_submission` 使用 `additionalProperties:false`，却既没有声明也没有 require `execution_admission`。

独立 Ajv/Node 检查结果：

```json
{"additionalProperties":false,"requiredExecutionAdmission":false,"propertyExecutionAdmission":false}
```

结果是：真实 Batch 3 Rust record 会在跨语言 schema 验证时因 unknown field 被拒；缺少 admission 的旧 record 却能先通过 schema，再到 Rust load 才失败。现有 JS fixture 仍是旧形状，未覆盖真实 Rust 持久化对象。

证据位置：

- `crates/application/src/music_arrangement.rs:3860-3889,5550-5552,5982-6003`
- `schemas/project/timbre-music-arrangement-extension.v1.schema.json:103-133`
- `tools/schema/validate-project-document.mjs:23-37`

影响：ProjectDocument SSOT 的 Rust/JSON Schema 合同不一致，违反 private、versioned、严格可验证 admission 与旧记录 schema 层 fail-closed 要求。

## 2. P1：production validator 接受语义不闭合的 `Ready`

`ArrangementRouteAssessmentV1::validate_against_request` 只检查完整有序的 component axis、SHA 外形与少数 Ready 字段，没有证明：

- 每个 `required_component` 的 evidence 都是 `Verified`；
- dependency fingerprint 由 request、依赖快照、evidence 与 required components 重算；
- supported scopes、limitations、blockers、candidate/guarded facts 与 route 的唯一纯投影一致。

系统临时 Rust harness 的独立结果：

```text
ready_with_required_component_unverified=true
ready_with_unbound_dependency_fingerprint=true
```

`true` 表示 production validator 接受了畸形 Ready。现有测试还通过手改当前 ACE assessment，把 timbre-only reference 改成 Ready、清 blocker、改 supported scope 与任意 fingerprint，同时保留 `REFERENCE_SCOPE_NONE_ONLY` limitation。

此外，`admit_pre_submit` 当前先读取 `is_ready()`，之后才调用完整 admission validator；畸形 trusted-port assessment 因此可能在结构验证前到达 reference path/hash 阶段。真实 Desktop/MCP production resolver 不生成该状态，所以不定 P0；但它破坏 component/fingerprint 闭包与 test authority 必须 validator-closed 的冻结合同，定 P1。

证据位置：

- `crates/application/src/route_capability.rs:438-486,590-596,675-682`
- `crates/application/src/execution_admission.rs:459-505,529-564`
- `crates/application/src/music_arrangement.rs:8313-8325`

## 3. P2：route overview 嵌套 vocal 字段泄漏 snake_case

IPC 外层 DTO 虽声明 camelCase，但直接嵌入 application `VocalPerformance`；MCP 也直接序列化该内部类型。实际 wire 为：

```json
{"delivery":null,"foreground_priority":"none","presence":"instrumental"}
```

Desktop parser 还显式接受 `foreground_priority`。这违反显式 camelCase mapper 合同，但不改变 route admission，定 P2。

证据位置：

- `crates/application/src/music_arrangement.rs:202-210`
- `crates/ipc/src/lib.rs:71-98,563-590`
- `crates/mcp-server/src/lib.rs:856-882`
- `apps/desktop/src/ipc/route-overview.ts:363-369`

## 4. 已独立确认通过

- Desktop/MCP production 固定真实 `ModelPackArrangementRouteResolver + FilesystemReferenceUsePolicy`；未发现 production bypass、`musicReady` 准入或 test resolver 进入 production composition。
- generic `lm=false` 只作为 internal substrate；七个 public Expert `lm=true`、全部 guarded、section、layer 均如实 blocked。
- 正常 production 主链的 pre-submit/pre-spawn、reference none 零 policy touch、route-blocked non-none 零 media read、strict wire 注入拒绝、Batch 1/2 durable replay/outbox/50×8 均通过。
- fmt、workspace check/test、五个 crate 定向测试、npm workspace/test、Desktop production build 与 scoped diff 均通过。首次 workspace test 受 60 秒上限中断，180 秒重跑通过。

环境限制：GPU SA3 E2E 按合同 ignored；Windows symlink 用例因 EPERM skip。外部 infrastructure 临时 crate 因离线解析到 yanked `num-bigint` 未能独立构建，未联网重试；根 workspace lockfile 下 infrastructure 全量测试通过。临时审查目录因执行策略阻止精确递归删除而保留在 `C:\Users\admin\AppData\Local\Temp\timbre-batch3-independent-harness-20260810`，不在仓库或产品数据根。

## 5. 裁决

Batch 3 当前不得标记 PASS，也不得据此开放任何 public music route。应由原实现者按 Repair-01 同时闭合 schema、route assessment 纯投影验证与 wire camelCase，再交同一审查者复验。

