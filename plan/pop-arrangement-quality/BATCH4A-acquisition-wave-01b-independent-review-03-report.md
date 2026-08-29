# Batch 4A Wave 01B：第三次独立复验报告

> 日期：2026-08-10  
> 审查者：原 Wave 01B 独立审查 Agent（Codex 5.6 Terra，max）  
> 性质：只读、离线；未运行模型、GPU、worker、sfizz、FFmpeg 或真实音频  
> 裁决：**FAIL（P0=0，P1=1，P2=1）**

## 1. P1：preprocessor 与行结束状态未完整进入 shared lexer

`archive_subset_wave01b.py` 的非 `#include` preprocessor 分支会直接跳到物理行尾，未继续维护 comment、quote、escape 与反斜杠 continuation 状态。

独立 crafted 复现：

```sfz
#define $X /* macro comment starts
sample=Samples/Fake.flac
*/
```

以及：

```sfz
#define $X \
sample=Samples/Fake.flac
```

两者都会错误生成 `Fake.flac` raw relation，且没有 lexical blocker。另一个边界是 lexer 只把 LF 视作换行；bare-CR 文本中的 `//` 会吞掉后续真实 `sample=`，产生 0 evidence、0 blocker，行号也不再可靠。

证据位置：

- `tools/music/material_intake/archive_subset_wave01b.py:1383-1388`
- `tools/music/material_intake/archive_subset_wave01b.py:1438-1443`
- `tools/music/material_intake/archive_subset_wave01b.py:1479-1485`

这违反 Repair-02 对 preprocessor、跨行 comment/quote/escape、稳定 terminal blocker 与统一行状态的明确合同，属于 raw relation 真实性 P1。真实 Virtuosity 的 419 个 SFZ/615 条 `#define` 没有 continuation、block comment、script 或 bare CR，因此正确修复后正式 3,390/3,462/0/8 应保持不变。

## 2. P2：managed proposal 目录未强制 README 必存

目录枚举只在看到 `README.md` 时验证类型，没有证明 exact README 一定存在。全新或 README 被删的 managed directory 可成功 publication，最终只有 JSON；随后还能被当作 idempotent。

证据位置：

- `tools/music/material_intake/archive_subset_wave01b.py:3893-3907`

当前正式目录确实有安全 README，因此不是现有产物损坏；但它违反 Repair-02 §6 的 closed managed-directory 合同，定 P2。

## 3. 已确认通过

- 原 P1 parser relation/patch/evidence 矩阵已闭合：协调降级、删 relation/evidence、保留 patch 镜像均被稳定拒绝。
- raw/accepted/rejected central count、bytes、depth、index partition 与 safe rejected root layout 已闭合；mixed component 正确派生。
- canonical status/next-step 降级被拒绝。
- expected proposal 前后同源/unknown source 均被全目录扫描拒绝。
- 17-byte/zero/mid write、fsync/readback/link、partial/ZIP/Wave01A/registry 临门变化、foreign winner 与 cancellation fault 均没有损坏 final 或遗留可证明归属的 stage；50 并发为 1 首写/49 idempotent。
- 六 ZIP 两轮 full stream、bytes/SHA、内存 proposal 与 current 文件逐字节一致；Virtuosity 独立 fixed-base 重算为 3,390 FLAC、3,462 evidence、0 dependency orphan/ambiguous/unproven、8 contexts。
- 六份 proposal 全部 schema/semantic/canonical identity 通过，仍 blocked、subset null；registry 18/0/0/0/pins0，vendor 883 files/100 dirs，Wave01A hash 均匹配，retained partial 只做 `lstat` 且不变。

回归：compileall、Batch4A、Wave01、Wave01B 58/58、三套 Node、workspace check 与 scoped diff 均通过。收到 Batch3 稳定信号后，最终全仓 `npm.cmd test` 为 310 total、309 pass、0 fail、1 个 Windows symlink 环境 skip。

## 4. 裁决

不得进入 Wave01C、pin 或 promotion。原实现者需按 Repair-03 关闭 logical preprocessor/CR 状态与 README 必存闭包，再交同一审查者第四次复验。

