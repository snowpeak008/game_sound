# Batch 4A 获取 Wave 01B 任务书：blocked archive安全分层检查与canonical subset proposal

> 状态：Wave 01A 已于第三次独立复验 `PASS（P0=0/P1=0/P2=0）`，本任务获准派发。  
> 执行者：Codex 5.6 Terra（max）子 Agent。  
> 性质：只读检查已固定的六个quarantine ZIP，生成新的inspection/subset proposal；**不更新registry、不写vendor、不准入、不运行素材或音频**。

## 1. 背景与目标

Wave 01A已经证明六个官方release archive的来源、完整archive SHA/bytes、下载/并发/隔离边界可信，但六项全部在通用archive门禁前置停止：

- 四个archive首遇显式目录项；
- Swirly首遇`.xml`；
- Virtuosity首遇`.xml`，且archive另含FLAC等尚未进入intake v1的格式。

这些blocked状态是正确的fail-closed，不得直接放宽通用intake。Wave 01B的目标是增加一个**只针对六个exact archive、只读、无提取/无准入**的inspection层：

1. 严格验证并分类显式目录项；
2. 将运行时候选文件、许可/说明、GUI/其他非运行时附属文件分开；
3. 对SFZ和WAV复用既有严格检查，生成完整引用闭包；
4. 对FLAC、Kontakt、XML/PNG/PDF等不受intake v1支持的内容明确保留blocked/excluded，不猜测兼容；
5. 为每个source生成canonical subset proposal，供下一名reviewer决定是否可进入未来Wave 01C pin/promotion任务。

本任务结束时仍可六项全部blocked；“精确知道为什么不能继续”是合法结果，不能为了推进而放宽格式或许可边界。

## 2. 冻结输入

public API只能接受以下六个source ID，并由代码内置派生exact SHA文件名、bytes和固定quarantine root；调用方不能传archive path、root、URL或hash：

| source ID | archive bytes | SHA-256 |
|---|---:|---|
| `virtuosity-drums` | 1,227,151,376 | `c6c5d0fe11a394e94be3146a950c3377ec102cb57d189d5a23cec26183d1963a` |
| `swirly-drums` | 868,594,745 | `dbeb1ad04052da1bada490ced8cc7d9fdd3b21ea90f7c6020269968b70f836c3` |
| `growlybass` | 167,454,256 | `b92dca75494fa39d6e8d8b8addaabfe70c5aaa59b5f9a0f624be6de51a2374bc` |
| `swagbass` | 144,579,232 | `4b4db964413be99a597da246651961e1c4dbb0004db49daccd11387c5f9a535a` |
| `dsmolken-double-bass` | 265,232,156 | `380986bb52ee6b6469d28e9089792a3ed37cbd163fe5a19160bf4f98785e7ccb` |
| `emilyguitar` | 103,484,350 | `ffef3b28972763820bee73660a25cf47ea6e13b184342fd5d325a5631598cacb` |

明确排除并且不得打开、重命名、删除或复用：

`offline-cache/material-intake/quarantine/virtuosity-drums/c93a12af866a9e8e84b14e1469f3c26d.partial`

开始与结束均只读复算六个正式ZIP的bytes/SHA和partial的identity/mtime/bytes，记录不变量。

## 3. 必读与共享工作树

完整阅读：

1. 根规则、AI_README、memory INDEX、主计划；
2. Batch 4A inventory/local mining/external research；
3. intake framework原brief、三轮repair/独立PASS报告；
4. Wave 01A原brief、三个repair/amendment/implementation、三次独立报告；
5. `tools/music/material_intake/**`、全部material schema/tests；
6. registry、Wave manifest、六份blocked proposal、intake README；
7. 当前dirty tree与`.gitignore`。

保留所有共享修改，不清理/回滚。只修改本任务授权的新inspection代码/schema/proposal/tests/报告；若确需改共享safe helper，先报告主Agent，不自行扩大范围。

## 4. 允许与禁止范围

### 4.1 允许

- 新增严格`material-archive-subset-proposal.v1`及必要的纯inspection schema；
- 在`tools/music/material_intake/`新增独立Wave 01B只读inspector，或增加封闭的新模块；
- 在`workers/instrument-render/intake/`新增Wave 01B frozen manifest、六份inspection proposal和README补充；
- 新增tiny自制ZIP/SFZ/WAV fixtures、Python/Node tests；
- 只读打开六个SHA-named ZIP并流式读取entry内容；
- 写本批实现报告。

### 4.2 禁止

- 不修改`material-source-registry.v1.json`的任何状态/pin/policy/hash/layout/license/readiness；
- 不写`workers/instrument-render/vendor/**`或任何产品ModelPack；
- 不修改六份Wave 01A proposal、六个ZIP或retained partial；
- 不联网、不重新下载、不接受URL/path/root/header/proxy/token/cookie；
- 不调用shell/PowerShell/7z/tar/Expand-Archive解压，不执行archive内容；
- 不运行sfizz、worker、FFmpeg、模型、GPU、音频生成/试听；
- 不实现通用XML/PDF/PNG/Kontakt parser，不把这些文件交给运行时；
- 不把FLAC标为WAV或兼容，不以文件扩展名替代安全parser；
- 不修改`outputs/**`、`evidence/**`、模型目录、`BBBBILD_SOUND/**`；
- 不把proposal写成`acquired/compatible/role_ready/ready`。

## 5. 只读archive边界

1. 每次打开前逐级`lstat`，拒绝symlink/reparse/special file；文件名必须exact `<sha256>.zip`，bytes和完整streaming SHA必须匹配冻结值。
2. 使用Python stdlib`zipfile`的真实central directory；不允许tar/7z/rar、自定义假manifest或shell解压。
3. 复用现有path/NUL/backslash/absolute/traversal/device/ADS/control/NFC/case collision/encryption/link/special/nested archive/script/LFS/bomb/entry-count/depth/size/ratio检查；不能因“只读”降低门禁。
4. 每个entry按固定chunk流式读取、hash和计数；不整包或整entry无限读入内存。文本有单独小上限；WAV/SFZ复用已有bounded parser。
5. inspector不把entry写到磁盘；只生成bounded JSON proposal。若测试需要临时文件，只能用自有system temp并原子清理，不接触真实vendor。
6. 同source并发检查必须得到同一canonical proposal或稳定idempotent结果；不得覆盖不同content/manifest版本。

## 6. 显式目录项合同

Wave 01B不是“允许所有目录entry”。一个directory entry只有同时满足以下条件才能分类为`validated_directory_metadata`：

- canonical safe relative path，以单一`/`结尾；根/空名拒绝；
- compressed size=0、uncompressed size=0、CRC=0；
- 未加密，无data descriptor/body；
- external attributes明确是directory或不与directory语义冲突，绝非symlink/device/FIFO/socket；
- 名称通过NFC/case/device/ADS/control/depth/length检查；
- 不与file、另一目录或规范化名称collision；
- 所有非空parent关系一致；
- 计入entry/depth/budget；
- inspector不依据它调用path mkdir，也不将其复制到runtime subset。

非零body、错误attribute、missing trailing slash、duplicate、collision、path unsafe或unknown metadata均整项blocked。tiny fixtures必须覆盖Unix/DOS directory、symlink伪装、nonzero、CRC、case/NFC collision和file/dir同名。

## 7. Entry分类与canonical subset

每个非目录entry必须恰好属于一类，未知扩展/路径整体fail-closed：

### 7.1 `runtime_candidate`

- `.sfz`：只用既有restricted SFZ parser；include/default_path/sample/macro/opcode/header/URI/path动态表达全部按现有边界；
- `.wav`：只用既有strict RIFF/RF64/PCM parser与exact closure；orphan样本也必须完整验证；
- license/readme本身不属于runtime candidate。

SFZ引用闭包必须列出每个sample path、格式、entry SHA/bytes和是否可由当前parser验证。所有runtime candidate entry canonical排序并进入subset hash。

### 7.2 `excluded_ancillary`

仅可对封闭扩展/路径类别进行**原始bytes hash与大小分类**，不得解析或执行：

- GUI XML与`*.bank.xml`；
- GUI PNG；
- PDF文档；
- Kontakt `.nki/.nkr/.nkc`；
- 明确的README/许可文本在完成第8节后单列为legal metadata。

`excluded_ancillary`不进入未来runtime subset，不能被SFZ include/sample引用。XML即使文本看似安全也不进入runtime；不得因此给sfizz compatibility结论。

### 7.3 `unsupported_runtime_dependency`

- `.flac`及任何SFZ实际引用的非WAV sample；
- 当前restricted parser无法闭合但可能属于合法runtime的格式/语法。

本批只记录path/hash/bytes/reference关系和stable blocker，不实现FLAC decoder/parser，不把它降级为ancillary。存在任何被选SFZ引用的unsupported runtime dependency时，该source最多为`blocked_runtime_dependency`。

### 7.4 `forbidden`

嵌套archive、script/executable、HTML、shortcut、link、unknown扩展、绝对/URI引用、LFS pointer、special file等维持整项blocked，不能“排除后继续”。

## 8. 许可与来源检查

每个source必须唯一定位许可文本与可选README：

- license path必须safe且唯一，strict UTF-8或明确blocked，size受限；
- 记录完整text SHA-256、archive entry SHA、bytes、检测到的SPDX/CC0标识与attribution/obligation摘要；
- 与Wave 01A frozen repo/tag/commit/archive和registry canonical hash闭合；
- 同一CC0模板的换行/尾空白差异不能静默归一为同一hash；
- 本任务可写`license_evidence_status=requires_independent_review|blocked`，不得写最终legal approval；
- 许可缺失、多个候选、文本与声明冲突、README附加限制或unknown obligation均blocked。

不联网补许可，不从GitHub页面替代archive内文本，不代用户/法务作最终解释。

## 9. Proposal合同

新增proposal至少包含：

- schema/proposal/source/archive/frozen-wave identities；
- inspector version、limits version、registry canonical hash；
- central-directory统计、validated directory metadata清单/摘要；
- root layout、license evidence；
- runtime candidate SFZ/WAV清单、闭包与hash；
- excluded ancillary逐类count/bytes/hash清单；
- unsupported runtime dependencies与forbidden blockers；
- canonical runtime subset SHA-256（只有subset完整时非null）；
- status仅允许：
  - `requires_independent_review`；
  - `blocked_archive`；
  - `blocked_license`；
  - `blocked_sfz_closure`；
  - `blocked_runtime_dependency`；
- non-claims：未acquire、未promote、未兼容、未听审、未角色ready、未产品ready；
- 下一步建议只可为`independent_review|flac_parser_required|sfz_contract_required|license_review_required|remain_blocked`。

schema必须`additionalProperties:false`，完整nullable required、所有数组/字符串/映射有上限。canonical proposal不能含绝对路径、mtime、随机数或当前时间；receipt时间如需要必须在proposal identity之外。

重复相同输入字节级相同；相同source但archive/manifest/registry/inspector任何identity变化必须proposal conflict，不覆盖旧文件。

## 10. 预期真实分类边界

只作为检查预期，不是结果硬编码：

- DSmolken、Emily、Growly、Swag：显式目录项若满足第6节，可继续检查SFZ/WAV/license；
- Swirly：XML/PNG/PDF/Kontakt可作为excluded ancillary，SFZ/WAV closure独立检查；
- Virtuosity：GUI XML/PNG/PDF可excluded，但SFZ若引用FLAC必须`blocked_runtime_dependency`，不得声称subset ready；
- 任一archive出现额外unknown/forbidden内容时按实际结果blocked，不因本表放行。

## 11. 测试矩阵

### 11.1 API与固定输入

- 六source exact映射；unknown/case/traversal拒绝；
- public API无path/hash/root/URL参数；
- missing/wrong bytes/wrong SHA/link/reparse/special/partial拒绝；
- retained partial从未打开，identity/mtime/bytes不变。

### 11.2 Archive与directory

- 现有全部ZIP安全反例无回归；
- valid Unix/DOS zero directory；nonzero size/CRC/body、symlink/special、file-dir/case/NFC collision拒绝；
- exact/max+1 entries/bytes/depth/path/ratio/text/chunk limits；
- concurrent/read error/cancel/deadline不留下产物。

### 11.3 分类/SFZ/WAV/legal

- 每个entry恰一类；unknown/forbidden整项拒绝；
- ancillary不能被SFZ引用，不能进入runtime subset hash；
- WAV orphan/RIFF/RF64/odd padding/truncation/tail全量；
- SFZ include/sample/default_path/dynamic/URI/opcode边界；
- FLAC reference稳定blocked而不是WAV/ancillary；
- license 0/2/非UTF8/超限/hash/声明冲突；
- canonical ordering/hash、same retry、different registry/manifest/inspector conflict。

### 11.4 Schema与真实六ZIP

- Python与Ajv strict同矩阵、unknown/max+1/status conditional；
- 六份真实proposal逐一schema/semantic验证；
- 真实检查只读，registry仍18/0/0/0/pins0，vendor与partial统计/identity不变；
- 不运行任何素材、worker或音频。

## 12. 执行顺序

1. 先写schema、tiny fixtures和纯离线tests；
2. 实现固定source只读inspector；
3. 先对tiny fixture全绿，再逐个真实ZIP检查；一个source失败不放宽其他source；
4. 写六份proposal后停止，不调用production intake、不改registry/vendor；
5. 执行全量回归和scoped diff；
6. 写精确实现报告，列出每source状态、runtime/ancillary/unsupported统计与non-claims；
7. 由另一名Terra/max reviewer独立只读复验；实现者不得自判PASS。

## 13. 规定命令

至少执行：

```powershell
python -m compileall tools/music/material_intake
python tools/music/material_intake/run_batch4a_tests.py
python -m unittest discover -s tests/python -p "test_material_acquisition_wave01*.py"
node --test tests/js/material-intake-batch4a.test.mjs
node --test tests/js/material-acquisition-wave01.test.mjs
node --test tests/js/material-acquisition-wave01b.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality
```

真实六ZIP检查必须单列耗时/最大内存/读取bytes，并确认0网络。所有skip逐项解释；Windows symlink privilege skip不能替代ZIP metadata link反例。

## 14. 退出标准

- 六个exact archive只读检查可重复、bounded、无路径/执行面；
- 目录entry只有严格metadata语义，不进入runtime subset；
- SFZ/WAV、legal、ancillary、unsupported/forbidden分类互斥且闭合；
- FLAC/XML/Kontakt/PDF/PNG没有被误判为runtime-ready；
- 每source有strict proposal和精确blocker/non-claims；
- registry/vendor/ZIP/partial/outputs/evidence零改，准入仍为0；
- 全量离线测试通过；
- 独立review P0/P1/P2均为0后，主Agent才可另写Wave 01C pin/promotion任务书；Wave 01B PASS本身仍不准入素材。
