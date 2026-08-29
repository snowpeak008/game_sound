# Batch 4A Wave 01A Amendment 01：GitHub signed final URL 的安全记录

> 日期：2026-08-10。
> 原因：独立复验发现任务书“exact final URL”与“不得持久化凭据/不稳定秘密”的安全要求冲突。

## 1. 决策

GitHub release asset 的最终 `release-assets.githubusercontent.com` URL 含短期 signed query。该 query：

- 不是稳定来源身份；
- 过期后无法重放；
- 可能含临时签名/JWT/权限与有效期参数；
- 不应进入版本控制、proposal、日志或用户可复制合同。

因此永久 proposal 必须记录：

1. 精确且稳定的初始 `github.com/{owner}/{repo}/releases/download/{tag}/{asset}` URL；
2. owner/repo/tag/full commit、release ID、asset ID/name/API size；
3. 每一跳的 scheme/host/path、`query_present`；
4. 包含 query 在内的完整 URL SHA-256，用于证明本次运行中的一致性检查；
5. 最终 archive SHA-256/bytes。

**禁止**在仓库文件中记录原始 signed query、signature、JWT、cookie或token。独立 reviewer 应通过新的官方 HEAD/redirect只读请求验证相同 initial URL仍落到允许的 final host/path；每次签名不同是预期，不要求 URL hash跨时相同。

release/asset identity + initial URL + content hash 是长期 provenance；signed final URL只属于瞬时传输证据。无需为了保留它而新建包含秘密的 evidence 文件。

## 2. 测试/复验

- proposal 中不得出现 `sig=`、`jwt=`、SAS query key或完整 signed query；
- final/redirect URL summary 必须 strict、host allowlisted、path非空、query flag准确、full-URL hash为lowercase SHA-256；
- fake redirect tests仍要验证signed query实际参与运行时URL hash和下载请求，但序列化时只输出摘要；
- 初始URL、release/asset ID、archive SHA/bytes任一变化仍构成proposal差异/冲突；
- 本 amendment 不放宽任意URL/redirect/proxy/credential边界，也不改变registry 0-state。

