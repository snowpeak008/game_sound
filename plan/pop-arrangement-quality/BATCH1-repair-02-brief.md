# Batch 1 Repair-02 任务书：跨实例 ProjectDocument CAS 与 v1 跨语言 canonical 闭合

> 状态：由 Repair-01 独立复验发现 P1=1、P2=1 后派发。
> 执行者：原 Batch 1 子 Agent（Codex 5.6 Terra，max）。
> 本任务只修审查确认的问题及其必要回归，不扩展 Batch 2 UI/IPC/MCP/engine 功能。

## 1. 开始前必读

完整重读：

1. 根 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
2. `00-development-plan.md`、Batch 0 ADR/五 schema/修复任务书；
3. `BATCH1-application-compiler-brief.md`、`BATCH1-repair-01-brief.md`；
4. `BATCH1-independent-review-01-report.md` 与 `BATCH1-independent-review-02-report.md`；
5. 当前 `project_store.rs`、production `project_document_store.rs`、restart tests、`music_arrangement.rs`、v1 schema 与 Batch0/1 tests。

先把两项审查复现固化为失败测试，再修改实现。共享工作树仍有大量无关改动，不得清理、覆盖或回滚。

## 2. 允许范围

- `crates/infrastructure/src/project_document_store.rs` 与专用 integration tests；
- `crates/application/src/project_store.rs`：仅在 OS-lock/CAS error 合同确需最小调整时；
- `crates/application/src/music_arrangement.rs`：仅 v1 projection/canonical 与测试；
- `schemas/music/music-design-plan.v1.schema.json`；
- Batch0/1 Node tests、最小 cross-language fixture/harness；
- 必要的 Cargo manifest/lock 变更只在已有 offline dependency 无法满足且先报告后；优先使用当前 Rust 1.96 标准库，不联网引入 crate；
- 本批完成报告。

仍禁止 production IPC/MCP/desktop、worker、ModelPack、素材、模型、音频、`outputs/**`、`evidence/**`、打包和总控。不得运行 GPU/ACE/FFmpeg，不得联网。

## 3. P1 修复：真实跨实例/跨进程 CAS

### 3.1 不接受的方案

- 不接受继续依赖每实例 `Mutex`、composition 共享单一 `Arc` 或单实例 guard；
- 不接受只加进程内 static/global path mutex；它不能保护第二进程；
- 不接受 load 后解锁、compare/write 时再锁；同一事务必须覆盖 recover/read/compare/replace；
- 不接受出现竞争时返回 `StorageError` 代替 `Conflict(current)`；
- 不接受不同 store 生成不同 backup/lock 语义后靠概率避碰；
- 不接受禁用第二 store 构造或把公开 adapter 改成 panic 来隐藏合同缺陷。

### 3.2 推荐事务边界

为 canonical ProjectDocument path 使用稳定、相邻且不被每次提交删除的 lock file，并使用 OS-backed exclusive file lock。当前工具链为 Rust 1.96，优先使用标准库 `File` locking API；若平台行为不足，必须先提供证据再请求替代方案。

每次可能恢复或写入 ProjectDocument 的操作按以下顺序：

```text
validate managed root/path
  -> open/create stable regular lock file
  -> acquire OS exclusive lock (RAII)
  -> recover backup/temp if needed
  -> load + validate current ProjectDocument
  -> compare expected revision
  -> Conflict(validated current) OR write temp/backup/replace/cleanup
  -> validate committed result/revision
  -> release OS lock
```

要求：

- lock identity 来自规范化的同一 document path；两个独立 store 实例和两个进程必须命中同一 OS lock；
- lock file 必须位于受管 data root，逐级拒绝 symlink/reparse/special-file；不得把任意调用者路径变成 lock target；
- lock file 本身保持稳定，不在每次事务后 unlink，避免 inode/handle replacement 产生双锁窗口；
- `load()` 若可能执行 recovery，也必须持有相同事务锁；纯读不得观察半完成 backup/replace 生命周期；
- backup/temp 的创建、promotion、rollback、cleanup 全部在锁内；
- unlock 用 RAII，panic/error/child process exit 后 OS 能释放；不得依赖删除 lock file恢复；
- revision mismatch 返回 `Conflict` 并带当前 validated document；IO/validation 才是 Storage/Invalid；
- Applied 必须表示该 revision 的内容确实是本事务提交结果，不能两个 writers 同时 Applied revision 1；
- 原 CAS 有界重试、unknown extension 保留、known extension严格验证、dispatcher outbox语义不得回归。

### 3.3 必测并发/恢复矩阵

1. 两个独立 store 实例，同一文件、同 expected revision、各写不同 extension：至少 500 轮；每轮严格一个 Applied、一个 Conflict，0 both-Applied、0 StorageError。
2. loser 使用 Conflict(current) 合并自己的 extension 后 CAS 重试：最终 revision 2，两个 extension 都在。
3. 两个独立进程执行相同竞争：至少 100 轮；同样一个 Applied/一个 Conflict，0 data loss/StorageError。
4. 一个进程持锁后异常退出：下一进程可获得 OS lock，完成 recovery/CAS；无 stale lock delete 需求。
5. 两实例并发 generation checkpoint 与 arrangement pending：两个已知 extension 均保留，revision 单调。
6. backup 已存在、temp 已存在、写失败、replace 失败、读 validation fail 时，另一实例不能穿越锁观察或破坏中间态。
7. 相同 store 实例原 unit/restart tests 全部保留。

测试 helper 必须位于系统 temp 或专用 integration fixture；不得依赖固定 PID+时间戳命名。用 exclusive-create 或 OS 提供的真正唯一 temp root，所有发起后台写的测试等到终态后只清理自有路径。

## 4. P2 修复：v1 canonical JSON 跨语言冻结

### 4.1 单一规范

`V1UnverifiedMusicDesignProjection.source_canonical_sha256` 必须对 schema-valid v1 使用一个明确、版本化、跨 Rust/Node 字节相同的 JSON canonical serialization。采用 RFC 8785/JCS 的 I-JSON/ECMAScript 序列化语义，不能再以“Rust sorted JSON”或 `Number::to_string()` 偶然输出充当合同。

至少实现并测试：

- object key 按 UTF-16 code units 排序，而不是 Rust UTF-8/Unicode scalar偶然顺序；
- string 使用 JSON 必需转义，禁止可选 slash/ASCII escape差异，非法 surrogate 在解析阶段拒绝；
- finite number 使用 ECMAScript `NumberToString`/JCS 表示：`-0 -> 0`；最短 round-trip；小写 `e`；规范指数符号/前导零；在 `[1e-6,1e21)` 使用普通十进制，边界外使用科学计数；
- array 顺序保持，object 无 whitespace，UTF-8 编码；
- NaN/Infinity 不可能由 JSON 输入，任何内部非有限值仍 fail-closed；
- hash 为上述 canonical UTF-8 bytes 的 lowercase SHA-256。

可以在现有 serde_json/标准库之上实现专用 serializer；不得通过 production shell 调 Node，也不得联网引入未经锁定的新依赖。若声称 JCS，必须覆盖完整相关边界，不能只对 `1e-6` 写特例。

### 4.2 v1 数值域

v1 是 Rust/Node 共用 JSON 合同，`seed_base` 冻结为双方可精确表达的正整数：

```text
1 <= seed_base <= 9007199254740991
```

- schema 增加 maximum；
- Rust wire 可继续用 `u64`，但 semantic validator 必须再次执行同一 maximum；
- Node/Ajv 与 Rust 对 max、max+1 完全一致；
- 不用字符串 seed、BigInt 扩展或宽松 coercion更改冻结 v1 wire。

检查 v1 schema 中其余整数：若已有更小 maximum 则记录；若还有未受限且进入跨语言 identity 的整数，按同一 safe-integer规则闭合，不能只修 reviewer 点名字段。

### 4.3 必测 canonical 矩阵

以真实 schema-valid v1（包括 PX-084）由独立 Node 进程和 Rust production helper分别 canonical/hash，至少覆盖：

- `0`、`-0`、`0.0`；
- `1e-6`、`0.000001`、`1e-7`；
- `999999.999999` 等普通小数；
- `1e20`、`1e21` 及负值对应边界（在 schema允许字段选择有效值；serializer unit可测更广值）；
- 正/负指数、指数前导零输入的等值 canonical；
- safe integer max、max-1；schema/Rust均拒绝 max+1；
- ASCII、中文、组合字符、BMP/astral key排序与字符串转义；
- object 原始 key 顺序不同但 hash相同；数组顺序变化 hash不同；
- PX-084 仍接受、source plan原样保留、projection只读幂等；
- malformed/unknown/missing v1仍拒绝。

测试必须比较**canonical bytes和 hash**，不能只比较最终 DTO 成功/失败；Node 端使用明确的 JCS reference helper/固定实现，不把项目 Rust实现复制过去形成同错。

## 5. 原问题回归

必须再次证明：

- dispatcher failure/restart/crash window/100并发仅一个 logical job；
- source90 public literal/Deserialize/raw token/naked save旁路仍 compile-fail或load fail-closed；
- ProjectDocument exact remote ref、known strict/unknown extensible、records 1024/1025；
- BPM 120.5两端拒绝；七 profile、模式/vocal/advanced/reference/frame/hash tests 全绿；
- no persistence => no dispatcher；same request重放/不同 fingerprint冲突；
- IPC production wire未改，IPC只允许既有 test-store机械适配。

## 6. 规定命令

至少执行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-domain --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline project_document
cargo test -p timbre-ipc --locked --offline
cargo test --workspace --locked --offline
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- crates/application crates/infrastructure crates/ipc schemas/music schemas/project tests plan/pop-arrangement-quality
```

额外必须单独报告：

- 双实例 500 轮统计；
- 双进程 100 轮统计；
- Rust/Node canonical bytes/hash 边界矩阵；
- GPU/网络/素材测试未运行；
- 所有 skip 的具体原因。

## 7. 退出标准

- P1 复现变为稳定 exactly-one-Applied/one-Conflict，重试后无丢更新；
- 两进程与异常退出证明 OS-backed lock，而不是进程内偶然互斥；
- v1 schema/Rust/Ajv/JCS 对所有冻结边界一致；
- 首次 Repair-01 的两项 P1/三项 P2 无回归；
- 全量规定命令通过，scoped diff clean；
- 实现者不自判最终 PASS，交回同一独立 reviewer做第三次只读复验。

