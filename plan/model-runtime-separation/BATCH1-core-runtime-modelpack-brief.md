# Batch 1 任务书：运行根、ModelPack Inspection 与应用合同

## 执行者

必须使用 `gpt-5.6-terra`，reasoning effort=`max`。

## 开始前必读

- `AGENTS.md`
- `AI_README.md`
- `knowledge/ai_memory/INDEX.md`
- `plan/model-runtime-separation/00-output-definition.md`
- `plan/model-runtime-separation/01-development-plan.md`
- `plan/model-runtime-separation/02-engineering-rules.md`

## 目标

建立不依赖 GUI/MCP 的底层合同和安全解析能力。完成后，后续批次可以查询音乐/SFX ModelPack 状态并取得经过验证的 engine runtime paths；本批不接入生成服务。

## 授权修改范围

- `crates/application/src/model_runtime.rs`（新增）
- `crates/application/src/lib.rs`
- `crates/infrastructure/src/runtime.rs`
- `crates/infrastructure/src/model_pack.rs`
- `crates/infrastructure/src/model_runtime.rs`（新增）
- `crates/infrastructure/src/lib.rs`
- `schemas/modelpack/timbre-runtime.v1.schema.json`（新增）
- 与上述模块直接对应的 Rust 测试/fixtures

禁止修改 generation、expert、IPC、MCP、Tauri composition 和 React。

## 必须交付

1. application 层的 `ModelRuntimeOverview`、pack status/state、capability、稳定错误和只读 port。
2. `RuntimePaths` 新增 runtime/modelpack directory 与 `sourceDevelopment|portable` 模式；保留现有 data/controller output 行为。
3. 两个固定 ModelPack ID。
4. 严格 `timbre-runtime.v1` schema 和 Rust parser。
5. 对人工解压 ModelPack 目录的 inspection：control files、catalog pin、manifest policy、declared file set、bytes/SHA-256、binding、兼容性和路径 containment。
6. 返回经过验证的 ACE-Step/SA3 runtime resolution；缺失作为状态，不 panic。
7. 显式 source-development legacy resolution，只在运行模式明确为 sourceDevelopment 时允许；portable 永不读取 `offline-cache`。
8. 小型临时 fixture 测试，不使用真实模型。

## 特别测试

- 空 ModelPack 根返回两个 missing 状态。
- 只有目录、缺 manifest/signature/binding 返回 invalid。
- 有效音乐 fixture 只让 musicReady=true。
- 有效 SFX fixture 只让 soundEffectsReady=true。
- bytes/hash 篡改返回 invalid。
- binding pack ID/engine/protocol/version 不匹配返回 incompatible 或 invalid（按合同稳定分类）。
- binding 使用绝对/遍历/未声明路径被拒绝。
- symlink/junction escape 在环境允许创建时被拒绝；无权限时必须明确 skip 原因。
- portable 模式即使旁边存在伪造 `offline-cache` 也不读取。
- 现有 RuntimePaths/default path/instance guard 测试保持通过。

## 完成命令

```powershell
cargo fmt --all
cargo test --locked --offline -p timbre-application -p timbre-infrastructure
cargo check --locked --offline -p timbre-application -p timbre-infrastructure
```

完成后只报告，不修改计划勾选或项目记忆；等待主 Agent审查。
