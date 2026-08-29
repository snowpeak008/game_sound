# Batch 3 任务书：桌面 ModelPack 状态与生成提示

## 执行条件

Batch 1 合同已经冻结，Batch 2 的 IPC DTO/命令名不得再变化。执行者必须使用 `gpt-5.6-terra`，reasoning effort=`max`。

## 开始前必读

- `AGENTS.md`
- `AI_README.md`
- 本目录的 `00`、`01`、`02` 和 Batch 2 任务书
- Batch 2 最终公开 IPC DTO

## 授权修改范围

- `apps/desktop/src/ipc/**`
- `apps/desktop/src/components/**`
- `apps/desktop/src/App.tsx`
- `apps/desktop/src/styles.css`
- 本功能直接对应的 `tests/js/*.test.mjs`

禁止修改 Rust、模型、worker、RAR 和 `BBBBILD_SOUND`。

## 必须交付

1. TypeScript ModelRuntimeOverview/pack status DTO 与 `getModelRuntimeOverview()`。
2. 设置页 ModelPack 状态面板：运行模式、模型根、音乐/SFX 状态、pack ID/版本/原因、刷新按钮。
3. 音乐页和 SFX 页分别显示对应能力门禁；missing/invalid/incompatible 用不同稳定状态呈现。
4. 未就绪时禁用所有对应生成入口，包括简单、专家、高级和 SFX，并说明如何放置模型。
5. 专家页明确先检查模型、再联网写 Prompt。
6. 查询失败显示 IPC code/message，但不能让整个桌面页面崩溃。
7. 后端仍是权威；前端不得模拟 installed 或自行按目录判断。

## 主审冻结补充

- 初次概览尚未返回、概览查询失败或刷新进行中时，状态不得被当作 ready；对应生成入口必须 fail-closed。刷新期间可以保留并展示上一次结果，但不得把未知的新结果伪装成 installed。
- 必须覆盖当前真实存在的四类入口：简单音乐、专家音乐、高级音乐、SFX。禁用既要体现在按钮状态，也要在提交处理函数中再次守卫，不能依赖视觉层单点门禁。
- `get_model_runtime_overview` 返回 camelCase DTO；pack 状态只接受 `installed | missing | invalid | incompatible`，运行模式只接受 `sourceDevelopment | portable`。未知值或畸形响应按查询失败处理，不得宽松映射为 installed。
- Tauri 错误合同为 `code/message`，ModelPack 错误还可能携带 `packId/capability/guidance`；界面应优先展示结构化 guidance，并保留稳定 code，不解析 message 猜测状态。
- 多次刷新可能乱序返回；旧请求不得覆盖更新请求的结果。组件卸载后不得继续写状态。
- 查询与刷新不得创建 Job、改写表单或触发 Prompt Writer；模型状态只从后端只读命令获取。
- installed 只表示对应 capability 可以提交，最终仍以后端 admission 为准；遇到提交时的 `MODELPACK_*` 错误，界面应保留表单、展示结构化错误并允许刷新状态。
- 不增加下载、安装、解压、目录选择、网络探测或本地文件系统判断。模型放置说明只能展示后端返回的 expectedDirectory/guidance。

## UI 要求

- 保持当前深色设计语言和现有组件密度。
- 文案使用中文，pack ID/稳定错误保留英文 code。
- 不添加模型下载按钮、URL、自动安装或“继续忽略”入口。
- 刷新状态不应清空当前表单。
- 键盘 focus、`role=alert/status` 和 disabled 原因可访问。

## 测试

- DTO/command 名静态契约。
- 两个 pack installed/missing/invalid/incompatible 的渲染和门禁。
- 专家缺音乐模型时生成按钮禁用。
- SFX 缺失不阻断音乐，音乐缺失不阻断 SFX。
- 查询错误可恢复并可刷新。
- 初次 loading、刷新乱序、畸形 DTO 与提交时 `MODELPACK_*` 错误均 fail-closed，且不会清空表单。

## 完成命令

```powershell
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
```

完成后只报告，等待主 Agent审查和返修指令。
