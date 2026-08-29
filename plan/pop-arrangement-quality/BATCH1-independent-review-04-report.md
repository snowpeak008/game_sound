# Batch 1 Repair-03 独立复验报告 04

> 日期：2026-08-10  
> 结论：`PASS`  
> 分级：P0=0，P1=0，P2=0  
> 性质：全新Terra/max reviewer的独立只读复验；未修改仓库、未联网、未运行GPU/模型/音频。

## 1. 独立核心证据

系统temp中的外部Rust程序直接调用production `ProjectDocumentStore`，在transaction持有/等待期间尝试变更协调文件：

- rename、remove、`File.Replace`均返回Win32 32；
- 同路径`create_new`返回80；
- 两个production CAS释放后恰一`Applied`、一`Conflict`；
- 冲突方合并重试后revision=2，两侧extension均保留。

独立压力：

```text
two stores × 500:
  applied=500 conflict=500 storage_error=0 data_loss=0

two processes × 100:
  applied=100 conflict=100 storage_error=0 data_loss=0
```

静态闭合：

- transaction全生命周期：`project_document_store.rs:221-252,345-359`；
- Windows share为READ|WRITE且无DELETE：`:362-379`；
- locked handle与当前path的volume/file identity比对：`:392-427`；
- 原handle贯穿身份校验后的整个transaction直到RAII drop。

## 2. 完整回归

- crash、backup/temp恢复、中间态reader阻塞、`.` alias通过；
- junction/reparse、traversal、special-file拒绝通过；普通rename/remove/replace实物分支均实际执行；
- generation与arrangement CAS合并通过；
- dispatcher pending/accepted、source90、known extension、records上限、整数BPM旧回归通过；
- JCS/RFC8785、UTF-16排序、PX-084、safe seed和Node 1,000,000个有限IEEE-754值对照通过，无mismatch；
- fmt/check、domain/application/infrastructure/IPC/workspace Cargo tests、Batch0 Node 22/22、workspace check、npm及scoped diff check全部通过。

环境性跳过/ignored：

- Rust SA3 GPU E2E：1 ignored，需要空闲NVIDIA GPU，本批按规则未运行；
- npm symlink fixture：1 skip，Windows `EPERM`；
- Rust symlink fixture：Windows 1314权限skip；junction/reparse替代分支实际执行；
- 本机只安装Windows Rust target；非Windows cfg分支完成静态核对。

## 3. 裁决

Batch 1的应用编译器、ProjectDocument持久化/CAS、dispatcher恢复、source90边界、v1 JCS和相关schema合同在本轮范围内独立通过，P0/P1/P2均为0。可以解除`BATCH2-entry-unification-brief.md`的前置阻断。

