# Batch 2 桌面、IPC 与 MCP v2 入口统一：独立审查报告 01

> 日期：2026-08-10  
> Reviewer：不同于实现者的Codex 5.6 Terra（max）子 Agent  
> 性质：只读；未修改仓库、未运行GPU/模型/ACE/sfizz/FFmpeg/音频  
> 裁决：**FAIL（P0=0，P1=2，P2=1）**

## 1. P1：vocal缺歌词在持久化后才失败

位置：

- `crates/application/src/music_generation_entry.rs:308-343`；
- `crates/application/src/music_arrangement.rs:4513-4582`；
- `crates/infrastructure/src/music_arrangement_dispatcher.rs:93-104`。

独立production harness让Prompt Writer返回`{"prompt":"vocal hook","lyrics":""}`。首次Expert vocal提交：

- 返回`ARRANGEMENT_DISPATCH_PENDING`；
- writer调用1次；
- ProjectDocument已持久化1个candidate/outbox；
- raw record中`lyrics:null`；
- dispatcher legacy adapter拒绝vocal无歌词。

同request ID重试仍pending，writer不再调用，记录无法修复或派发。这违反“最终execution request在durable write前完成本地语义验证”。Instrumental sentinel没有泄漏，本finding不是sentinel问题。

最小修复：Prompt Writer结果写回后、Batch 1 prepare/CAS前强制非instrumental vocal具有非空歌词；稳定typed error，candidate/ProjectDocument/dispatcher均0；修正writer后同ID可重新尝试。持久化raw validator也必须拒绝vocal+null/empty的毒记录。

## 2. P1：实际resolved provider未进入持久化指纹/记录

位置：

- `crates/application/src/music_generation_entry.rs:308-323,425-442`；
- `crates/application/src/music_arrangement.rs:3808-3830,4513-4582,5025-5112`。

当前在provider resolve前，用原始`Option<provider_id>`计算draft fingerprint。caller传`None`时，实际默认解析为`writer-a`，但fingerprint只hash`None`，raw internal submission也不保存`writer-a`。

独立harness在首次persist后注入dispatch失败、把默认切到`writer-b`再重试：系统正确复用原pending/原prompt/同logical attempt，但记录无法证明这些文本由哪个实际provider产生。显式`writer-a -> writer-b`已经在联网前正确conflict，不是finding。

最小修复语义：

- 首次无record：保持local/ModelPack/route顺序，解析实际provider后，以resolved ID计算并持久化fingerprint/record；
- 已有validated pending/accepted且caller仍`None`：复用记录中的resolved ID、旧prompt和同logical attempt，不因默认改变而改用新provider或错误冲突；
- caller显式换provider：继续pre-network conflict；
- resolved provider ID为private required事实，进入raw schema、canonical fingerprint、load/restart validator，不能由wire注入。

## 3. P2：前端从message/string JSON恢复typed错误字段

位置：

- `apps/desktop/src/ipc/generation.ts:363-400`；
- 现有复现测试`tests/js/desktop-model-runtime-status.test.mjs:124-140`。

`normalizeCommandError`会对string或`Error.message`执行JSON parse，从非可信文本恢复`code/packId/capability/guidance/route`等typed上下文。正常Tauri 2.11.5 `CommandError: Serialize`已经以JSON object传递，object主路径足够；string fallback不需要伪造typed字段。

最小修复：只从object严格读取typed DTO；string/Error一律降级为generic client/IPC error，保留bounded人类可读message但没有pack/route/guidance等typed字段；删除message JSON parser并反转既有测试。

## 4. 已通过项

- production Tauri只注册v2音乐命令；旧命令只出现在负例/`#[cfg(test)]` seam；
- MCP tool list无旧音乐工具，旧调用稳定`MCP_TOOL_NOT_FOUND`；
- v2入口汇入同一application facade；
- 四个blocked route均`ARRANGEMENT_ROUTE_UNAVAILABLE`，writer/dispatcher/candidate=0；
- preview纯本地，8 sections；
- instrumental sentinel只在legacy adapter；
- delivery authority、outbox/restart/concurrency、IPC camelCase、MCP strict wire、candidate非final文案通过；
- scoped diff无问题，禁止区域未由reviewer读写。

## 5. 验证

- Rust fmt/check、四crate定向与workspace测试：PASS；
- desktop production build：PASS；
- MCP crate accepted 50×8：PASS；实际production binary 50×8共400请求均安全ModelPack fail-closed、candidate/jobs=0；
- Wave01B稳定后最终`npm test`：305 pass、1个既有ModelPack symlink `EPERM` skip、0 fail；
- Rust唯一ignored为既有SA3 GPU E2E，按禁令未运行。

Reviewer的system-temp harness目录因执行环境阻止递归删除而保留；它不在仓库、ProjectDocument或产品root中，后续可按精确路径另行清理。

## 6. 结论

入口切换、route fail-closed和大部分durable边界成立，但两项P1会分别产生毒pending记录与缺失Prompt Writer provenance，一项P2违反typed error信任边界。本批必须由原实现者完成Repair-01并交同一独立reviewer复验，不能启动Batch 3。

