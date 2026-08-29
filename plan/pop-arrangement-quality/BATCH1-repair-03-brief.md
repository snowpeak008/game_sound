# Batch 1 Repair-03 任务书：封闭 Windows 协调锁替换生命周期

> 日期：2026-08-10  
> 执行者：原 Batch 1 实现子 Agent（Codex 5.6 Terra，max）  
> 触发原因：Repair-02 独立复验 `FAIL`，P0=0、P1=1、P2=0。  
> 本批只修 `BATCH1-independent-review-03-report.md` 的锁文件生命周期 P1；Batch 2 继续阻断。

## 1. 开始前必读

完整重读：

1. `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
2. `00-development-plan.md`；
3. Batch 1 原任务书、Repair-01/02 任务书、三份独立报告和 Repair-02 实现报告；
4. 当前 `crates/application/src/project_store.rs`、`crates/infrastructure/src/project_document_store.rs`、专用并发/重启测试。

先把独立 reviewer 的 replacement/recreate 生产 CAS 复现固化为 RED 测试，再改实现。不得清理、覆盖或回滚共享工作树的无关修改。

## 2. 允许范围

- `crates/infrastructure/src/project_document_store.rs`；
- 现有 ProjectDocument store unit/integration/child-process tests；
- `crates/infrastructure/Cargo.toml`：已核实 Rust 1.96.1 的 `MetadataExt::volume_serial_number/file_index` 仍报 E0658 `windows_by_handle`；授权在 Windows target 直接固定使用现有 `Cargo.lock` 与本机 cache 中的 `winapi-util = "=0.1.11"`，仅调用其 `GetFileInformationByHandle` 安全封装获取 volume serial + file index；不得引入其他新依赖或扩大 API 用途；
- 本批 Repair-03 实现报告。

只有出现编译所必需的测试适配时，才可对 `crates/application/src/project_store.rs` 或 IPC 的 `#[cfg(test)]` store 做机械调整；不得修改其 production DTO/wire/命令。

禁止修改 arrangement DTO/compiler/JCS/schema、dispatcher outbox、desktop、IPC/MCP production、worker、模型、素材、registry/vendor、音频、`outputs/**`、`evidence/**`、打包或总控。不得联网，不得运行 GPU/模型/音频。

## 3. 冻结的 Windows 打开语义

### 3.1 必须满足

Windows transaction lock handle 必须：

- 使用 `std::os::windows::fs::OpenOptionsExt` 显式设置 sharing；
- 允许其他合法 writer 打开同一 lock 并在 `File::lock()` 上排队所需的 read/write sharing；
- **不得包含 `FILE_SHARE_DELETE`**，使任一 transaction handle 存活期间无法 rename、delete、replace 或以同路径重建协调文件；
- 继续使用 OS-backed `File::lock()`，而不是轮询文件存在、进程内 mutex 或 create-new stale lock；
- transaction 完成后 unlock/drop，但不删除稳定 lock file。

不接受：

- `share_mode(0)` 导致并发 writer 以 sharing violation/StorageError 代替等待与 `Conflict`；
- 只在锁前/锁后按路径 `is_file`，却允许检查后再次替换；
- 只比较路径字符串、长度或时间戳；
- 发现 rename 后自动删除/重建 foreign lock；
- 依赖 desktop/MCP 单例 guard、单个 `Arc` 或仅进程内 mutex；
- 把 lock replacement 竞争降级成正常 StorageError。

### 3.2 Handle/path identity 纵深校验

在获得 OS lock 后、进入 recovery/read/compare/write 前：

1. 从已锁 handle 读取稳定文件身份；Windows 应使用 volume/file identity，而非名称或时间；
2. 以不允许 delete sharing、且不创建新文件的方式重新打开当前 canonical lock path；
3. 验证当前 path handle 与已锁 handle 指向同一普通、非 reparse 文件；
4. 身份不可取得、路径不存在或身份不同均 typed fail-closed；
5. 原 handle 持续存活并保持 delete sharing 禁止，封闭身份检查后的 TOCTOU。

若标准库对当前平台无法给出稳定文件身份，先报告实际 API/编译证据，再提出最小替代；不得静默退化为仅路径检查。

该证据现已提供并复核：`winapi-util 0.1.11` 已在当前 `Cargo.lock`，checksum 为 `c2a7b1c03c876122aa43f3020e6c3c3ee5c05081c9a00739faf7503aeba10d22`，许可证为 `Unlicense OR MIT`，本机离线源码可用。应以 Windows-only direct dependency 声明使用。实际 `--locked` 探针证明 workspace package 的 dependency list 仍需机械加入一行 `"winapi-util"`；授权只对现有 `timbre-infrastructure` package dependency 数组增加这一行，不得生成、删除、升级或重排任何 package entry，也不得覆盖共享工作树中既有 `Cargo.lock` 修改。完成该精确补丁后继续只使用 `--locked --offline` 验证。禁止为避免一项已锁定安全封装而手写新的 production FFI。

### 3.3 非 Windows

不得回归现有非 Windows 编译与锁语义。本批确认的生产缺陷和必测实物在 Windows；不要未经证据扩展为新的跨平台锁重写。

## 4. 必测矩阵

### 4.1 原 P1 必须转绿

使用真实 production `ProjectDocumentStore::compare_and_swap` 和至少两个独立子进程，重放审查时序：

- 一个 writer/等待者已经打开旧 lock；
- 尝试 rename/delete/replace 旧 `.json.lock` 并同路径重建；
- 持有 transaction handle 时 rename/delete/replace 必须被 OS 拒绝；
- 不得出现两个 lock domain、两个 `Applied` 或任一 extension 丢失；
- 释放后正常 contender 结果必须是一个 `Applied`、一个 `Conflict(current)`，冲突方合并重试后 revision 单调且两个 extension 都保留。

该测试不得通过调用旧式默认-sharing helper伪装 production。持锁一方必须走与生产 `acquire_transaction_lock` 相同的打开函数/语义。

### 4.2 生命周期与路径

至少覆盖：

1. 持锁期间直接 `rename` lock：稳定拒绝；
2. 持锁期间 `remove_file`/replace lock：稳定拒绝；
3. 已有 waiter 打开并等待时，replacement仍拒绝；
4. lock 释放后的下一事务仍可打开、排队、CAS；稳定 lock 不被实现自动删除；
5. locked handle identity 与 path identity相等的正例；用受控 test seam制造不等时 typed fail-closed，且不读写 ProjectDocument；
6. lock symlink/reparse/special file、document reparse、父目录 junction/traversal继续拒绝；
7. 异常退出释放 lock，backup/temp恢复和中间态 read blocking继续通过；
8. `.` 别名、两个 store实例500轮、两个进程100轮继续恰一 Applied/一 Conflict；
9. generation checkpoint 与 arrangement CAS 仍保留双方 extension；
10. unknown extension、known extension严格验证、dispatcher outbox和bounded retry无回归。

Windows 当前环境可实际复现 rename/recreate，不得把核心 replacement测试标为权限 skip。只有 symlink创建权限不足可如实 skip，但 junction/reparse和普通 rename/remove分支必须实际执行。

## 5. 已通过合同的回归边界

不得修改 JCS/arrangement 代码；但最终全量测试必须继续证明：

- RFC 8785/JCS向量、UTF-16排序、PX-084、safe seed及百万有限数Node对照通过；
- dispatcher failure/restart/ack crash window/并发仅一 logical job；
- source90外部构造/反序列化/raw token/naked save旁路仍阻断；
- ProjectDocument known extension/records上限/BPM整数合同通过；
- no persistence => no dispatcher，same request replay与new fingerprint冲突语义不变。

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

必须另报：

- replacement/recreate 真实双进程复现转绿的时序和输出；
- rename/remove/replace 在持锁期间的实际 Windows error 分类；
- 两实例500轮、两进程100轮统计；
- handle/path identity正反例；
- 所有 skip/ignored 的精确原因；
- 网络、GPU、模型和音频均未运行。

## 7. 退出标准

- 持有或等待 production transaction lock 时，`.json.lock` 不可被 rename/delete/replace/recreate；
- 合法 contenders仍通过同一文件打开并在 OS lock排队，竞争结果不是 sharing StorageError；
- 已锁 handle与当前 canonical path身份被绑定，且检查后TOCTOU由禁止 delete sharing封闭；
- 原 P1 production CAS不再双 Applied或丢更新；
- 正常500/100轮、crash/recovery/alias/reparse及全部前序回归通过；
- scoped diff clean，无越界修改；
- 实现者不自判最终 PASS，完成后交独立 reviewer 做第四次只读复验。
