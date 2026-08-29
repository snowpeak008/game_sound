# Batch 3 Repair-01：第二次独立复验报告

> 日期：2026-08-10  
> 审查者：首审同一 Codex 5.6 Terra（max）子 Agent  
> 性质：只读、离线  
> 裁决：**FAIL（P0=0，P1=0，P2=2）**

## 1. P2：Desktop 拒绝已冻结的合法 non-null 嵌套 camelCase wire

Repair-01 已在 IPC 与 MCP 冻结完整 nested golden，包括 non-null `renderTarget`、lead vocal、`advancedControls`、key/time signature；但 Desktop 仍把 vocal 固定为 instrumental/null/none，并把 render target 与 advanced controls 固定为 null。

独立 wire harness：

```text
CURRENT_CAMEL_MATRIX=accepted
ACE_LM_WIRE=ace_lm_1_7b
VALID_CAMEL_renderTarget=rejected:MUSIC_ROUTE_OVERVIEW_INVALID
VALID_CAMEL_vocalPerformance=rejected:MUSIC_ROUTE_OVERVIEW_INVALID
VALID_CAMEL_advancedControls=rejected:MUSIC_ROUTE_OVERVIEW_INVALID
SNAKE_INJECTION=rejected:MUSIC_ROUTE_OVERVIEW_INVALID
```

证据位置：

- `crates/ipc/src/lib.rs:1457-1504`
- `crates/mcp-server/src/lib.rs:1647-1691`
- `apps/desktop/src/ipc/route-overview.ts:47-50,63-66,258-302`
- `tests/js/desktop-model-runtime-status.test.mjs:223-300`

影响：当前 blocked matrix 安全，但同一 versioned wire 的三端 shape 不一致；后端一旦合法输出已经冻结的 non-null 字段，Desktop 会把整份 overview 判为畸形。

## 2. P2：MCP 测试把 test-only LM authority 固定成公开 capability ready

MCP accepted-path 测试的 `TestRouteResolver` 明示 generic runtime 与 `AceLm17B` 都 verified；同一测试把它安装到 capability overview，并断言七个 public Expert profile 全部 `ready && lmThinking=true`。

这违反：

- Amendment-03：当前七 profile 必须因 LM unverified 全部 blocked；
- Amendment-04：test-only accepted-path authority 不得进入 capability overview。

证据位置：

- `crates/mcp-server/tests/stdio_protocol.rs:65-90`
- `crates/mcp-server/tests/stdio_protocol.rs:618-624`
- `crates/mcp-server/tests/stdio_protocol.rs:1432-1435,1516-1518`

生产 Desktop/MCP composition 仍固定真实 resolver/policy，未受绕行，因此定 P2 而不是 production P1。

## 3. 首审 finding 已关闭

独立 Rust→Ajv→strict raw 与恶意 resolver harness 已证明：

- 真实 durable record 在 Rust、Ajv、raw 三层接受；缺 admission、旧五轴、unknown snapshot、坏 hash 与 snapshot/hash 协调篡改均 fail-closed。
- required evidence 降级、任意 fingerprint、scope/limitation/status/blocker/candidate/guarded 协调篡改都在 rights 后、`is_ready`/media/persist/dispatch/engine 前拒绝；media/persist/dispatch/engine 均为 0。
- assessment 由唯一 dependency snapshot 经同一 pure resolver exact 重算；overview 对 malformed assessment 回落 unavailable/blocked。
- `AceLm17B` wire 已显式冻结为 `ace_lm_1_7b`，snake_case 注入拒绝。

required/optional LM 集合重叠不立项：现有权威没有规定二者互斥；一个组件可同时是 ModelPack 可选能力槽与具体 route 的必需条件。LM limitation 也由同一 pure projection 生成，未发现独立矛盾。

## 4. 回归与限制

fmt/check、各 Rust package、workspace 全量、Batch 0 Node 23/23、workspace check、npm 309 pass/1 symlink skip、Desktop production build 与 scoped diff 均通过。SA3 GPU E2E 1 ignored；两项 Rust symlink 测试因 Windows 1314 内部 skip，npm symlink 因 EPERM skip，junction/reparse 拒绝真实通过。

未联网，未运行真实模型、GPU、worker、sfizz 或音频；未读取 `outputs/`、`evidence/`、`offline-cache/`。系统盘临时 target 曾空间不足，审查者只把本轮已核验临时编译目录移至 `D:\Temp` 后完成重跑，仓库未改。

## 5. 裁决

Batch 3 仍不得 PASS。原实现者按 Repair-02 关闭两个 P2 后，交同一审查者第三次复验。

