# Batch 4A 获取 Wave 01A Repair-01 任务书：稳定 initial URL 身份闭包

> 日期：2026-08-10  
> 执行者：原 Wave 01A 实现子 Agent（Codex 5.6 Terra，max）  
> 触发原因：独立复验 `FAIL`，P0=0、P1=1、P2=0。  
> 目标：只关闭 `BATCH4A-acquisition-wave-01-independent-review-01-report.md` 的 P1；不扩展 archive 兼容性、不批准素材。

## 1. 开始前必读

完整重读：

1. `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
2. `00-development-plan.md`；
3. Wave 01A brief、Amendment-01、实现报告、独立复验任务书和独立复验报告 01；
4. 当前 `acquisition_wave01.py`、两个 Wave schema、冻结 manifest、六份 proposal 和 Wave 01 tests。

先把两项独立复现固化为失败测试，再修改实现。共享工作树有大量无关改动，不得清理、覆盖、回滚或格式化无关文件。

## 2. 允许范围

- `tools/music/material_intake/acquisition_wave01.py`；
- `schemas/music/material-acquisition-wave-manifest.v1.schema.json`；
- `schemas/music/material-acquisition-pin-proposal.v1.schema.json`；
- `workers/instrument-render/intake/material-acquisition-wave-01.v1.json`（仅在 canonical URL 合同确需显式字段时）；
- 恰好六份 `workers/instrument-render/intake/wave-01-proposals/*.v1.json`；
- `tests/python/test_material_acquisition_wave01.py`；
- `tests/js/material-acquisition-wave01.test.mjs`；
- 本批实现报告的 Repair-01 补充。

禁止修改 registry、vendor、intake framework 通用安全门禁、其他 worker/runtime、模型、音频、`outputs/**`、`evidence/**`、`BBBBILD_SOUND/**`、桌面端、Rust、IPC/MCP 和 Batch 1/2。禁止运行模型/音频/GPU。

本返修不需要重新下载归档。优先使用已经校验的 quarantine ZIP 和冻结官方元数据离线重建 proposal；不得删除或复用非最终 partial。若发现无法离线完成，先报告，不得自行扩大网络或文件范围。

## 3. 冻结的 canonical initial URL 合同

对每个 frozen source，唯一合法 initial URL 必须由冻结 manifest 字段逐字派生：

```text
https://github.com/{owner}/{repo}/releases/download/{tag}/{asset}
```

必须同时满足：

- scheme 精确为小写 `https`；
- host 精确为小写 `github.com`；
- 无显式端口，包括 `:443`；
- 无 userinfo、query、fragment；
- path 必须与 owner/repo/tag/asset 的冻结文本逐字派生结果相等；
- 不接受 host case 变体、percent-encoding 替代、`.`/`..`、重复斜线、反斜线、空段或 Unicode/normalization 歧义；
- 不由调用者输入或 URL parser 的宽松等价规则决定 canonical 值。

生产代码应先由冻结字段生成 expected literal，再对观察到/将请求的 URL 做 exact string equality；通用 HTTPS/allowlist 校验只能是附加安全检查，不能替代 exact canonical 比较。

## 4. 持久化与 identity 规则

### 4.1 稳定 initial URL

proposal 必须持久化可以无损重建 stable initial URL 的事实。可选择：

- 直接保存 canonical `exact_url` 加 `exact_url_sha256`；或
- 保存严格 canonical components，并由 schema/validator 证明只能重建唯一 literal。

无论采用哪种表示，proposal identity 都必须包含 stable initial URL 的 exact value 和/或其 full-URL SHA-256。改变 exact URL、任一 canonical component 或 `exact_url_sha256` 必须形成不同 identity，并在已有同 archive/proposal 路径时返回稳定 conflict。

不能继续从 identity 删除 `release.initial_url.exact_url_sha256`。

### 4.2 动态 signed final URL

仍遵守 Amendment-01：

- 不持久化 raw signed query、完整 signed URL、token、cookie、JWT 或签名参数；
- 只保存 final/redirect 的 scheme、allowlisted host、path、`query_present` 和本次完整 URL SHA-256 摘要；
- proposal identity 可忽略仅由短期签名导致变化的 final/redirect full-URL hash；
- final host、path、`query_present`、redirect 结构和 archive SHA/bytes 仍必须参与 identity；
- 不能为了修 initial URL 而把 signed query 写入仓库。

## 5. 必测矩阵

### 5.1 Canonical URL 负例

对同一 frozen source，至少拒绝并证明联网前失败：

- `https://github.com:443/...`；
- `https://GitHub.com/...`、`HTTPS://github.com/...`；
- query、fragment、userinfo；
- percent-encoded path segment 或 asset；
- `.`、`..`、重复斜线、反斜线；
- tag、asset、owner、repo 任一 case/字符变化；
- 任何可被 URL parser 解释为等价、但不与 expected literal 逐字相等的形式。

### 5.2 Identity 差异矩阵

必须分别证明：

1. initial exact URL 变化 -> identity 不同 / promotion conflict；
2. initial URL SHA-256 变化 -> identity 不同 / promotion conflict；
3. initial components 与 hash 不一致 -> schema或validator在生成/提升前拒绝；
4. 仅 signed final query/full-URL hash 变化 -> identity 相同，可幂等；
5. final host 变化 -> identity 不同或 allowlist 拒绝；
6. final path 变化 -> identity 不同；
7. final `query_present` 变化 -> identity 不同；
8. archive SHA、bytes、release ID、asset ID/name、commit 任一变化 -> identity 不同；
9. 仓库所有 Wave 文件扫描不到 raw signed query/credential 关键词。

### 5.3 六份真实 proposal

使用现有 content-addressed ZIP 和冻结元数据离线重建/更新恰好六份 proposal：

- archive SHA-256/bytes、官方 release/asset identity不得变化；
- 六项继续保持原 `blocked` 原因；
- 不得因本返修重新解释目录 entry、`.xml`、FLAC 或扩展 allowlist；
- 不得生成 root/license/sfizz/quality/ready pin；
- registry 继续 18 sources、0 enabled/acquired/ready/pins；
- vendor 继续零新增。

如 schema 形状确需不兼容变化，应显式版本化，并一次性替换六份 Wave 01 生成 proposal；不得留下新旧两套互相冲突的真相。

## 6. 规定验证

至少执行：

```powershell
python -m compileall tools/music/material_intake
python tools/music/material_intake/run_batch4a_tests.py
python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"
node --test tests/js/material-intake-batch4a.test.mjs
node --test tests/js/material-acquisition-wave01.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality
```

另需报告：

- 两项原 P1 独立复现现已转绿的输出；
- identity 差异矩阵逐项结果；
- 六份 proposal 的 SHA-256/bytes/blocked 原因；
- registry/vendor/partial 的未改变统计；
- 所有 skip 的精确原因；
- 是否联网；若无必要，应为零网络请求。

## 7. 退出标准

- canonical initial URL 只有唯一逐字表示，`:443` 和 host/scheme case 变体均不能进入请求或 proposal；
- stable initial URL 的 exact value/hash 参与 proposal identity；
- signed final URL 的短期 hash 变化仍不会造成假冲突，raw query 仍不持久化；
- 六份 proposal 保持真实 `blocked`，零 registry/vendor/ready 状态变化；
- 全量规定命令通过，scoped diff clean；
- 实现者不自判最终 PASS，完成后交回同一独立 reviewer 做 Repair-01 只读复验。

