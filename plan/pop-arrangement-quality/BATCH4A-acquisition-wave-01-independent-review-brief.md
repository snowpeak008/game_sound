# Batch 4A 获取 Wave 01A 独立复验任务书

> 执行者：与实现者不同的子 Agent（Codex 5.6 Terra，max）。
> 性质：只读安全、来源、合同与实物哈希复验；不得修实现、不得批准 registry、不得移动 archive 到 vendor。

## 1. 前置条件

只有实现者完成 `BATCH4A-acquisition-wave-01-brief.md`、停止写入并提交精确文件/网络/测试报告后才开始。先完整阅读根规则、主计划、外部研究报告、intake framework 三轮 review/repair、Wave 01A brief 和当前完整 diff/未跟踪文件。

## 2. 最终裁决

报告必须给：

- `PASS` 或 `FAIL`；
- P0/P1/P2 数量；
- 每个 finding 的文件/行号、真实复现、影响、最小修复；
- 六个 source 各自 `reviewable/blocked` 及原因；
- registry 与 vendor 的实际统计；
- 所有命令、真实网络 host、skip/环境限制。

任何 P0/P1/P2 未关闭即 `FAIL`。`blocked` source 本身不等于失败，只要系统如实 fail-closed、没有猜测/放宽/伪 pin。

## 3. P0 审查

### 3.1 任意网络/路径/凭据能力

独立证明 production/public API 不能接受：

- 任意 URL、host、repo/tag/asset、文件路径、output/vendor/quarantine root；
- header、cookie、token、username/password、proxy、CA-disable/TLS-disable；
- shell/command/subprocess argument；
- caller-supplied redirect allowlist或 wildcard host。

用 Python signature/introspection和实际调用复现；不能只读 README。unknown/case/traversal source ID 必须在联网前拒绝。

### 3.2 SSRF/redirect/代理

用本地 fake HTTP server/monkeypatch 独立攻击：HTTP downgrade、userinfo、IP literal、非默认端口、scheme-relative、redirect loop、非 allowlist host、host suffix欺骗、DNS/URL parser ambiguity。检查标准库 opener是否读取 `HTTP_PROXY/HTTPS_PROXY/ALL_PROXY/NO_PROXY`；实现必须显式禁用环境代理。禁止真实向攻击目标发请求。

### 3.3 隔离区路径与提交

- 固定 quarantine path只能由封闭 source ID/hash派生；
- 逐级 symlink/reparse/special-file/foreign partial拒绝；
- partial不能被视为complete；
- atomic rename是commit point，成功后结果与文件系统一致；
- 不能递归删除unknown/foreign path；
- concurrency/retry不能覆盖同 source不同内容或同 hash不同metadata。

## 4. P1 审查

### 4.1 官方 release 身份

对每个 reviewable source，独立查询官方 GitHub API/项目 release页面：

- owner/repo/tag与 brief完全一致；
- lightweight/annotated tag解引用到记录的完整commit，且匹配冻结短前缀；
- release ID、asset ID/name/size、initial URL真实存在；
- 使用 `assets[]` release ZIP，不是 zipball/tarball/source archive/LFS pointer包；
- redirect final host在封闭GitHub release host集合；
- 若多个 ZIP，唯一选择规则没有名称猜测/宽松fallback。

所有外部事实使用官方一手页面/API；不接受搜索摘要、镜像、聚合下载站。

### 4.2 Archive/许可 proposal 闭包

对本地 quarantine archive重新独立计算 SHA-256/bytes，并用只读ZIP central-directory检查：

- proposal hash/bytes/entry/compressed/unpacked counts一致；
- 无 traversal、absolute/device/ADS/NUL、case/NFC collision、link/special、nested archive、LFS pointer、budget越界；
- 唯一 root layout proposal真实；
- license path存在、普通文件、严格UTF-8/size内，license hash与proposal一致；
- license文本确实支持registry声明的CC0样本/映射结论；repo/code许可不能自动替代samples许可；
- proposal registry-entry hash对应当前未批准registry版本；
- non-claims明确，不把下载/CC0/文件闭包写成sfizz兼容、听感、角色或ready。

不得在审查中解压/复制到vendor；如需读取单一license或小文本，使用ZIP member流并受限。

### 4.3 资源与错误语义

独立覆盖：API size和actual size exact/+1、unknown content length、partial read、超时/取消、bad content-length、0/2 ZIP assets、tag/commit mismatch、license 0/2/non-UTF8、foreign partial。所有失败应稳定、无complete archive/proposal，且不能自动放宽下一次。

## 5. P2/合同审查

- pin proposal schema strict compile，`additionalProperties:false`，集合/文本/bytes有边界；
- blocked/requires-review条件不能用null/空字符串绕过；
- proposal deterministic；时间字段与canonical pin事实分离；
- HTTP metadata/ETag仅证据，不代替SHA-256；
- schema、Python validator、Node Ajv在min/max/max+1与unknown field一致；
- ordinary test suite完全离线，真实下载入口不会被`npm test`隐式调用；
- zero-test discovery必须fail；symlink privilege skip如实，ZIP metadata link分支必须实际运行。

## 6. 禁止状态变化

审查结束必须实测：

- registry 仍18 sources；
- `enabled=0`、`acquired=0`、`ready=0`；
- archive SHA/bytes、root、license path/hash pins仍为0；
- `workers/instrument-render/vendor/**`没有本波次新增；
- 没有模型、音频、outputs/evidence/BBBBILD_SOUND写入；
- proposal全部是`requires_independent_review`或`blocked`，没有approved/ready同义词。

## 7. 必跑命令

至少：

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

再以独立脚本重新计算所有本地 proposal/archive hashes；临时 harness只能放系统 temp，审查结束清理自有临时文件，不修改仓库。

## 8. 边界

只读复验允许读取官方网络元数据，但不得登录、下载新的完整archive、接受条款、修改proposal/registry、写vendor或运行模型/音频。发现问题只报告给主 Agent，由原实现者修复。
