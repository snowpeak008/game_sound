# 代码模式与惯例

## 文件组织

- Monorepo 分为 `apps/desktop`、`crates/*`、`packages/*`、`schemas/*`、`workers/*`、`tools/*`、`unity/*`。
- Rust workspace 按 domain/application/infrastructure/ipc 分层，probe crate 只服务 Phase 0 验证。
- TS schema 包和 tests fixtures 是跨语言合同的中心；schema 变更要同步生成 TS/Rust/Python/C#。
- Python worker 分任务目录管理，`workers/shared` 放协议和测试共享代码。
- 证据与结论分别放在 `.project-evidence/` 和 `licenses/*/*_FINDINGS.md`。

## 命名规则

| 类型 | 规则 | 示例 |
|---|---|---|
| 原子任务 | `P0-018` 这类稳定 ID | `P0-020` |
| 人工门禁 | `MG-00x` | `MG-003` |
| Schema | kebab + version | `project-document.v1.schema.json` |
| Rust crate | workspace 前缀语义化 | `music_and_sound_infrastructure` |
| Python worker | 任务语义化文件 | `en_worker.py` |
| 测试脚本 | `Test-*.ps1` 或 `*.test.mjs` | `Test-KokoroEn.ps1` |
| 证据目录 | `.project-evidence/tests/<task-id>/...` | `.project-evidence/tests/P0-019/` |

## 导入与依赖

- 优先使用项目已有 port/adapter/schema 模式，不在功能代码里直接耦合具体模型包。
- Rust Domain 禁止依赖 UI、SQL、FFmpeg、Python、Unity。
- 新依赖必须更新 license matrix/findings，不能只通过编译就合入。
- Python worker 依赖要固定版本、离线安装、记录 SBOM 和 import audit。

## 错误处理

- 稳定错误码优先于自由文本；例如 `TTS_OOV_BLOCKED`、`MODEL_TERMS_REQUIRED`、`RESOURCE_BUDGET_EXCEEDED`。
- OOV、许可、离线、资源不足、schema major 不兼容都 fail closed。
- 外部工具失败要保留证据和退出码；不要把一次成功 demo 写成 green。

## 数据读写

- ProjectDocument 是编辑 SSOT；所有写入走 staging、验证、原子提交。
- FFmpeg 和 worker 不直接写最终工程位置。
- Windows 命令避免 shell 字符串拼接；路径用 `-LiteralPath` 或 argv。
- 大模型和输出文件必须记录 bytes、SHA-256、revision/source。

## 测试模式

- JS：`npm run ci` 包括 workspace check 和 `node --test tests/js/*.test.mjs`。
- Rust：`cargo fmt --all -- --check`、`cargo check --workspace --locked --offline`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`。
- Python：`uv sync --frozen --offline --no-install-workspace`、`compileall`、`unittest tools.ci.test_python_workspace`。
- 跨语言：`tools/schema/Test-SchemaRoundTrip.ps1`。
- Phase 0 专项：toolchain、FFmpeg、RenderPlan、worker、Job Object、ModelPack、license、Planner、TTS、SFX 脚本。

## 提交前检查

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools/ci/Invoke-Ci.ps1
```

专项任务完成时还要运行对应 `tools/<area>/Test-*.ps1` 并记录证据路径。
