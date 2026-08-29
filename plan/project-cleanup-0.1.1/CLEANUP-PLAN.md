# Timbre 0.1.1 去重清理计划

基线：`v0.1.0`，提交 `01fe1dced8c40becc968a622c323af6fd6f522ce`。

## 目标

把仓库从“每个实验批次保存一套实现、验收和产物”收敛为“每项能力只有一个正式入口、一套权威合同和一组行为回归”。音乐与音效都适用。

## 当前实现的机械定义

一个实现只有满足下列至少一项才保留：

1. 从桌面端、MCP 或正式 worker 入口可达；
2. 被当前 Rust application/infrastructure authority 调用；
3. 是当前入口直接加载的 schema、registry、配置或素材；
4. 是验证上述当前行为所必需的最小测试或 fixture。

仅被历史 Batch/PX 报告、历史输出或自己的单个测试引用，不构成当前实现。

## 保留边界

- 桌面端当前 React/Tauri 可达闭包；
- Rust workspace 的生成、项目存储、MCP、音乐编排、通用 SFX 与 system-interaction 正式 authority；
- `workers/music`、`workers/sfx`、`workers/instrument-layer` 当前本地执行入口；
- 当前 schema、生产 registry、CI/schema 工具和必要 fixture；
- `plan/local-sfx-authoring-platform` 当前开发设计；
- 法务文本、第三方许可证和源代码归属信息。

## 删除边界

1. 历史 `outputs`、试听页、人工验收副本、临时 receipt、旧生成计划和被拒候选；
2. Batch/PX 专属 builder、runner、analyzer、server、HTML、adjudicator；
3. MOSS、Woosh、TangoFlux 等已退出当前运行链的替代实现及其测试、计划和状态残留；
4. 同一 system-interaction 功能的 rejected、unadjudicated 或 same-family renderer 变体；
5. 只验证历史文件存在、文本快照或旧产物哈希的测试；
6. 历史 Batch 报告、重复 session history、过时计划和重复索引说明；
7. 不可达源码、空文件、孤儿 fixture、孤儿注释、指向已删除实现的 TODO/路径。

模型权重、离线 runtime 和缓存不属于 Git 版本；本轮不下载模型，也不把它们加入仓库。

## 执行顺序

1. 删除生成产物与历史验收目录；
2. 删除历史计划、重复记忆和 Batch/PX 测试；
3. 删除对应一次性工具和已退出 provider；
4. 删除无引用 schema、fixture、Rust example/test/renderer；
5. 修正 module export、测试入口、README、版本和孤儿注释；
6. 运行格式、schema、Node、Python、Rust、桌面构建和引用扫描；
7. 写一份清理报告，提交并标记 `v0.1.1`。

## 验收条件

- 默认测试不再执行历史 Batch 回放；
- 当前入口不存在缺失 import、schema 或 fixture；
- 同一能力不存在多个正式 builder/server/review page/renderer；
- `rg` 不再发现被删除 provider、Batch 输出路径或孤儿 TODO 的活动引用；
- `cargo fmt --all -- --check`、`cargo check --workspace --locked --offline`、`npm run check:workspace` 和保留的测试通过；
- `v0.1.0` 可恢复清理前状态，`v0.1.1` 只包含清理后的项目。
