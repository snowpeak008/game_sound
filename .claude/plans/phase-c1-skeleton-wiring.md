# Plan C1: 骨架接线 — Skeleton Wiring

> 角色: Codex worker 执行, Claude leader 验收。目标: 打通「GUI → Tauri command → application → 返回」最小闭环,确立 Rust 权威逻辑落地(见 `.claude/design/target-architecture.md` 决策 D1)。**只做接线,不接引擎、不做生成(那是 C2/C3)。**

## 现状(来自盘点)
- `timbre-desktop`(apps/desktop/src-tauri/src/lib.rs)只有 `tauri::Builder::default().run()`,没装配任何 crate、没 command。
- `timbre-ipc`(crates/ipc)只有 `project_sample_rate_hz()`,无 command。
- `timbre-application`/`timbre-domain` 有编辑模型但桌面未调用;`timbre-infrastructure` 未被 desktop 依赖。
- 前端无 `@tauri-apps/api` invoke。capabilities/default.json 权限为空。

## 任务
- **T1 AppState / composition root**: 在 `timbre-desktop` 建一个最小 composition root: 定义 `AppState`(先持有一个 `timbre-application` 的 AppService/门面;此批可只包最小只读能力,如提供应用元信息与项目采样率)。在 `tauri::Builder` 用 `.manage(state)` 注入,并 `.invoke_handler(...)` 注册 command。desktop crate 的 Cargo 依赖补上 `timbre-application`(+ 需要的 `timbre-domain`);若本批用到 infrastructure 再加,否则不强加。
- **T2 首个真 command**: 在 `timbre-ipc` 定义 `#[tauri::command]`,例如 `get_app_info()` 返回 `{ name: "Timbre", version: "1.0.0", sampleRateHz: 48000 }`,值来自 application 层(非前端硬编码;sampleRateHz 复用现有 `project_sample_rate_hz()`)。用类型化 DTO(serde Serialize)+ 显式错误类型(Result)。
- **T3 capabilities 授权**: 更新 `apps/desktop/src-tauri/capabilities/default.json`,给该 command 授权(现为空数组)。保持 CSP/安全不放松。
- **T4 前端 invoke 冒烟**: 前端加 `@tauri-apps/api` 的 `invoke("get_app_info")`,在界面某处显示后端返回的 name/version/sampleRate(先最小,不做完整 UI,那是 C4)。证明「前端→command→application」真连通。
- **T5 验证**: `cargo build --workspace --offline` 绿;command 有单元或集成测试(至少测 application 返回值正确)并绿;前端 `npm run build`(或 tsc)绿。桌面 GUI 真起窗口不作硬性 gate(headless 难跑),但要说明如何本地 `npm run tauri dev` 手验。
- **T6 收尾**: commit 到 `cleanup/phase-b`(如 `feat(c1): wire composition root and first tauri command`);`update_task_binding` 完成 + `report_to_leader` 附: 新增/改动文件、command 名与返回契约、build/测试结果、如何手验 invoke。

## 硬约束
- **Timbre 1.0 身份**: 全用 `timbre-*`,注释不引旧 phase/P 编号。
- **健壮**: 类型安全 DTO、Result 错误处理、无 unwrap 泛滥;command 层薄(只转发到 application)。
- **不越界**: 不接 AceStep/SA3、不做生成用例、不建 job、不建 MCP(分别是 C2/C3/C5)。本批只证明三层连通。
- **不碰** `.project-evidence/`、`.claude/`、`licenses/`、AceStep/SA3 缓存、offline-cache。
- 不联网(依赖已装;若确需 `@tauri-apps/api` 未装,先报我再定,勿擅自 npm install 联网)。
- 任一验证不绿立即停下报 leader,不硬改。
