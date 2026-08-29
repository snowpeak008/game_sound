# Batch 1 Repair-03 实现报告

> 实现者：原 Batch 1 application compiler 子 Agent  
> 状态：实现与规定验证已完成，交独立第四审；实现者不自判 PASS。

## 1. 修复范围与结论

本轮只关闭 Windows 稳定 `project-document.json.lock` 可在 transaction handle 存活时被 rename/delete/replace/recreate、从而分裂跨进程 CAS 互斥域的问题。未修改 JCS、arrangement compiler、schema、production IPC/wire、desktop、MCP、worker、model、material、audio、outputs 或 evidence。

生产修复如下：

- Windows lock 通过 `OpenOptionsExt::share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)` 打开；显式省略 `FILE_SHARE_DELETE`。合法 contender 仍可打开同一文件，并继续在 `File::lock()` 上排队。
- 稳定相邻 `.json.lock` 仍由 transaction RAII handle 持有到 recovery/read/revision compare/temp-backup-replace/verification/cleanup 全部结束，事务后只 unlock/drop，不删除 lock。
- 获得 OS lock 后、任何 ProjectDocument recovery/read/compare/write 前，从已锁 handle 取得 `(volume serial number, file index)`；再以相同 no-delete sharing、`create(false)` 重新打开 canonical lock path，并比较两侧文件身份。
- canonical path 不存在、不是普通非 reparse 文件、身份不可读取或身份不一致时，均返回 typed `ProjectDocumentStoreError` 并 fail-closed；原 transaction handle 在身份校验后仍保持存活，封闭后续替换窗口。
- crash/intermediate integration child 的手工 lock holder 也改成与 production 相同的 READ|WRITE/no DELETE sharing，未以默认 sharing 模拟生产。

## 2. Windows 文件身份 API 证据与依赖边界

当前工具链 Rust 1.96.1 下，尝试使用标准库 `std::os::windows::fs::MetadataExt::{volume_serial_number,file_index}` 会得到 `E0658: use of unstable library feature windows_by_handle`，因此无法以 stable std API读取所需身份。

按 Repair-03 书面授权，Windows target 直接固定：

```toml
winapi-util = "=0.1.11"
```

生产代码只使用该 crate 的安全 `Handle::from_file` 与 `file::information` wrapper，未手写 FFI。该版本已在本机 cache 与既有 `Cargo.lock` package entry 中，checksum 为 `c2a7b1c03c876122aa43f3020e6c3c3ee5c05081c9a00739faf7503aeba10d22`，许可为 `Unlicense OR MIT`。`Cargo.lock` 只在既有 `timbre-infrastructure` dependencies 数组中于 `win32job` 后加入一行 `"winapi-util"`；未生成、删除、升级或重排 package entry。此后所有 Cargo 命令均使用 `--locked --offline`。

## 3. 先 RED 后 GREEN

### 3.1 固化的 production RED

测试 `production_lock_cannot_be_renamed_and_recreated_while_a_waiter_is_open` 使用真实 production `ProjectDocumentStore::compare_and_swap` 与独立子进程：holder 持旧 lock；左 writer 已打开旧 lock 并等待；测试进程 rename 旧 lock 后同路径重建；右 writer 命中新 lock；随后左右 writer 分别在不同 lock identity 上越过同一 revision compare。

修复前稳定复现：

```text
replacement timeline: rename_error=None, results=["applied", "applied"], final_revision=1, has_left=false, has_right=true
```

即两个 stale proposal 都报告 `Applied`，最终 revision 仅为 1，左 extension 丢失。

### 3.2 修复后的真实 Windows 时序

同一不可跳过测试修复后输出：

```text
replacement timeline: rename_error=Some(Some(32)), remove_error=Some(Some(32)), replace_error=Some(32), recreate_error=Some(Some(80)), results=["applied", "conflict:1"], current_revision=1, has_left=true, has_right=false
```

实际 Windows error 分类：

- lock `rename`：Win32 32，`ERROR_SHARING_VIOLATION`；
- lock `remove_file`：Win32 32，`ERROR_SHARING_VIOLATION`；
- 真实 `[System.IO.File]::Replace`：Win32 32，`ERROR_SHARING_VIOLATION`；
- 同路径 `create_new`：Win32 80，`ERROR_FILE_EXISTS`，证明稳定 lock path 仍被原文件占用。

holder 与已打开 waiter 均存在时以上 mutation 被 OS 拒绝。释放 holder 后，两个合法 contender 在同一 OS lock 上排队，结果恰一 `Applied`、一 `Conflict(current revision 1)`，没有 `StorageError`。测试随后从 conflict current 合并缺失 extension 并 CAS 重试；重启后的 revision 为 2，左右 extension 均存在，稳定 `.json.lock` 仍在且不存在 retired lock。

## 4. 定向覆盖

- handle/path identity 正例：已锁 handle 与 canonical path identity 相同；
- identity 反例：将已锁 handle 与另一真实 lock file path 比较，typed fail-closed；断言此时 ProjectDocument 尚不存在，因而没有 document read/write；
- Windows junction/reparse 无权限 skip 实测：父目录 component、document path、lock path 三类 junction 全部被拒绝；
- 既有 symlink fixture 在本机因 Windows privilege error 1314 显式提前返回；这是任务书允许的唯一相关权限 skip，junction 与普通 mutation 分支均真实执行；
- 两个独立 `ProjectDocumentStore` 实例：500/500 轮每轮恰一 `Applied`、一 `Conflict`，0 `StorageError`，冲突合并后两 extension 均保留；
- 两个独立进程：100/100 轮同样恰一 `Applied`、一 `Conflict(current)`，0 `StorageError`/data loss；
- 子进程异常退出后 OS lock 释放，backup/temp recovery 通过；transaction 中 reader 阻塞，释放后只观察完整 document；
- `.` canonical alias、稳定 lock 保留、known/unknown extension、generation checkpoint 与 arrangement 跨 store/restart 合并、pending outbox 与 bounded retry 均随全量回归通过。

## 5. 完整验证结果

全部命令在 Windows、本地、离线条件下执行：

- `cargo fmt --all -- --check`：通过；
- `cargo check --workspace --locked --offline`：通过；
- `cargo test -p timbre-domain --locked --offline`：13/13；
- `cargo test -p timbre-application --locked --offline`：93/93，含 RFC 8785/JCS 1,000,000 finite bit-pattern differential；
- `cargo test -p timbre-infrastructure --locked --offline project_document`：unit 14/14、process 4/4、selected restart 2/2；
- `cargo test -p timbre-ipc --locked --offline`：7/7；
- `cargo test --workspace --locked --offline`：全部通过：application 93、desktop 1、domain 13、infrastructure unit 95、process 4、restart 4、IPC 7、MCP unit 5、MCP integration 8；
- `node --test tests/js/pop-arrangement-contracts-batch0.test.mjs`：22/22；
- `npm.cmd run check:workspace`：2 manifests PASS；
- `npm.cmd test`：302 total、301 pass、0 fail、1 skip；
- `git diff --check -- crates/application crates/infrastructure crates/ipc schemas/music schemas/project tests plan/pop-arrangement-quality`：通过。

Skip/ignored：

- Rust SA3 GPU E2E：1 ignored，明确要求空闲 NVIDIA GPU 与本地 runtime，本轮未运行；
- npm ModelPack symlink fixture：1 skip，当前 Windows 环境 symlink creation 返回 `EPERM`；
- Rust symlink/reparse fixture：Windows error 1314 时按既有测试规则显式提前返回；对应的 junction/reparse 测试未 skip。

未联网，未运行 GPU、模型推理、真实音频生成或试听；仅执行任务书规定的离线自动化测试及其临时 synthetic fixtures。

## 6. Repair-03 精确文件范围

- `crates/infrastructure/Cargo.toml`：Windows target 固定 `winapi-util = "=0.1.11"`；
- `Cargo.lock`：仅获授权的 `timbre-infrastructure` dependency 数组一行；
- `crates/infrastructure/src/project_document_store.rs`：production Windows sharing、handle identity、RED/GREEN/lifecycle/identity/junction tests；
- `crates/infrastructure/tests/project_document_concurrency.rs`：crash/intermediate child lock sharing 与 production 对齐；
- 本报告。

共享工作树其他用户/并行 Agent 修改均保留，未清理、回滚或覆盖。本实现现交独立第四审复验，最终 P0/P1/P2 裁决由 reviewer 给出。
