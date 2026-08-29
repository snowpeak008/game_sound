# Timbre 0.1.1 去重清理报告

完成日期：2026-08-29  
清理前基线：`v0.1.0` / `01fe1dced8c40becc968a622c323af6fd6f522ce`

## 结果

仓库已从按 Batch/PX 保存实验实现、验收页面和产物的形态，收敛为当前产品入口、Rust 权威合同、本地 worker 和必要行为回归。清理后 Git 文件数为 504；3058 个移出文件及 1 个发布索引备份（合计 184,608,331 bytes）保存在可恢复归档：

`D:\WorkWork\Assist\music_and_sound\.cleanup-archive\game-sound-v0.1.0`

`v0.1.0` Git tag 是独立、完整的远端恢复点。归档用于本机逐文件恢复，不属于 0.1.1 发布内容。

后续记录（2026-08-29）：用户在确认远端 `v0.1.0`、`v0.1.1` 和 `main` 后授权删除本机归档；上述目录当前已不存在，恢复只能使用远端 Git 标签。

## 移除的重复内容

- 历史 `outputs`、试听页、人工 response、机器 receipt、被拒或未裁决候选；
- 历史 Batch/PX 计划、session memory、重复状态报告和旧发布说明；
- 只构建历史包、复算旧 hash 或检查旧文件存在性的脚本、测试和 fixture；
- 与 Rust 音乐权威并行的 `tools/music` Node/Python 原型及其 schema/test；
- MOSS、Woosh、TangoFlux 等已退出运行链的 adapter、runner 和合同；
- root-anchor/root-comparison、Stage0/Batch65 atomic-action 等已无入口的平行评审权威；
- 桌面端旧 audition/remediation、旧 dialogue workbench、旧 timeline prototype；
- 已删除的 MCP v1 orchestration 文档和不可运行示例客户端；
- 已失去 Rust/C# 对端的 cross-language schema probe、生成器和 workspace package；
- 失效路径、孤儿注释、孤儿 schema、孤儿 fixture 与空历史文档。

## 保留的当前实现

- 音乐：Rust v2 arrangement/request/candidate authority、AceStep worker、instrument-layer worker、当前桌面与 MCP v2 入口；
- 通用音效：provider-neutral production request、Stable Audio 3 worker、technical QA、candidate review、postproduction 和 promotion；
- system-interaction：Catalog、event score、causal-audibility、唯一 candidate pipeline、review pack 和 reviewed-asset service；
- 唯一本地 system-interaction 试听保存器：一个候选、无限手动重听、不要求连续 N 次播放、hash-bound、write-once；
- ProjectDocument、ModelPack/runtime、IPC/MCP、桌面构建和必要 schema/fixture。

模型权重、离线 runtime、模型缓存和用户音频未下载、未删除、未修改。

## 同步修正

- 所有产品/包版本统一为 `0.1.1`，并同步 Cargo/npm/uv 锁文件；
- ModelPack 测试兼容范围从错误的 `1.0.0..2.0.0` 修正为当前 `0.1.0..0.2.0` 产品线；
- README、AI_README 和 PROJECT 改为当前 MCP v2 与 provider-neutral SFX 事实；
- 删除 retired MOSS engine discriminator；
- 将旧因果注册表测试改为自包含合成负例，不再依赖已删除 Batch72 记录；
- 为当前盲听保存器补充唯一 focused test，覆盖负向人工原文、hash rebound、duplicate-key 和 write-once。

## 验证

- `cargo fmt --all -- --check`：通过；
- `cargo check --workspace --locked --offline`：通过；
- `cargo test --workspace --locked --offline`：396 passed，1 ignored（需要空闲 NVIDIA GPU 的真实 SA3 E2E）；
- `npm run check:workspace`：通过；
- `npm test`：130 passed，1 skipped（环境不允许创建 symlink）；
- `npm --workspace @timbre/desktop run build`：通过；
- `python -B -m pytest -q -p no:cacheprovider tests/python`：14 passed，4 skipped，7 subtests passed；
- Python compile、review HTML JavaScript syntax、Markdown 相对链接和 `git diff --check`：通过。

## 发布边界

0.1.1 不包含模型权重、历史 WAV、安装器或签名二进制。被移除内容可通过远端 `v0.1.0` 完整恢复，也可从本机归档选择性恢复；不得把归档目录重新当作运行时 fallback。
