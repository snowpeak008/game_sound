# 块5｜前端双模式 UI

> 依赖前面全部块。基于现有 `apps/desktop/src/App.tsx`（React 组件化，MusicPage/Field/NumberField/useGenerationController）。

## 现状（已核对源码）
- `App.tsx:104-151` 顶层 `App`，页签 music/sfx。
- `MusicPage`（行 165-215）是当前音乐表单：一个 `<form>` + Field/NumberField，submit → `validateMusicForm` → `controller.start`。
- `MUSIC_DEFAULTS`（行 82-93）含坏默认 steps="8"/guidance="1"（块1 会改后端默认，前端这里也要同步改成 "64"/"8"）。

## 目标 UI 结构

音乐页内加**三个子模式 Tab**：简单 / 专家 / 高级（原有表单）。

```
音乐页
├── [简单模式]  选择题 → 出模板音乐（块2）
├── [专家模式]  一句话输入 → AI 翻译一键生成（块3+4）
└── [高级模式]  现有完整表单（保留给懂的人；块1 补 instrumental 开关）
```
> "高级模式" = 现在的 MusicPage 表单，保留，不删——满足"专家旋钮"需求，也是调试后门。

## 改动清单

### 5.1 音乐页加子模式切换
`App.tsx` `MusicPage`（行 165）重构：
- 加 `const [mode, setMode] = useState<"simple"|"expert"|"advanced">("simple")`。
- 顶部渲染子 Tab 切换。
- 按 mode 渲染 `<SimpleMusicPanel/>` / `<ExpertMusicPanel/>` / 现有表单（抽成 `<AdvancedMusicPanel/>`）。

### 5.2 简单模式面板（新组件 SimpleMusicPanel）
- 4 个选择器（下拉/卡片）：
  1. **风格**：读块2 预设库 category（史诗交响/悲情/欢快/紧张/氛围），选一个预设。
  2. **情绪色彩**：该预设的情绪短语选项（填 `{moodPhrase}`）。
  3. **时长**：1/2/3 分钟（按钮）。
  4. **人声**：纯器乐 / 无词合唱（该预设 supportsChoir 时才显示合唱）。
- 一个"生成"按钮 → 按预设表拼 `MusicGenerationParams` → 走现有 `controller.start`（复用 useGenerationController）。
- **不打字、纯选择。**

### 5.3 专家模式面板（新组件 ExpertMusicPanel）
- 一个大 `<textarea>`："用一句话描述你想要的音乐…"
- provider 选择器（默认 provider，可切换；未配置则提示去设置页）。
- "生成"按钮 → 调块4 的 `expert_generate_music(userText, providerId)` command → 拿到 jobId 走现有进度/结果 UI。
- 全自动：不展示中间 caption/lyrics（用户已定）。
- 生成中/失败复用现有 `GenerationWorkspace` 的进度与错误展示。

### 5.4 高级模式面板（抽取现有表单 + 补 instrumental）
- 把现 MusicPage 的 `<form>`（行 188-210）抽成 `AdvancedMusicPanel`。
- **加 instrumental 开关**（块1 新字段）：一个 checkbox「纯器乐（无人声）」，默认勾选。
- `MUSIC_DEFAULTS`（行 82-93）steps "8"→"64"、guidance "1"→"8"，加 `instrumental: true`。
- `validateMusicForm` + IPC 参数加 instrumental（对齐块1 的 ipc/generation.ts）。

### 5.5 Provider 设置页（新页/新组件 ProviderSettings）
- 参考 CC-Panes ProviderSection 的数据驱动表单（块3）。
- 列出已配 provider（增删改、设默认）。
- 加 provider：先选 preset（块3 ai-providers.ts）→ 预填 baseUrl/model → 补 apiKey → 保存（调块3 CRUD commands）。
- 入口：顶部加个"设置"图标，或音乐页专家模式旁"管理 AI"。

## 顶层导航
- `App.tsx:132-139` 页签区可加"设置"入口（或齿轮图标）通向 ProviderSettings。

## 验收
- 音乐页能在简单/专家/高级三模式间切换。
- 简单模式：纯点选出合格史诗交响。
- 专家模式：一句话 + 选好的 provider → 一键出曲。
- 高级模式：老用户习惯不变，多了 instrumental 开关、默认变高质量。
- 设置页能管理多个 AI provider。
