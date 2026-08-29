# Batch 1 Repair-02 实现报告

> 实现者：原 Batch 1 application compiler 子 Agent。
> 状态：实现者已完成并交独立 reviewer，不自判 PASS。

## 1. 核心修复

### 1.1 ProjectDocument 跨实例/进程 CAS

- production `ProjectDocumentStore` 使用 Rust 1.96 标准库 `File::lock()` 的 OS-backed 排他锁；
- lock file 是 canonical ProjectDocument 相邻的稳定 `.lock` 文件，事务结束不删除；
- 同一锁覆盖 recovery、read、revision compare、temp/backup/replace、post-commit verification 和 cleanup；
- 拒绝 `..`、symlink/reparse、special file 及非 canonical alias；
- recovery 先验证 promoted document，不因无效新文件丢弃有效 backup。

新增跨进程 integration tests：

- 两个独立实例 500 轮，每轮 exactly one `Applied` + one `Conflict`；
- 两进程 100 轮，同样精确结果，0 `StorageError`、0 data loss；
- loser 用 Conflict current 合并重试，两个 extension 都保留；
- child 持锁后 `process::exit` 的 crash-window、backup/temp recovery、intermediate-state blocking load；
- generation checkpoint 与真实 arrangement use case 使用独立 store 竞争，重启后两个 known extension 存在且 revision 单调。

### 1.2 v1 JCS 与 safe integer

- v1 source canonicalization 冻结为 `rfc8785-jcs-1.0.0`；
- 实现 ECMAScript number output、`-0`、指数符号/前导零、UTF-16 code-unit key sort、JSON string escaping 与 UTF-8；
- 固化 RFC 8785 Appendix B、same-length tie、`1e-6/1e21` 两侧、min subnormal、max finite；
- 独立 Node differential 覆盖 1,000,000 个 finite IEEE-754 bit patterns，全部一致；
- schema-valid PX-084 边界 canonical bytes 相同，SHA-256 为 `a43a6303c72ede043203f257ff288576a2570dc18a8fae027fe079927d8c7459`；
- v1 `seed_base` schema/Rust 上限统一为 `9007199254740991`，Node 测试覆盖 max-1/max/max+1。

## 2. 先红后绿

实现前已固化并确认：

- 旧 JCS 将 `0.000001` 输出为 `1e-6`；
- 两个独立 store 首轮竞争出现 staging `StorageError`。

修复后上述复现转绿。

## 3. 验证结果

- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`：PASS；
- `cargo test --workspace --locked --offline`：0 fail，1 existing GPU E2E ignored；
  - application 93/93；
  - domain 13/13；
  - infrastructure 91 unit + 4 process + 4 restart；
  - IPC 7/7；
  - MCP 5 unit + 8 integration；
- Batch0 Node 22/22；
- strict schema verifier 16/16；
- `npm run check:workspace`：2 manifests PASS；
- `npm test`：301 total，300 pass，1 skip，0 fail；
- scoped `git diff --check`：PASS；
- 外部 crate compile-fail 仍证明无裸 store `save`、敏感 disposition 无 public literal/Deserialize。

## 4. Skip 与范围

- GPU E2E 未运行；
- npm ModelPack symlink 因 Windows `EPERM` skip；
- Rust symlink/reparse fixture 在权限错误 1314 时显式提前返回，traversal/special-file分支实际执行；
- 本轮只改 Repair-02 授权的 application/infrastructure/schema/tests文件；未改 production IPC wire、desktop、MCP、worker、model、audio、material、outputs/evidence或Cargo manifest；
- 未联网，未清理共享工作树无关改动。

