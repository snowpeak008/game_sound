# Batch 4 任务书：独立总验收与缺陷清单

## 执行条件

Batch 1–3 均已分别通过主 Agent 的批次审查后才可开始。执行者必须使用 `gpt-5.6-terra`，reasoning effort=`max`。本批默认只读；发现缺陷只报告，不直接修改源码，修复由主 Agent 另行授权给对应实现 Agent。

## 开始前必读

- `AGENTS.md`
- `AI_README.md`
- `knowledge/ai_memory/INDEX.md`
- 本目录的 `00`、`01`、`02` 与三个实现任务书
- Batch 1–3 的实际变更和测试

## 审计边界

- 只审查本轮 runtime/modelpack/admission/IPC/MCP/desktop UI 相关文件；工作区其他既有脏改、删除和未跟踪文件不属于本轮。
- 不修改、复制、移动或全量扫描真实 `offline-cache/**`。
- 不写 `BBBBILD_SOUND/**`，不运行 RAR、安装器或发布流程，不改根目录测试启动 EXE。
- 不运行真实模型，不占 GPU，不联网调用 Prompt Writer。

## 必须证明

1. 空 portable ModelPack 根不会阻止 desktop/MCP 组合根构造；概览独立报告音乐和 SFX 为 missing。
2. portable 路径解析不读取仓库 `offline-cache`；source-development legacy 路线明确可观察且只在该模式生效。
3. 小型有效 fixture 只解锁自己的 capability；manifest、binding、hash、catalog pin、版本、路径、symlink/junction 或预算异常均 fail-closed。
4. 普通/简单/高级音乐、专家音乐与 SFX 都在创建 Job/ledger/worker 前 admission；专家在任何真实 Prompt Writer 请求前 admission。
5. engine 每 Job 重验绑定；失败保留稳定 `MODELPACK_*` 分类且不启动 worker。
6. IPC、MCP text JSON、MCP structuredContent 对 ModelPack admission 错误保留 `code/message/packId/capability/guidance`；非 ModelPack 错误不伪造这些字段。
7. GUI 初次 loading、查询失败、畸形响应和对应 pack 非 installed 时 fail-closed；简单/专家/高级/SFX 既有按钮门禁也有提交函数守卫。
8. 音乐和 SFX 状态互不连坐；刷新乱序不回写旧结果，刷新与提交错误不清空表单，设置页能展示后端 expectedDirectory。
9. 专家页文案与行为继续保证“只有 Prompt Writer 文本可联网，本地模型检查通过后才联网”；Provider 测试不要求 ModelPack。
10. MCP 既有 11 个工具保持兼容，仅新增 overview；总控幂等、工作流关联和产物地址交付不回退。

## 必跑命令

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
python -m compileall -q tools
git diff --check
```

如本机 clippy 不可用，不联网安装，只记录事实。真实 GPU SA3 测试若维持既有 ignored 状态，不能伪报为执行通过。

## 报告格式

- 先列 P0/P1/P2 缺陷；每项包含文件、精确位置、复现条件、违反的冻结合同和建议修复方向。
- 再列命令及实际结果、跳过项、工作区既有非本轮变更。
- 没有缺陷时明确写“未发现本轮阻断缺陷”，但不得代替主 Agent 最终复核。
