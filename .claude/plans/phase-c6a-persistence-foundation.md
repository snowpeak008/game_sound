# Plan C6a: 持久化基座 — ProjectDocument 聚合 + Store + job/结果持久化

> 角色: **Codex worker 执行, Claude leader 验收**。C6(数据闭合)拆两批的**第一批**。目标: 建 Rust 权威的 ProjectDocument 聚合 + 磁盘 store(架构 D4 的运行时 SSOT), 把现在**纯内存**的 job ledger / 生成结果迁到持久化, 达成"重启后草稿/结果/历史 job 可恢复"。C6b(下一批)再做 SA3 ModelPack promotion + peak/preview cache + GUI/MCP 同一投影接线。架构依据 `.claude/design/target-architecture.md` D3(schemas SSOT)/D4(数据层权威=Rust repository)。

## 现状(来自 leader 探查)
- **job ledger 纯内存**: `crates/application/src/generation.rs` 用 `jobs: Mutex<HashMap<JobId, JobEntry>>`(约 line 583), 进程退出即丢。这是"重启可恢复"的核心缺口。
- **无 ProjectDocument 的 Rust 实现**: `crates/domain` 只有 Asset/Track/Clip/ids/time; 无 document 聚合、无 store。
- **SSOT schema 已存在**: `schemas/project/project-document.v1.schema.json`(顶层必填: schema_version, project_id, revision, display_name, saved_at, audio_settings, assets, timelines, characters, character_voice_assignments, extensions)。
- 组装入口: desktop `apps/desktop/src-tauri/src/lib.rs` 与 `crates/mcp-server` 都用 `GenerationService::new(engine, output_dir)`; output = `$APPLOCALDATA/com.timbre.desktop/generated`。

## Leader 已定的关键决策(照此, 不要另选)
1. **ProjectDocument 建模照 schema v1**, 字段语义以 `schemas/project/project-document.v1.schema.json` 为准(D3 SSOT)。**Timbre 1.0 不做角色配音**: `characters`/`character_voice_assignments` 为满足 schema required 保留为空(空对象/空数组), 不实现配音功能, 不复活 dialogue。生成草稿/结果落在 `assets`(音频产物)与 `extensions`(生成参数草稿/job 关联)中。
2. **Store 落地形式 = 单文档 JSON 持久化到磁盘**(Rust 权威 repository, D4)。路径 = `$APPLOCALDATA/com.timbre.desktop/project/project-document.json`(与 generated 目录同根)。写用**原子写**(临时文件 + rename)防半写损坏。读缺失时初始化一个空文档。
3. **job / 生成结果迁到持久化**: job 状态机(queued/running/succeeded/failed/cancelled + progress/stage/result/error)与生成结果记录, 在状态变更时**同步落盘**到 ProjectDocument(或其关联区)。重启后新建 service 能从 store 恢复历史 job 与结果, `get_job` 对已完成 job 仍可查。**保持 C1–C5 的 command/DTO 契约签名不变**——持久化是 service 内部行为, 不改 `generate_*`/`get_job`/`cancel_job` 的对外签名。
4. **不破坏双入口一致性**: GUI 与 MCP 仍共用同一 `GenerationService`/store 装配; store 路径二者一致, 保证同一份 ProjectDocument。

## 任务
- **T1 domain**: 在 `crates/domain` 建 `ProjectDocument` 聚合 + 值类型(revision、audio_settings、asset 记录、timeline、extensions 等), 照 schema v1。类型安全、不变量(如 revision 单调、48kHz frame 语义复用现有 domain time)。加单测覆盖构造/不变量。
- **T2 infrastructure store(D4 权威 repository)**: 建 `ProjectDocumentStore`(trait/port + 磁盘实现): `load()`(缺失→空文档)、`save(&doc)`(原子写)、必要的 upsert job/asset 方法。JSON 序列化与 schema v1 对齐(serde, camelCase 或 schema 指定的命名——**以 schema 字段名为准**)。加单测: 往返(save→load 等价)、原子写不损坏、缺失初始化。
- **T3 application 接线**: `GenerationService` 持有 store(构造签名可**新增**一个 store 参数或用带默认的构造, 但**不改** `generate_music/generate_sfx/get_job/cancel_job` 的对外方法签名与返回 DTO)。job 状态每次变更 + 生成结果落盘。新增内部逻辑: 启动时从 store 恢复已有 job/结果。加单测: 生成→落盘→用新 service 实例 load→`get_job` 可查到(**模拟重启恢复**, 用 mock engine, 不依赖 GPU)。
- **T4 组装更新**: desktop `lib.rs` 与 `crates/mcp-server` 组装处传入 store(指向同一 project 路径)。二者仍共用一致装配。若 `GenerationService::new` 签名变化, 同步更新这两处 + `crates/ipc` 与相关测试, 保持编译。
- **T5 验证 gate**(不绿不提交):
  1. `cargo build --workspace --offline` 绿。
  2. `cargo test --workspace --offline` 绿, **含新增**: domain ProjectDocument 单测、store 往返/原子/缺失单测、application "模拟重启恢复" 单测。
  3. 前端 `npm run build` 绿(C6a 不动前端, 确保没连带破坏)。
  4. **可选真实手验**(GPU 空闲时): 真跑一次 SA3 生成→确认 project-document.json 落盘且含该 job/结果; 重启进程(或新 service 实例)确认可恢复。GPU 忙则用 mock 恢复测试代替并说明, 不抢占。
- **T6 收尾**: commit 到 `cleanup/phase-b`, message `feat(c6a): project document store with persistent job ledger`, 末尾加:
  `Co-Authored-By: Claude Opus 4.8 (1M context) <noreply@anthropic.com>`
  `update_task_binding` 标 completed + `report_to_leader`(401/leader 未找到就把摘要打印终端): 新增文件、store 路径与格式、改了哪些组装处、build/test 结果、重启恢复验证方式。

## 授权(避免来回拉锯)
**授权你自主修复所有你在 C6a 引入的琐碎不一致**(缺 feature/import/workspace members/组装处签名连带更新/lint 小错等), 一路修到全部 gate 绿, 不要逐错停工。只有三种才停下报 leader:
(a) 需要**改动 C1–C5 对外 command/DTO 契约签名**(内部 service 构造可改, 对外 command 签名不可改);
(b) 需要联网安装依赖;
(c) schema 与 Timbre 1.0 产品范围有真实冲突无法调和(如 schema 强制某字段但产品不做), 或 GPU 忙无法做可选真实手验。

## 硬约束
- **离线**: 不加需联网的依赖(serde/serde_json 已在; 若需其他, 先报 leader)。
- **Timbre 1.0 身份**: 全用 `timbre-*` 命名, 注释不引旧 phase/P 编号 / 旧项目名; 不复活 dialogue/角色配音(characters 仅置空占位)。
- **Rust 权威 · 薄 adapter**: 持久化逻辑在 domain/infrastructure/application, 不在前端/adapter; 对外 command 契约不变。
- **不越界(留给 C6b)**: 不做 SA3 ModelPack promotion、不做 peak/preview cache 收口、不做 GUI/MCP document 投影 UI。本批只做"持久化基座 + 重启可恢复"。
- **不碰** `.project-evidence/`、`.claude/`、`licenses/`、模型缓存、`offline-cache/`。
- 任一 gate 不绿或遇上述停止情形, 立即停下贴完整错误, 不硬改对外契约、不强行提交。

## 验收(leader 侧独立核对)
- git 看 commit 真建了 domain ProjectDocument + infrastructure store + application 持久化接线; C1–C5 对外 command 签名未变(diff 检查 ipc/mcp-server 对外未破)。
- leader 侧重跑 `cargo build/test --workspace --offline` 复核绿, 确认"模拟重启恢复"测试真断言了 load 后可查。
- 检查 store 路径/原子写; 确认无联网依赖混入 Cargo.lock。
- 双入口: desktop 与 mcp-server 组装指向同一 project 文档路径。
