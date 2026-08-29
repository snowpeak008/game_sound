# Batch 1 Repair-02 独立复验任务书

> 执行者：原 Batch 1 独立 reviewer（Codex 5.6 Terra，max）。
> 性质：只读复验；不得修实现。任何 finding 交回原实现者。

## 1. 前置与裁决

完整读取 Batch 0/1 全部合同、`BATCH1-independent-review-02-report.md`、`BATCH1-repair-02-brief.md`、实现者最终报告和当前完整 diff。最终必须给 `PASS/FAIL`、P0/P1/P2 数量、精确复现/行号/影响/最小修复；任何未关闭项即 FAIL。

## 2. P1 独立复验：ProjectDocument OS CAS

不要只运行实现者测试。用系统 temp 外部 harness独立构造：

1. 两个公开 production store实例指向同一 canonical document，双方同 expected revision、不同extension；至少500轮，每轮严格1 Applied + 1 Conflict，0 both-Applied/StorageError/data loss。
2. loser基于Conflict current合并重试，最终revision=2且两extension保留。
3. 两个独立进程同路径至少100轮，结果同上；证明不是进程内static/Mutex。
4. child持OS锁并准备backup/temp后异常exit；下一进程可获锁、恢复且无需删除lock file。
5. load在另一进程中间事务期间阻塞/等待，不能观察半状态。
6. canonical path alias（含`.`等正常等价表达）命中同锁；traversal/symlink/reparse/special lock/document/root拒绝。
7. stable lock file不被每事务unlink，open/validate/lock无显著replacement双锁窗口；检查Windows行为与drop/unlock错误处理。
8. recovery/read/compare/temp/backup/replace/post-read/cleanup均在同一OS锁作用域；所有early return/错误路径释放锁。
9. generation checkpoint与arrangement CAS有限竞争不丢任一known extension；如有界重试耗尽，必须typed失败且0 partial dispatch/data loss。

重点审查 `File::lock`/`unlock` RAII封装：显式unlock失败不能在析构中panic或覆盖已提交结果；drop必须最终释放handle。不要接受仅因当前desktop/MCP共享Arc而降级。

## 3. P2 独立复验：v1 JCS/schema

用独立 Node `JSON.stringify`/JCS reference逻辑与Rust production helper比较**canonical UTF-8 bytes和SHA-256**：

- RFC8785 Appendix B finite vectors；NaN/Infinity内部fail-closed；
- `-0/0/0.0`、1e-6两侧、1e21两侧、min subnormal、max finite、指数符号/前导零、same-length shortest tie；
- 至少1,000,000个确定性finite IEEE754 bit patterns，报告seed/算法/数量/耗时/首个mismatch；
- UTF-16 key排序的BMP/astral反序、中文、组合字符、控制字符、quote/backslash/slash；
- object key原顺序不影响hash，array顺序影响；
- schema-valid真实PX-084与1e-6变体跨进程同bytes/hash；source plan原样保留、只读幂等；
- malformed/unknown/missing v1仍拒绝。

检查schema与Rust所有v1 identity整数域，特别 `seed_base`：1、2^53-1两端接受，2^53和更大Ajv/Rust均拒绝；不得有Node已舍入后误接收。JCS实现不能production shell调用Node或引入未锁定网络依赖。

## 4. 原问题全回归

独立重放：

- dispatcher pending/accepted、failure/restart、ack crash、100并发同一logical job、same ID/different fingerprint；
- source90 public literal/Deserialize/raw token/naked save/raw CAS旁路；
- known extension remote `$ref`、unknown extension保留、records 1024/1025；
- fractional BPM、七profile、mode/vocal/advanced/reference/frame/canonical hash；
- no persistence -> no dispatcher；store invalid pollution load fail-closed；
- production IPC/MCP/desktop未被Repair-02改动；worker/model/material/audio/output/evidence未触碰。

## 5. 规定命令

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

报告所有skip/ignored；GPU既有ignored不运行。外部harness只在系统temp，结束只清理自有路径。全程不联网、不运行模型/音频/GPU、不改仓库。

