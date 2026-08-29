# 块2｜简单模式（选择题 → 模板音乐，零外部 AI）

> 用户只做选择题，背后挂我们调好的 caption+lyrics 结构+参数模板，永远出合格品。依赖块1。

## 核心：预设库（Preset Library）

一个预设 = 一套我们验证过的完整生成配方。用户的每个选择组合映射到一个预设或预设的参数化。

### 预设数据结构（建议存 JSON，产品资产可持续扩充）
新增文件 `presets/music/*.json`（或内嵌 crate `crates/application/src/presets.rs` 的静态表）。每条：
```jsonc
{
  "id": "epic-war-symphony",
  "name": "史诗战争交响",
  "category": "cinematic",           // 分组：cinematic/emotional/upbeat/ambient/tense
  "description": "压迫→蓄力→爆发→升华的史诗管弦",
  "captionTemplate": "Epic cinematic orchestral, film-score battle music, {moodPhrase}, driving marching war snare motif, low brass, roaring trumpets and horns, soaring strings, timpani and bass drum, powerful orchestration, wide dynamics.",
  "lyricsInstrumental": "[Intro]\n[Build]\n[Drop]\n[Climax]\n[Outro]",
  "lyricsChoir": "[Intro]\n[Build]\n[Drop]\nAh ah ah\n[Climax]\nAh ah ah ah ah\n[Outro]\nOoh",
  "params": { "steps": 64, "guidance": 8.0, "bpm": 108, "key": "D minor" },
  "supportsChoir": true              // 该预设能不能加合唱
}
```

### 用户的"选择题"→ 预设映射
简单模式 UI 只暴露 4 个选择器（详见块4 UI），映射逻辑：
1. **风格**（史诗交响/悲情/欢快/紧张/氛围）→ 选中一个预设 `id`。
2. **情绪强度/色彩**（如"悲壮/激昂/低沉"）→ 填 `captionTemplate` 的 `{moodPhrase}` 占位符（每风格配一张情绪短语表）。
3. **时长**（1分/2分/3分）→ 设 `durationSeconds`（180 时块1 的 offload 联动自动生效）。
4. **要不要人声合唱**（纯器乐 / 无词合唱）→ 决定用 `lyricsInstrumental` 还是 `lyricsChoir` + `instrumental` 字段（合唱=false，纯器乐=true）。

### 生成流程（零 AI）
```
用户选择 → 前端按预设表拼出 MusicGenerationParams（caption/lyrics/params/instrumental 全填好）
        → 走块1 已有的 generate_music IPC → 出曲
```
**完全不碰外部 AI，不需要 provider 配置。** 这是简单模式的关键卖点。

## 改动清单

### 2.1 预设库文件
- 新增 `presets/music/presets.json`（或 `crates/application/src/music_presets.rs` 静态 `const`）。
- 首批预设建议 5 个（对应 5 个 category），caption/lyrics/params **直接复用我们这几轮验证过的配方**（epic-war-symphony 就用 choir-v2 那套）。

### 2.2 预设读取（后端或前端）
- 方案 A（推荐，简单）：预设 JSON 打包进前端 `apps/desktop/src/presets/`，前端直接 import，映射后调现有 IPC。**无需改 Rust。**
- 方案 B：Rust 侧加 `list_music_presets` command，前端拉取。灵活但多一层。
- 建议先走 A（前端内嵌），够用且改动小。

### 2.3 前端简单模式面板
见块4 `05-frontend-ui.md` 的"简单模式"部分。

## 扩充性
- 预设即产品资产：以后你/我加新风格 = 加一条 JSON，不改代码逻辑。
- 情绪短语表、合唱 lyrics 模式都可迭代。

## 验收
- 用户全程只点选择题（不打一个字）即可生成一首合格的史诗交响。
- 选"3分钟+合唱"能复现我们手搓的 choir-v2 质量。
- 断网也能用（不依赖任何 AI provider）。
