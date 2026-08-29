# Batch 1 Repair-02 独立复验报告 03

> 日期：2026-08-10  
> 结论：`FAIL`  
> 分级：P0=0，P1=1，P2=0  
> 性质：替代独立 reviewer 的只读复验；全程离线，未修改仓库、未运行模型/音频/GPU。

## 1. 已确认通过

- 两个独立 `ProjectDocumentStore` 实例的正常竞争：500/500 轮均为一个 `Applied`、一个 `Conflict`，冲突方重试合并后无丢更新；
- 两个独立进程的正常竞争：100/100 轮同样通过；
- 异常退出后 OS 锁释放，backup/temp 恢复通过；事务中的 reader 会阻塞，释放后只观察完整文档；
- `.` 路径别名命中同一协调锁；Windows junction/reparse 目录和特殊 document/lock 文件被拒绝；
- dispatcher pending/accepted、source-quality-90 可见性、known extension schema、records 上限、整数 BPM 等前序回归通过；
- v1 JCS/RFC 8785、UTF-16 key 顺序、PX-084、safe seed 和 Node 对照通过；使用固定 seed/xorshift 的 1,000,000 个有限 IEEE-754 值对照无 mismatch；
- Batch 0 Node 22/22；`npm test` 301 pass、0 fail、1 个 Windows symlink 权限环境 skip；Rust workspace、fmt、check、限定 diff check 均通过；
- 既有 SA3 GPU E2E 保持 ignored，未运行 GPU/音频模型。

上述通过项不得在返修中重写或放宽。

## 2. P1：稳定 `.json.lock` 可被 rename/recreate，分裂跨进程互斥域

涉及位置：`crates/infrastructure/src/project_document_store.rs:221-253`。

当前流程：

1. 以默认 Windows sharing 按路径打开 `.json.lock`；
2. `File::lock()` 锁定已打开的文件对象；
3. 锁后只再次按路径检查 `.json.lock` 是普通文件，没有证明该路径仍指向已锁 handle 的同一文件对象，也没有禁止持锁期间 rename/delete。

### 2.1 独立生产复现

两个子进程均调用真实 `ProjectDocumentStore::compare_and_swap`：

1. ProjectDocument 先到 revision 1；左右 proposal 都使用 expected revision 1，各写不同 extension；
2. 左侧进程在旧 `.json.lock` 上等待；
3. 持有者把旧 lock rename 为 `.json.lock.retired`，再以原路径创建新 `.json.lock`；
4. 右侧进程命中新 lock，左右随后分别在两个不同文件对象上完成 CAS。

实际输出：

```text
left=Applied
right=Applied
final_revision=2
has_left=true
has_right=false
```

双方均报告 `Applied`，最终只保留一方 extension；另一方已确认丢失。独立锁原语探针也证明旧 lock 和同名重建 lock 可同时持有独占 `File::lock`。

### 2.2 根因与影响

Windows 默认共享方式允许协调文件在 handle 存活时被 rename/delete。锁定旧 handle 后再校验同名路径只能观察某一时刻的路径形状，不能封闭校验之后再次替换的 TOCTOU。正常 500/100 轮压力测试不会主动替换 lock，因此无法发现该生命周期缺口。

这违反 `ProjectDocumentStorePort` 的真实原子 CAS 合同：可能出现两个 `Applied`、revision/内容不一致及 known/unknown extension 丢失。Batch 2 不能在此基础上启动。

## 3. 最小修复要求

1. Windows 打开协调 lock handle 时显式允许合法竞争者所需的 read/write sharing，但必须省略 `FILE_SHARE_DELETE`；只用 `share_mode(0)` 令竞争者直接打开失败也不合格。
2. 保留 OS `File::lock()` 排队语义；协调文件继续稳定存在，不在事务后 unlink。
3. 锁定后比较“已锁 handle 的文件身份”和“当前 lock path 打开的文件身份”；不一致时 typed fail-closed。该检查是纵深防御，不能替代禁止 delete sharing。
4. 打开、锁定、身份核对后，直到事务结束都必须保持禁止 delete sharing 的原 handle 存活；transaction RAII 负责 unlock/drop。
5. 延续 symlink/reparse/special-file 和受管路径拒绝；不得为了修锁而放宽路径验证。
6. 增加真实 replacement/recreate 双进程回归，证明持锁/等待期间无法产生第二协调文件，且生产 CAS 不会双 `Applied` 或丢 extension。

## 4. 最终裁决

Repair-02 不能通过。只需关闭上述 P1；JCS 和其他已通过合同不应再扩大修改。修复必须交回原 Batch 1 实现者，完成后由独立 reviewer 做第四次只读复验，P0/P1/P2 全 0 才能放行 Batch 2。

