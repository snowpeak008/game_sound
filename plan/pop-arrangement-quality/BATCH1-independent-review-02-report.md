# Batch 1 Repair-01 独立复验报告

> 结论：`FAIL`。
> 分级：P0=0，P1=1，P2=1。
> 审查性质：独立只读；未修改仓库、未联网、未运行模型/音频/GPU。

## 1. 已确认关闭

- dispatcher 的 persistent pending/accepted outbox、失败后重启恢复、ack crash window、100 并发同一 logical job：通过；
- source-quality-90 的外部构造、Deserialize、裸 save/raw CAS 等旁路：已阻断；
- known `timbre.music-arrangement` extension 的严格 ProjectDocument schema、records 1024 上限：通过；
- v2 BPM 只接受 30–300 整数，Rust/Ajv 一致；
- unknown ProjectDocument extension 仍可保留，不被已知 extension validator误杀。

## 2. P1：生产 ProjectDocument CAS 只在单 store 实例内互斥

`ProjectDocumentStorePort` 要求真正的原子 compare-and-swap；production store 却把 `Mutex<()>` 放在每个 `ProjectDocumentStore` 实例中。两个实例指向同一个 document 时，它们可以同时基于 revision 0 执行 recover/read/compare/replace，并竞争固定 backup/temp 生命周期。

独立外部 harness 结果：

```text
40 rounds:
both_applied=4
both_applied_lost_one=4
applied_conflict=0
storage_error_iterations=36

200 rounds:
both_applied=39
both_applied_lost_one=39
applied_conflict=0
storage_error_iterations=161
```

双方均返回 `Applied` 时，磁盘最终仍为 revision 1，且双方分别写入的两个 extension 只剩一个，构成确认的 stale-write data loss。其余大量轮次退化为 backup/replace I/O failure，也没有兑现一个 `Applied`、一个 `Conflict(current)` 的 CAS 合同。

当前 desktop/MCP 通常共享同一个 `Arc` 只能降低出现概率，不能修复公开 store/port 合同，也不能作为未来多调用方/多进程基础。

## 3. P2：v1 schema、Rust DTO 与跨语言 canonical hash 仍不完全一致

严格 v1 DTO 已能拒绝缺字段/unknown/version-only，且 PX-084 合法小数 fixture 可读。但 `source_canonical_sha256` 使用 Rust `serde_json::Number::to_string()`；在 ECMAScript 数字格式切换边界，和 Node `JSON.stringify` 不一致。

同一个 schema-valid v1，将 `sections[0].intensity` 设为 `0.000001`：

```text
node=8b4be48e644b59c84e9a6a9fa8852be9c67ac1da93e1032358e7bc4447926156
rust=21e62130b630ba5ab53e9b6f7bb2c13d3d6d41a8a5d68deb69e5b37b5c851c76
equal=false
```

Node 输出 `0.000001`，当前 Rust canonicalizer 输出指数形式。另有 schema/Rust 数值域差异：v1 schema 的 `seed_base` 只有 minimum，Ajv 接受大于 `u64::MAX` 的 JSON 整数，而 Rust wire 用 `u64` 拒绝。

## 4. 必须返修

1. 用同一 canonical document path 的 OS-backed、跨实例且跨进程互斥/事务覆盖 recovery、read、revision compare、temp/backup/replace/cleanup；
2. 双实例与双进程压力测试每轮必须恰好一个 Applied、一个 Conflict；用 Conflict(current) 合并重试后两个 extension 均保留；
3. 冻结跨 Rust/Node 完全一致的 JSON canonicalization，至少完整覆盖 ECMAScript/JCS number formatting 与 key ordering；
4. `seed_base` 冻结到双方可精确处理的整数域，并在 schema、Rust validator 和 Node tests 一致执行；
5. 原 P1/P2 全部回归，修复后再次交同一独立 reviewer。

