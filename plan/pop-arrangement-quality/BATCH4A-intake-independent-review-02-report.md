# Batch 4A Intake Framework 独立审查 02 报告

> 结论：**FAIL — P0=1，P1=0，P2=2**。
> 复验只读、离线；未下载、未运行模型/音频/GPU，未执行 production intake，未写 `vendor/**`、`outputs/**` 或 `evidence/**`。

## P0：检查与递归删除未绑定同一目录对象

完整 marker 校验已经修复，但 recovery 与 error/cancel cleanup 都在校验返回后，再以路径调用 `shutil.rmtree(...)`。如果目录在两步之间发生并发变化，递归删除可能作用于没有经过 marker 验证的替换对象。

最小安全方案：在没有经过评审的 handle/file-ID 绑定、handle-relative 删除和 reparse 防护前，recovery/error/cancel 一律不自动递归删除；保留 marker-owned staging 并报告 cleanup required。安全优先于自动清理便利。

## P2.1：整体 hard deadline 未闭合

- core 只有在 iterator 返回 chunk 后才能检查 deadline；阻塞 reader 或 callback 无法被抢占；
- artifact 构建前是最后一次检查，随后 SFZ/WAV、全文件 hash、artifact 写入与 promotion 没有贯穿 cancel/deadline；
- slow test 只覆盖有限 sleep 后继续 yield，不证明阻塞 read 或后处理。

最小修复：把 adapter 读取隔离在有界、可超时的执行边界，core 在 deadline 到达时必须返回且不得 promote；deadline/cancel 贯穿 SFZ/media/hash/artifact/promotion 前所有长循环。没有真实生产网络 adapter 时，不得夸大为已验证网络 I/O cancellation；只声明 core 的硬停止边界及 port 要求。

## P2.2：Rights bridge 未对齐真实 ProjectDocument

bridge 自定义 `project_document.rights_id`，而真实 asset 严格字段是 UUID `rights_record_id`。现有测试只验证自造 bridge shape，没有把派生 UUID 放进真实 ProjectDocument asset。

最小修复：改为 `project_document.rights_record_id`，继续保留 material rights ID/hash；增加组合 Ajv 测试，生成真实 ProjectDocument asset 并经 `project-document.v1.schema.json` 验证，同时证明 `material-rights-<hash>` 不能填入 UUID 字段。

## 已关闭项

- foreign/malformed marker 原反例；
- 公共 raw root/bytes；
- version 97 与 7 类 pre-promote artifact schema；
- registry/legal retry identity；
- dynamic/unknown SFZ；
- referenced/orphan sample 与 RIFF/RF64 closure；
- CC-BY attribution/NOTICE/hash closure；
- nonzero test discovery；
- archive/path/link/NUL/device/ADS/traversal/case/NFC/nested/LFS/budget/license/include 等回归。

## 命令

- compileall：PASS；
- Python：34 tests，0 fail，3 Windows symlink privilege skips；ZIP link metadata 未 skip；
- Node/Ajv：4/4；
- workspace check：PASS；
- npm：295 pass、1 unrelated symlink skip；
- scoped diff check：PASS；
- registry：18 sources / 0 enabled / 0 acquired / 0 ready / 0 pins。
