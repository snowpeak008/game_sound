# Batch 4A 获取 Wave 01A Repair-01 独立复验任务书 02

> 执行者：原 Wave 01A 独立 reviewer（Codex 5.6 Terra，max）。  
> 性质：只读；不修实现、不批准素材、不修改 registry/vendor。  
> 前置实现：`BATCH4A-acquisition-wave-01-repair-01-implementation-report.md`。

## 1. 必读与裁决

完整重读根规则、主计划、原 Wave brief、signed-URL Amendment-01、独立报告 01、Repair-01 brief、quarantine lock amendment 和 Repair-01 实现报告；然后检查当前完整 scoped diff、六份 proposal 与测试。

最终必须给 `PASS|FAIL`、P0/P1/P2计数、每个 finding 的精确路径/行号、独立复现、影响和最小修复。任一 P0/P1/P2 未闭合即 `FAIL`。

## 2. 原 initial URL P1 独立复现

不要只运行实现者测试。用独立系统-temp harness证明：

1. frozen owner/repo/tag/asset只能构造唯一 literal `https://github.com/{owner}/{repo}/releases/download/{tag}/{asset}`；
2. `:443`、scheme/host case、userinfo、query/fragment、percent encoding、`.`/`..`、重复斜线、反斜线及四个组件任一变体均在asset请求前拒绝；
3. stable initial components或`exact_url_sha256`任一变化必须改变identity，并在同archive发布时形成promotion conflict；
4. components/hash不一致在proposal写入前拒绝，不能创建输出；
5. 只改变`query_present=true`的signed final/redirect full-URL hash仍幂等；
6. final host、path、`query_present`、redirect结构任一变化仍改变identity；
7. 不得通过把`query_present`伪造为true来排除本应稳定URL的hash；语义validator必须证明initial、chain首尾和final observations闭合；
8. release/asset/commit/archive/registry事实任一变化仍冲突；
9. 仓库中无raw signed query、credential/token/cookie/JWT。

独立确认六份旧identity proposal已经被恰好六份新identity proposal完整替换，没有第七份、旧文件或双真相；文件名、内部identity、Python semantic validator和Node/Ajv必须一致。

## 3. Quarantine marker 并发释放复验

独立审计和复现：

- 创建handle记录的`(st_dev, st_ino)`必须为非零稳定普通文件身份，随机payload必须每次不同；
- release每次retry都重新验证lstat、opened-handle identity、regular/non-link/reparse、size和exact bytes；
- only Windows sharing error可重试，其他错误/identity/payload/type变化立即typed fail并保留；
- retry上限同时受0.5秒deadline和64次attempt约束，不能因fake monotonic、sleep或error wrapping越界；
- persistent reader在deadline内得到`MATERIAL_WAVE01_LOCK_CLEANUP_FAILED`，marker保留，调用不能假成功；
- reader关闭后的transient sharing能删除exact-owned marker；
- foreign/stale/malformed marker、同payload不同identity、同identity不同payload、replacement、symlink/reparse/special一律不删除；
- `unlink`成功后owner不得再次按canonical path检查或删除，以免碰到waiter的新marker；
- cleanup异常与body异常组合不得产生无界等待或误报成功；如会替换主错误，评估是否形成可诊断性finding；
- waiter在owner unlink瞬间遇到not-found/sharing只能重试创建，不能跳过预算锁或把foreign marker当瞬态。

用独立barrier保持真实read handle，再释放并验证删除；另以进程外层硬timeout重复50-worker同source至少20轮，要求0 hang、每轮1 archive、1 proposal、1非幂等发布、0 partial、0budget marker。不得通过减少并发、延长到网络deadline或清理任意marker使测试通过。

## 4. 六份归档与禁止状态

不重新下载完整archive。只读重算现有六个正式ZIP的SHA-256/bytes，并核对六份proposal仍为原精确`blocked`原因。确认：

- retained Virtuosity partial仍是非最终文件、未被读取为archive/复用/删除；
- registry精确18 sources、0 enabled/acquired/ready/pins；
- vendor无本波次新增；
- 无模型、音频、`outputs/**`、`evidence/**`、`BBBBILD_SOUND/**`写入；
- archive目录/XML/FLAC/extension安全门禁未被本返修放宽。

## 5. 规定命令

执行Repair-01 brief第6节全部命令，并额外报告：

- 独立URL/identity矩阵；
- marker barrier、persistent deadline和20×50压力统计/最长耗时；
- 六份proposal与archive哈希/字节/blocked原因；
- registry/vendor/partial统计；
- 所有skip及环境限制；
- 是否产生任何真实网络请求。

只有原P1和并发可靠性补充均闭合、P0/P1/P2全0，才可给Wave 01A `PASS`。通过也只表示proposal可审阅，不代表任何素材ready或获准进入registry/vendor。

