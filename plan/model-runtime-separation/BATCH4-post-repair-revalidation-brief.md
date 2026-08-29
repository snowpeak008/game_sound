# Batch 4 返修后独立复验任务书

> 状态：待独立复验  
> 执行模型：`gpt-5.6-terra`，reasoning effort=`max`  
> 权限：源码只读；可运行离线测试和使用自有临时目录

## 1. 目标

在不依赖实现代理自述和主 Agent 初审结论的前提下，独立尝试推翻 Batch 4 返修结果。重点确认 2 项 P1 与 2 项 P2 已在生产路径中解决，而不是只让测试通过。

## 2. 必读与范围

完整阅读 `AGENTS.md`、`AI_README.md`、本地记忆入口、`plan/model-runtime-separation` 的 `00/01/02`、Batch 1 至 Batch 4 全部任务书，以及返修后的实际 diff。

只审计本轮 runtime/modelpack/schema/MCP/desktop composition 相关文件。不得修改任何源码、计划或记忆；不得清理工作区既有脏改。

## 3. 必查攻击面

1. `max_versions` 是否在任何过滤、排序、inspection 之前统计全部 identity 目录项；N+1 是否稳定为 pack invalid；所有诊断和候选容器是否真正有界。
2. 共享 inventory root 错误与单 pack I/O 错误是否严格分层；任一 pack unreadable 时另一 ready capability 是否仍出现在 overview/MCP capabilities；direct admission 和 per-job resolution 是否仍为 `MODELPACK_IO_ERROR` 且不回退 legacy。
3. schema 与 Rust 是否一致处理：三段 ASCII、每段 1–19 位、`+`/Unicode/空段/20 位拒绝；`source_root` missing/null 区分；JSON numeric const 的 `1`、`1.0`、`1e0` 接受及非 1/非 number 拒绝。检查测试是否存在只验证 schema 或只验证 helper 的假阳性。
4. `RuntimePaths::resolve_with_explicit_inputs` 是否确定性忽略进程环境且不改变生产 `resolve` 语义；portable 不依赖存在的源码 checkout，不读取 `offline-cache`。
5. desktop smoke 是否调用 Tauri setup 实际复用的唯一组合 helper；MCP 是否调用生产组合 helper。两者必须在空 portable 模型根下构造成功、双 missing，生成在 Job/worker 前被拒绝。
6. 临时目录占位、后台 dispatcher 析构和清理顺序是否存在并行测试竞态；生产构造是否意外联网、启动 worker、占 GPU 或检查具体模型。
7. 冻结协议是否保持：React 状态四值、MCP 工具总数 12、IPC/MCP machine fields、专家 Prompt Writer 边界及已有 orchestration/artifact 合同不回退。

## 4. 验证命令

至少执行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --locked --offline -p timbre-infrastructure model_runtime
cargo test --locked --offline -p timbre-mcp-server
cargo test --locked --offline -p timbre-desktop
node --test tests/js/timbre-runtime-schema.test.mjs
git diff --check
```

可增加小型、只读或自有临时目录的复现命令。不得运行真实模型/GPU、Prompt Writer 网络、RAR、安装或打包。

## 5. 报告格式

先列 P0/P1/P2；每项给精确文件/行号、复现、违反合同与建议。没有缺陷时明确写“未发现返修阻断缺陷”，并逐项说明上述攻击面如何被证明。记录所有 ignored/skipped，尤其 SA3 GPU 与 Windows symlink 权限分支；不得伪报执行。
