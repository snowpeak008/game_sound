# Batch 1 Repair-03 独立复验任务书 04

> 执行者：不同于实现者的 Codex 5.6 Terra（max）子 Agent。  
> 性质：只读；不修实现、不修改仓库、不联网、不运行 GPU/模型/音频。  
> 前置：原实现者完成 `BATCH1-repair-03-brief.md` 并提交精确实现/测试报告后才开始。

## 1. 必读与裁决

完整阅读根规则、主计划、Batch 1 原 brief、三轮 repair brief、三份独立报告、Repair-02/03 实现报告，以及当前完整 scoped diff/未跟踪文件。

最终必须给：`PASS|FAIL`、P0/P1/P2计数、每个 finding 的文件/行号、真实复现、影响和最小修复。任一 P0/P1/P2 未闭合即 `FAIL`。

## 2. 核心独立复现

不要只运行实现者新增测试。用系统 temp 的独立 harness调用真实 production store，重放：

1. 两个独立子进程、同 expected revision、不同 extension；
2. 至少一个 contender已打开/等待 production协调 lock；
3. 另一协调者尝试 rename、remove、replace `.json.lock` 并同路径重建；
4. 持锁/等待期间 replacement必须失败，不能产生第二可锁文件；
5. 两个 production CAS只能一个 `Applied`、一个 `Conflict`；重试后revision 2且两个 extension都保留；
6. 不得出现双 `Applied`、StorageError代替Conflict或内容/返回值不一致。

静态确认 Windows打开方式允许 read/write sharing以便 contenders排队，但未包含 delete sharing。独立比较 locked handle identity与当前 path identity；确认不是只做检查而仍留下检查后replacement窗口。

## 3. 完整回归

独立复验：

- 两实例500轮、两进程100轮；
- crash、backup/temp恢复、中间态reader、`.` alias；
- lock/document/父目录reparse、special-file、traversal；
- generation与arrangement CAS保留双方extension；
- dispatcher/source90/known extension/records/BPM全部旧回归；
- JCS/RFC8785/UTF-16/PX-084/safe seed/Node百万有限数对照；
- unknown extension保留，既有IPC production wire不变。

检查任何新增Windows-specific代码在非Windows cfg下仍可编译；不得把关键replacement测试用环境skip掩盖。

## 4. 规定命令

执行 `BATCH1-repair-03-brief.md` 第6节全部命令，并单列：

- 独立 replacement harness输出；
- 两实例/两进程统计；
- JCS differential统计；
- skip/ignored原因；
- scoped diff与禁止区域审计。

只有全部结果闭合、P0/P1/P2均为0，才可给Batch 1 `PASS`并解除Batch 2前置阻断。

