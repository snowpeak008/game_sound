# Batch 3 Repair-02 实现报告：Desktop nested wire 与 MCP capability oracle

日期：2026-08-10

执行者：原 Batch 3 实现 Agent

状态：完成实现与规定回归；**不作自我 PASS 判定，等待同一独立审查者第三次只读复验。**

## 1. 范围与冻结边界

本轮只关闭第二审的两个 P2：

- Desktop route-overview parser 接受完整、严格、有界的 non-null nested camelCase wire，同时继续拒绝畸形输入；
- MCP accepted-path execution test authority 与 capability overview authority 分离。

未修改 production application、IPC、MCP/Desktop composition、public v2 DTO/default、route resolver、ModelPack v1 或 execution admission。当前七个公开 Expert profile 仍为 `lmThinking=true` 且全部 blocked；guarded、section、layer 仍全部 blocked。没有新增 route 或启用 non-none reference。

共享 worktree 原本已有大量 dirty/untracked 内容；本轮未 reset、删除或覆盖这些内容，也未读取或修改 `outputs/**`、`evidence/**`、`offline-cache/**`、`workers/**`。

## 2. RED → GREEN

| Finding | 固化 RED | GREEN 结果 |
| --- | --- | --- |
| Desktop 拒绝合法 nested camelCase | 新 runtime golden 保持所有 public route blocked，同时提供合法 layer/section `renderTarget`、lead vocal、advanced/key/time 对象；旧 parser 返回 `MUSIC_ROUTE_OVERVIEW_INVALID`（9 pass / 1 fail）。 | Desktop 10/10；完整 non-null golden 和 current all-null matrix 都接受，snake/unknown/missing/null/float/range/cross-field 反例均拒绝。 |
| MCP test LM authority 污染 capability | capability test 期望 generic/public blocked，实际返回 ready；静态 test 发现 stdio helper 使用 `with_music_route_overview` 安装 test-only resolver。 | stdio helper 不再 override overview；accepted execution 仍由独立 `TestRouteResolver` 闭合。capability 使用 constructor 的 conservative unavailable authority，七 public、三 guarded、section、layer 全 blocked。 |

## 3. 实现说明

### 3.1 Desktop exact nested parser

`apps/desktop/src/ipc/route-overview.ts` 将 wire shape 与 current public blocked matrix 校验分层：

- 复用 `generation.ts` 的 frozen DTO/types，建立 route-overview 的 `RenderTarget`、`VocalPerformance`、`AdvancedControls`、`KeySignature`、`TimeSignature` 有界类型；
- nested object 全部 exact-key；不以宽泛 `Record<string, unknown>` 直接放行；
- `sectionId` 使用冻结的 ASCII pattern/长度，role、vocal presence/delivery/priority、tonic/mode、time denominator 均为有限枚举；
- `steps=1..200`、`guidanceMilli=0..30000`、`bpm=null|30..300`、time numerator `1..16`，所有数值必须为整数；
- instrumental 必须 `delivery=null + foregroundPriority=none`；lead vocal/duet 必须有 frozen delivery 与 non-none priority；
- non-null render target 必须与 section/layer role 条件一致，full-song 不接受 target；current blocked/unavailable 的 null target 仍兼容；
- non-null advanced controls 只允许 advanced projection，nested `lmThinking` 必须与 entry 一致，vocal advanced 必须为 true；current blocked/unavailable 的 null controls 仍兼容；
- public matrix 校验仍单独要求七 Expert、三 guarded、section、layer 全 blocked，因此合法 nested shape 不能放行 future-ready public state。

Desktop runtime golden 与 IPC/MCP 现有 serializer golden 使用同一组逐字段值：

```json
{
  "renderTarget": { "sectionId": "chorus_1", "role": "harmony" },
  "vocalPerformance": { "presence": "lead_vocal", "delivery": "clear", "foregroundPriority": "high" },
  "advancedControls": {
    "steps": 64,
    "guidanceMilli": 8000,
    "bpm": 112,
    "keySignature": { "tonic": "D", "mode": "minor" },
    "timeSignature": { "numerator": 4, "denominator": 4 },
    "lmThinking": true
  }
}
```

测试另覆盖 section role-null 正例、nullable BPM/key、nested extra/missing、危险 section ID、错误 render/vocal 组合、浮点/越界、错误 key/time 与所有 snake_case 注入。

### 3.2 MCP execution authority 与 overview authority 分离

`crates/mcp-server/tests/stdio_protocol.rs` 中：

- `test_execution_admission()` 继续单独使用完整、validator-closed、显式 test-only LM evidence 的 `TestRouteResolver`，因此 accepted-path、outbox、restart、idempotency 与 50×8 压力语义没有被删减；
- `test_server()`、model-runtime helper 与 prompt-writer helper 不再调用 `with_music_route_overview`，capability overview 保留 `McpServer::new_with_music_entry` 的 `UnavailableMusicRouteOverview` 默认权威；
- capability runtime golden 要求 generic 为 `internal_only + blocked`，七 public Expert 均 `blocked + lmThinking=true`，三 guarded、section、layer 均 blocked；test-only LM evidence 与 dependency fingerprint 均不出现在 capability 输出；
- 静态断言确认 stdio test composition 不含 live overview override，release source 不含 `TestRouteResolver`，且 production 仍固定 `ModelPackArrangementRouteResolver` 与 `MusicRouteOverviewService::new(route_resolver)`。

production MCP 文件未修改。

## 4. 本轮修改文件

- `apps/desktop/src/ipc/route-overview.ts`
- `tests/js/desktop-model-runtime-status.test.mjs`
- `crates/mcp-server/tests/stdio_protocol.rs`
- 本报告

## 5. 回归记录

以下规定命令均在离线 workspace 执行并通过：

```text
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-domain --locked --offline                 # 13 passed
cargo test -p timbre-application --locked --offline            # 107 + 7 passed
cargo test -p timbre-infrastructure --locked --offline         # 104 + 4 + 4 passed; GPU E2E ignored
cargo test -p timbre-ipc --locked --offline                     # 12 passed
cargo test -p timbre-mcp-server --locked --offline              # 4 + 16 passed
cargo test --workspace --locked --offline                       # passed
node --test tests/js/desktop-model-runtime-status.test.mjs      # 10 passed
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs  # 23 passed
npm.cmd run check:workspace                                     # passed
npm.cmd test                                                     # 311 passed, 1 skipped
npm.cmd run build --workspace apps/desktop                       # passed
git diff --check -- crates/application crates/domain crates/infrastructure crates/ipc crates/mcp-server apps/desktop schemas tests plan/pop-arrangement-quality
```

额外 scoped audit 检查了本轮 tracked/untracked 文件的 trailing whitespace、stdio test overview override 与 production composition。test source 中没有 `with_music_route_overview`/live overview service；production source 仍只显示真实 ModelPack resolver composition。

系统 temp 外部 harness `C:\Users\admin\AppData\Local\Temp\timbre-batch3-repair01-harness-20260810\run-repair01-harness.ps1` 在最终内容上重跑并输出 `HARNESS: PASS`。它覆盖：

- Repair-01 pure-projection tamper、canonical fingerprint、Rust → Ajv → raw；
- malformed resolver 的 media/persist/dispatch=0；
- pre-spawn mutation、restart same logical job、100 并发恢复；
- IPC/MCP nested camelCase golden、MCP observed blocked capability matrix；
- Desktop current/full-non-null/negative nested matrix。

MCP package test同时保留 50×8 accepted-path pressure 与 outbox/idempotency 覆盖。

环境限制：SA3 GPU E2E 1 项按合同 `ignored`；`npm.cmd test` 中 1 项 symlink fixture 因 Windows `EPERM` `skipped`。Rust symlink 用例保持其 Windows privilege 不可用时的内部显式 skip 分支，junction/reparse 拒绝测试通过。未联网，未主动启动真实 ModelPack、ACE、sfizz、worker、GPU、FFmpeg 或处理用户音频；只执行任务书要求的离线测试 fixture。

## 6. 交接

本报告写入后停止文件写入。请由同一独立审查者按 Repair-02 brief 做第三次只读复验；本实现者不对 Batch 3 作 PASS 裁决。
