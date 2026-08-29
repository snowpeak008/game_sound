# Batch 4A 获取 Wave 01A Repair-01 独立复验报告 02

> 日期：2026-08-10  
> 结论：`FAIL`  
> 分级：P0=0，P1=2，P2=2  
> 性质：原独立 reviewer 的第二次只读复验；仓库修改0、素材准入0。

## 1. 已确认通过

- canonical initial URL 的唯一字面值和全部case/port/query/path变体前置拒绝通过；
- stable initial hash/component、final host/path/query flag、redirect结构、release/asset/commit/archive/registry事实变化均进入identity；
- 六份新identity proposal恰好六份，旧文件均不存在，六个archive SHA-256/bytes和原blocked原因一致；
- 独立20×50压力20/20通过，最长3.360秒；每轮50结果、1 archive、1 proposal、1非幂等发布、0 partial、0 lock；
- registry 18 sources、0 enabled/acquired/ready/pins；vendor 883 files/100 dirs，无本波次写入；
- 正式ZIP共2,776,496,115 bytes，retained partial 1,227,151,376 bytes仍为非最终文件且未复用；
- Python/Node/workspace/npm/diff规定命令通过；skip均为本机Windows symlink权限限制；
- signed final raw query仍未写入仓库，Amendment-01取舍继续有效。

## 2. P1-1：动态signed URL分类只信任`query_present`

涉及：

- `schemas/music/material-acquisition-pin-proposal.v1.schema.json:124-134`
- `tools/music/material_intake/acquisition_wave01.py:1536-1581`
- `tools/music/material_intake/acquisition_wave01.py:1620-1633`

semantic validator只闭合chain首尾；identity对任何`query_present=true`的final/redirect都删除`exact_url_sha256`，没有证明它确属GitHub短期signed release-asset URL。

独立复现把final与chain末项设成稳定`github.com` URL、伪设`query_present=true`，再分别写`222...`与`333...` hash。两份都通过schema与semantic validator，identity相同；第二份被当作幂等，第一份hash留存，新hash未形成冲突。

影响：稳定来源hash仍可被布尔flag排除在provenance冲突闭包之外。它不开放任意下载或ready，因此定P1而非P0。

## 3. P1-2：marker验证与按路径unlink不原子

涉及：

- `tools/music/material_intake/acquisition_wave01.py:948-965`
- `tools/music/material_intake/acquisition_wave01.py:1787-1799`
- `tools/music/material_intake/acquisition_wave01.py:1843-1892`

创建handle在进入受保护body前关闭；清理验证handle也在最终lstat后关闭，随后才按canonical path调用`Path.unlink()`。

独立确定性hook在验证成功后、production unlink前把owner marker替换成foreign普通文件。release正常返回成功，但foreign replacement被删除：

```text
release_returned_success=True
foreign_replacement_exists_after_release=False
foreign_payload_survived=False
```

这违反“foreign/replacement一律不删”，也可能破坏全局预算锁的单一串行域。

## 4. P2-1：0.5秒cleanup deadline可被冻结monotonic越过

涉及`acquisition_wave01.py:80-82,1782-1810`。传入恒定monotonic并持续制造sharing error时，64次×0.01秒实际约0.656-0.672秒才退出；虽然不会无限等待，但超过实现声明和任务冻结的0.5秒hard deadline。

## 5. P2-2：stable identity接受`st_dev=0`

涉及`acquisition_wave01.py:1895-1912`。当前只拒绝`inode<=0`，独立边界`st_dev=0, st_ino=1`返回`(0,1)`，不满足device/file identity均非零的冻结条件。

## 6. 必须返修

1. 动态hash剥离必须由统一URL类别helper根据scheme/host/严格path/query和chain位置判定；稳定`github.com`永不剥离；semantic/identity/writer共用同一规则。
2. Windows marker从创建到body结束持续持有同一ownership handle；验证和删除绑定该handle，禁止再用检查后按path unlink。
3. cleanup使用独立真实monotonic hard clock，attempt上限由deadline/poll共同限制。
4. device和file identity均须严格正数。
5. 修后交同一reviewer第三次只读复验；通过也不等于素材ready。

