# Batch 4A 获取 Wave 01A：第三次独立复验报告

> 日期：2026-08-10  
> Reviewer：不同于实现者的 Codex 5.6 Terra（max）子 Agent  
> 性质：只读复验；0 网络、0 素材准入、0 仓库写入  
> 最终裁决：**PASS（P0=0，P1=0，P2=0）**

## 1. 裁决边界

本 PASS 仅证明：

- 六份 frozen/blocked proposal 的官方身份、archive hash/bytes、strict URL/provenance、并发隔离和只读审阅链闭合；
- Windows ownership marker、delete-pending handoff、真实deadline和foreign/replacement边界闭合；
- Python离线validator与Ajv的`prefixItems`语义及永久回归闭合；
- registry/vendor/quarantine/partial没有被本轮错误提升、覆盖或清理。

本 PASS **不表示**任何素材已ready、许可已批准、sfizz/worker兼容、听感合格、角色覆盖成立或可进入产品。六项仍全部`blocked`，准入数量为0。

## 2. 独立核心复验

### 2.1 URL、provenance与identity

- fake稳定`github.com` observation不能通过伪造`query_present=true`洗掉stable hash；
- redirect chain严格为两项：canonical GitHub initial + strict signed release-assets final；
- signed-final host/path/query、initial hash、proposal identity与writer闭合；
- 六份proposal均不含raw signed query。

### 2.2 Windows ownership与delete-pending

按`BATCH4A-acquisition-wave-01-repair-02-amendment-01-delete-pending-and-prefixitems.md`独立实测：

- 同一`CREATE_NEW` handle贯穿body、验证和`FileDispositionInfo`；
- replacement/remove/rename均被WinError 5/32拒绝；无Windows path unlink fallback；
- persistent reader存在时，前owner disposition成功；第二owner在真实0.5秒窗口内从未进入临界区并typed返回`MATERIAL_WAVE01_QUARANTINE_UNSAFE`；
- reader关闭后旧path物理消失，新owner取得不同identity；
- 短reader约0.11秒完成handoff；
- disposition API持续失败时，当前owner在0.500秒、47次尝试内返回cleanup error；
- foreign/replacement文件没有被误删。

### 2.3 `prefixItems`

production改动严格限于：

1. 支持关键字集合；
2. schema self-check；
3. prefix位置与remainder `items`的正确分派。

Repair-03 test-only永久回归覆盖：

- `prefixItems`非array、child非schema、unknown keyword全部fail-closed；
- prefix范围内不错误套用remainder `items`；
- 第三项以后才应用remainder规则；
- Python/Ajv同一矩阵一致；
- 真实proposal chain的0/1/2/3/reversed边界。

## 3. 压力与零准入审计

独立20轮×50并发全部通过，最长2.531秒。每轮：

- 1 archive；
- 1 proposal；
- 1次非幂等发布；
- 0 partial；
- 0 marker；
- 0 hang/双owner。

最终零准入快照：

- 六个ZIP合计2,776,496,115 bytes，逐项SHA-256与proposal完全一致；
- 四项阻断于`archive.path`，两项阻断于`archive.extension`；
- registry：18 sources，enabled/acquired/ready/pins均为0；
- vendor：883 files / 100 directories；
- retained partial仍为1,227,151,376 bytes，未删除、复用、重命名或提取；
- quarantine marker：0。

## 4. 最终命令

- `compileall`：PASS；
- Batch 4A Python：43项，40 pass、3个Windows symlink privilege skip；
- Wave Python：36/36 pass；内置20×50最长2.547秒；
- Node：5/5与3/3 pass；
- workspace check：PASS；
- `npm test`：303项，302 pass、1个既有ModelPack symlink `EPERM` skip、0 fail；
- scoped `git diff --check`：PASS。

环境skip未覆盖ZIP metadata link拒绝、Windows handle-bound ownership、delete-pending或prefixItems真实分支。

## 5. 后续门槛

下一步若要让六份archive进入inspection，必须另写并独立审查新的安全任务书，分别处理显式目录项和GUI XML等当前门禁；不得因本报告PASS直接修改registry、解压到vendor或宣称素材ready。
