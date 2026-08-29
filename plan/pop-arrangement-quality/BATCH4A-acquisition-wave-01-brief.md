# Batch 4A 获取波次 01 任务书：官方 CC0 release 隔离下载与 pin proposal

> 状态：仅在 Batch 4A intake framework 独立复验 `PASS（P0=0/P1=0/P2=0）` 后派发。
> 执行者：子 Agent（Codex 5.6 Terra，max）。
> 本批是“两阶段获取”的第一阶段，只生成可复验的 pin proposal；**不得自行批准、不得写入 vendor、不得标记 ready**。

## 1. 目标

对首批六个、无需登录/付费/点击同意且研究结论为 CC0 的官方 GitHub release 候选执行受限获取：

1. 只从冻结 owner/repository/tag 的官方 release 元数据解析候选资产；
2. 只把确定的 ZIP release asset 流式下载到固定、gitignored 的隔离区；
3. 计算实际 archive SHA-256/bytes，安全读取 central directory，提出 root layout、license path/hash 等 pin；
4. 生成严格、可重复、不可被误解为准入批准的 `pin proposal`；
5. 保持现有 registry 的 `enabled=0 / acquired=0 / ready=0 / pins=0`，等待另一名独立 reviewer 审核。

本批不把素材接入产品，不运行 sfizz/worker/模型/音频，不做听感批准。后续只有在 proposal 独立复验通过后，主 Agent 才能另写 Wave 01B 任务书，允许更新 registry pin 并调用已验收 intake core。

## 2. 冻结候选

只允许以下六个 source ID，不允许通过 CLI、环境变量、配置文件或重定向增加第七个来源：

| source_id | owner/repository | tag | 研究时 commit 短前缀 | 候选角色 |
|---|---|---|---|---|
| `virtuosity-drums` | `sfzinstruments/virtuosity_drums` | `v0.925` | `9f04cf9` | 通用鼓组 |
| `swirly-drums` | `sfzinstruments/karoryfer.swirly-drums` | `v1.104` | `c40dafe` | Folk/抒情刷鼓 |
| `growlybass` | `sfzinstruments/karoryfer.growlybass` | `v1.002` | `4f48326` | Rock/Pop 电贝斯 |
| `swagbass` | `sfzinstruments/karoryfer.swagbass` | `v1.001` | `9d10fca` | R&B/Rap/Pop 电贝斯 |
| `dsmolken-double-bass` | `sfzinstruments/dsmolken.double-bass` | `v1.001` | `c2985eb` | Folk/Ballad upright bass |
| `emilyguitar` | `sfzinstruments/karoryfer.emilyguitar` | `v1.001` | `b4920dc` | Rock 电吉他 |

短前缀只用于发现阶段的交叉核对；proposal 必须记录 API 实际解析出的完整 40/64 位 commit identity。若 tag 不能可靠解引用到匹配前缀，必须把该 source 标记为 blocked，不得忽略。

以下内容不在本波次：FreePats、AKWF、CC-BY、NC、GPL、SA、custom/unknown、程序化 DSP、真实 Rhodes、钢弦吉他，以及任何网页抓取后猜出的第三方镜像。

## 3. 开始前必读

执行前完整阅读：

1. 根 `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`；
2. `plan/pop-arrangement-quality/00-development-plan.md`；
3. `BATCH4A-external-source-research-report.md`；
4. `BATCH4A-intake-framework-brief.md`；
5. 三轮 intake review/repair 报告与任务书，尤其最终 Repair-03 PASS；
6. `tools/music/material_intake/**`、`workers/instrument-render/intake/material-source-registry.v1.json`、九个 material schema 和 Batch4A Python/Node tests；
7. 当前 `.gitignore` 与共享脏工作树。

发现报告、registry、官方 release 元数据或许可文本冲突时，停止对应 source，不自行选更宽松解释。

## 4. 允许与禁止范围

### 4.1 允许

- 新增一个严格 `material-acquisition-pin-proposal.v1` schema；
- 在 `tools/music/material_intake/**` 增加**仅接受封闭 source ID**的官方 release probe/downloader；
- 在 `workers/instrument-render/intake/**` 增加封闭 Wave 01 manifest、proposal JSON 和说明；
- 增加对应 Python/Node tests；
- 将真实 ZIP 只写入 `offline-cache/material-intake/quarantine/**`；该目录已 gitignored，不是产品运行时输入；
- 在计划目录写本批实现报告。

### 4.2 禁止

- 不得修改 `workers/instrument-render/intake/material-source-registry.v1.json` 中任何 source 的 acquisition policy、hash、bytes、layout、license pin、state 或 readiness；
- 不得写 `workers/instrument-render/vendor/**`、`outputs/**`、`evidence/**`、模型目录或 `BBBBILD_SOUND/**`；
- 不得把 proposal、下载完成或机器检查写成 `acquired`、`compatible`、`role_ready`、`ready`；
- 不得接受任意 URL、文件路径、输出根、header、cookie、token、proxy、证书关闭开关或 shell command；
- 不得用 GitHub source archive、branch ZIP、clone/LFS checkout、镜像或搜索结果替代正式 release asset；
- 不得登录、付款、接受 clickthrough、发送凭据、运行浏览器自动点击或绕过网站限制；
- 不得运行 sfizz、FFmpeg、模型、worker、音频生成或人工听感结论；
- 不得清理/覆盖共享工作树无关修改，不得改写 `outputs/double-channel/**`。

## 5. 网络与下载边界

1. 只允许 HTTPS。
2. 元数据 host 只允许 `api.github.com`；初始 release 链接只允许 `github.com`；asset 重定向只允许 GitHub 官方 release 资产 host（在代码中封闭枚举，至少包括实际观察到的 `release-assets.githubusercontent.com`，不得允许任意 `*.githubusercontent.com` 通配）。
3. 禁止 userinfo、非默认端口、IP literal、fragment、scheme-relative URL、非 allowlist redirect；最多 5 次 redirect。
4. 请求不得携带认证、cookie、用户自定义 header 或环境代理。若标准库会隐式读取代理环境，必须显式使用不读取环境代理的 opener，并测试。
5. 连接/每次读取/整体下载都要有截止时间；每个资产默认整体上限 30 分钟。
6. 先检查 API 声明 size；单 archive 不能超过 registry 当前 `max_archive_bytes`，六项合计隔离预算不超过 12 GiB。未知长度也必须在流式实际计数中受限。
7. 使用固定上限 chunk 流式写入 `.partial`，同步计算 SHA-256/bytes；不得整包读入内存。
8. 固定隔离路径只能由 source ID 派生；目录/文件逐级 `lstat`，拒绝 symlink/reparse/special file；用 exclusive create，完成后同卷原子 rename 为 `<sha256>.zip`。
9. 网络、取消、超时、hash/size、ZIP 或 proposal 失败均保留明确诊断，但不能留下可被下一次当作完整 archive 的文件。partial 的恢复/保留策略要版本化并测试，不能递归删除未知路径。

## 6. Release 与 asset 选择

每个 source 必须：

1. 用固定 repo/tag 查询官方 release；解析 release ID、published time、asset ID/name/size/content type/download URL；
2. 解引用 lightweight/annotated tag 到完整 commit，并验证冻结短前缀；
3. 排除 GitHub 自动生成的 `zipball_url`/`tarball_url`；
4. 只接受 release `assets[]` 中的 `.zip`，且 asset 不是 source/code/maps-only 文本包；
5. 如果没有资产、存在多个无法由封闭规则唯一判定的 ZIP、资产超过预算、release/tag/commit 不一致，输出 `blocked` proposal，不下载、不猜测；
6. 记录完整 HTTP redirect chain、ETag/Last-Modified（如存在）、最终 host、API asset ID、实际 SHA/bytes；ETag 不能代替 SHA-256。

asset 选择规则与预期名称必须落在封闭 Wave manifest；调用者只能传 source ID。首次观察到的名称只是 proposal，不能在同一执行里自动升级 registry。

## 7. 隔离 ZIP 检查与 proposal

下载后必须复用已验收 intake 的 ZIP/path/link/NUL/collision/bomb/LFS/extension/resource-limit 逻辑；不得复制一个更宽松的解压器。Phase A 不提取到 vendor。

proposal 至少包含：

- schema/proposal ID、source ID、状态 `requires_independent_review` 或 `blocked`；
- frozen repo/tag/full commit、release/asset IDs、asset name、exact initial URL；对带短期签名 query 的 final/redirect URL 只持久化 scheme/host/path、`query_present` 与完整 URL 的 SHA-256，禁止把原始签名 query 写入仓库；
- obtained_at、archive SHA-256/bytes、central-directory entry/compressed/unpacked counts；
- 唯一顶层 root proposal；
- archive 内 license path、license text SHA-256、严格 UTF-8/size 状态及与 registry 声明 `CC0-1.0` 的证据摘要；
- allowed extension/header family、SFZ/sample 数量和 LFS/link/special-file 检查结果；
- 当前 registry entry canonical hash，证明 proposal 针对哪一版本；
- 明确 non-claims：没有许可最终批准、没有 sfizz 兼容/听感/角色/路线/ready 结论；
- quarantine 相对定位只使用 source ID + content hash，不暴露任意绝对路径为产品合同。

proposal schema `additionalProperties:false`，所有文本/数组/集合有上限；blocked 与 reviewable 状态用条件 schema，不能用 null/空字符串伪造完整 pin。

重复执行同一 archive 必须字节级生成同一 proposal（除单独 receipt 时间字段外）；同 source/tag 若 content hash 改变，必须 `PROMOTION_CONFLICT`/等价稳定错误，不能覆盖旧 proposal/archive。

## 8. 测试矩阵

至少覆盖：

- 六个 source ID 正确映射；unknown/case-variant/traversal source 拒绝；
- 任意 URL/path/root/header/token/proxy 参数在 public API 不存在或被拒绝；
- API repo/tag/commit/release/asset mismatch；0/2 个 ZIP、source zip、tar、超预算、错误 content length；
- redirect 到 HTTP、IP、userinfo、非默认端口、非 allowlist host、redirect loop；
- 环境代理/凭据不被读取；
- stream exact limit/+1、partial read、socket timeout/cancel、hash/size mismatch、atomic retry/concurrency；
- fixed quarantine path 的 symlink/reparse/special-file/foreign partial；
- 现有 archive/path/NUL/collision/link/bomb/LFS/extension/central-directory 边界无回归；
- root/license 0/2 候选、license 非 UTF-8/超限/hash变化、CC0 文本不匹配均 blocked；
- proposal schema strict、未知字段/超长/max+1/状态条件拒绝；
- 真实 registry 在本批结束仍 18 sources、0 enabled、0 acquired、0 ready、0 pins；
- 测试网络使用本地 fake HTTP server，不访问公网；真实下载命令单独记录，不让普通 `npm test` 联网。

## 9. 执行顺序

1. 先实现纯离线 schema、封闭 manifest、HTTP/redirect/stream/quarantine/proposal 单测；
2. 运行现有 Batch4A 正式 runner、Node/Ajv、workspace tests，确保 framework 无回归；
3. 仅在离线测试全绿后，逐个 source 执行真实官方 probe；一个失败不放宽其他 source；
4. 生成 proposal 后停止，不改 registry、不调用 production intake；
5. 报告每个 source 的 `reviewable/blocked`、下载 bytes/hash、隔离位置和阻塞原因；
6. 交给另一名 Terra max reviewer 做只读网络来源/本地 archive/schema/安全复验。

## 10. 验收命令与退出标准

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

退出标准：

- 离线测试全绿且正式 test runner 非零发现；
- 真实网络只触达冻结官方 hosts，没有 credential/clickthrough；
- 每个成功下载的 archive 有不可变 SHA/bytes/layout/license proposal；
- 所有 proposal 仍是 `requires_independent_review`，registry 仍 0 enabled/acquired/ready/pins；
- 无 vendor/模型/音频/outputs/evidence 写入；
- 实现者不得自判最终 PASS，必须交独立 reviewer。
