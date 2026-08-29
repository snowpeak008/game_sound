# Batch 2 Repair-01 任务书：vocal pre-persist、resolved provider绑定与object-only错误

> 状态：独立审查01 `FAIL（P0=0，P1=2，P2=1）`，立即返修。  
> 实现者：原Batch 2 Codex 5.6 Terra（max）子 Agent。  
> 目标：只关闭`BATCH2-independent-review-01-report.md`三项finding，不扩展Batch 3/arranger/material/worker范围。

## 1. 必读与范围

完整重读Batch 2原brief、实现报告、独立报告01、当前diff与相关application/schema/IPC/frontend/tests。

允许最小修改：

- `crates/application/src/music_generation_entry.rs`、`music_arrangement.rs`及必要module tests；
- private arrangement extension schema与Batch0 fixture/tests；
- desktop `apps/desktop/src/ipc/generation.ts`及对应JS tests；
- 若IPC object error golden需要，允许只改对应test，不改production wire形状；
- Repair-01实现报告。

禁止修改worker/model/material/offline-cache/outputs/evidence、route矩阵、MCP工具名、SFX合同、ProjectDocument CAS/JCS、真实音频。共享脏树无关内容不清理、不回滚。

## 2. P1.1 vocal execution text必须在CAS前闭合

### 2.1 最终请求与draft分离

Expert draft在Prompt Writer前按合同保持`lyrics=null`，因此不能粗暴让通用draft validator拒绝所有vocal null。新增明确的**execution-stage vocal/lyrics validator**，只在远端文本写回后、任何Batch 1 prepare/persist/dispatcher之前调用。

冻结语义：

- `lead_vocal|lead_duet`：最终`lyrics`必须为trim后非空、长度/字符边界继续由本地validator控制；
- `instrumental`：不得因缺歌词使用vocal路径；legacy`[Instrumental]`仍只在adapter一次性投影，不能写回；
- Prompt Writer `null|""|whitespace` 对vocal返回稳定typed `ARRANGEMENT_PLAN_INVALID`（或现有等价本地合同错误），field=`lyrics`，安全guidance；
- 远端文本仍不能改变vocal presence/profile/policy/scope/controls。

该validator还应在最终direct execution submit的durable边界被调用，保证任何新private internal submission都不能持久化`instrumental=false + lyrics=null/empty`。不得影响纯preview或Expert draft preflight。

### 2.2 raw/load defense

private internal submission/load validator必须拒绝：

- vocal+null；
- vocal+empty/whitespace；
- 任何试图以`[Instrumental]`修补vocal的记录。

已有毒record只能稳定fail-closed，不能自动改写为instrumental或伪造歌词。本轮不迁移/删除用户ProjectDocument。

### 2.3 必测

- writer返回null/empty/whitespace：writer=1，ProjectDocument文件/revision/candidate/outbox/dispatcher/engine=0；
- 同request ID在writer修正后可正常再次调用并形成单logical job；
- vocal真实歌词正常；instrumental null正常且durable仍null；
- raw毒record load fail-closed；
- storage/dispatcher failure语义和Batch1 durable recovery无回归。

## 3. P1.2 resolved provider成为private durable事实

### 3.1 数据合同

在private `InternalMusicSubmissionV1`/raw/schema/projection中增加bounded `resolved_prompt_provider_id`：

- Expert Prompt Writer提交：必须为实际选中的canonical provider ID；
- 非Prompt Writer/direct提交：必须为null；
- 与`expert_draft_fingerprint_sha256`成对条件约束，不能一有一无；
- 进入canonical persistent fingerprint、decode/load/restart/tamper校验；
- private/crate-owned，不能Deserialize为外部可构造authority，不能出现在IPC/MCP request或candidate projection。

旧Batch 2 records缺该required事实按现有source-development策略稳定fail-closed，不静默猜默认provider。

### 3.2 首次与重放流程

实现必须同时满足idempotency与provenance：

1. local draft/context检查；
2. 先只读查找同request ID的validated Expert record：
   - 已存在且caller provider=`None`：取record内resolved ID，重算draft fingerprint并复用旧prompt/lyrics/pending或accepted；不查询新默认、不联网；
   - 已存在且caller显式ID：必须与record resolved ID一致，否则pre-network conflict；
   - draft/context/route任一变化仍conflict；
3. 不存在record：按冻结顺序执行ModelPack→route→本地provider resolution；以**实际resolved ID**计算draft fingerprint；
4. Prompt Writer成功后把resolved ID与prompt/lyrics/完整execution事实一起原子写入Batch1 pending；
5. dispatch failure/restart继续同ID、同resolved provider、同prompt和logical job。

不得建立request→provider内存map或sidecar；authority必须来自strict ProjectDocument record。provider在重放时已被删除/禁用也不应迫使重新联网，只要validated record已经持有完成文本；这是旧attempt的durable recovery，不是新调用授权。

### 3.3 必测

- caller None首次默认writer-a：record/fingerprint明确绑定writer-a；
- accepted replay后默认切writer-b：仍复用writer-a record，writer调用不增加；
- dispatch pending/restart后默认切换：仍恢复同attempt/同receipt；
- caller显式writer-a→writer-b：联网前conflict；
- 无record且默认改变：实际当次resolved ID正确进入新record；
- provider ID tamper/missing/unknown字段、hash不一致、pair条件错误load fail-closed；
- IPC/MCP JSON注入`resolvedPromptProviderId`严格拒绝；
-同ID并发默认选择只有一个durable绑定和一个logical job。

## 4. P2 object-only frontend CommandError

修改`normalizeCommandError`：

- plain object按严格字段/enum/bounds读取真实Tauri `CommandErrorDto`；
- `string`或`Error.message`不做`JSON.parse`，不恢复code/packId/capability/guidance/profile/route/policy/scope；
- 文本只产生generic stable code（如`IPC_ERROR`）和bounded message；
- malformed object、unknown typed值、数组/null同样generic fail-closed；
- 删除`readCommandErrorJson`或等价message parser。

必测：

- 真实object保留全部合法typed字段；
- JSON string与`new Error(JSON string)`不能伪造typed字段；
- 普通string/Error保留安全message但无typed guidance；
- ModelPack/route UI对真实object仍显示正确guidance；
- SFX/provider/普通job错误无回归。

## 5. 回归与报告

至少执行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test -p timbre-ipc --locked --offline
cargo test -p timbre-mcp-server --locked --offline
cargo test --workspace --locked --offline
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- crates/application crates/infrastructure crates/ipc crates/mcp-server apps/desktop tests schemas plan/pop-arrangement-quality
```

重跑MCP 50×8 accepted与fail-closed压力；列出所有skip/ignored与禁止区域审计。不得用删除旧测试维持计数。

完成后写`BATCH2-repair-01-implementation-report.md`，逐项给RED→GREEN、production harness、record字段/fingerprint/restart、vocal零副作用和frontend object/string矩阵；停止写入，不自判PASS，交回同一独立reviewer复验。

