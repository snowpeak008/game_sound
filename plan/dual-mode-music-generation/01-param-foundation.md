# 块1｜参数地基修正（两模式共同地基，先做）

> 目标：让手动 GUI 就能出好曲 + 解除 instrumental 坑 + 关键参数可传。这是简单/专家两模式的共同底座。
> 原则：**红线不动**（sft/turbo/CPU-VAE 仍由基础设施层锁死，不开放给用户乱选）；只开放"安全的质量参数"。

## 现状事实（已核对源码）

- `crates/application/src/generation.rs:37-57` `MusicGenerationParams` 有 10 字段：prompt/lyrics/durationSeconds/seed/steps/guidance/bpm/key/structure/lmThinking。
- **坏默认值**（同文件）：
  - `default_steps()` 行 185-187 = **8**（应 64）
  - `default_guidance()` 行 189-191 = **1.0**（应 8.0）
  - `default_music_duration_seconds()` 行 173-175 = **10.0**（可保留或提到 30）
- `instrumental` 不是字段——在 `crates/infrastructure/src/generation_engine.rs` 由 `lyrics.trim()=="[instrumental]"` 派生（见块调查报告）。

## 改动清单

### 1.1 修默认值（最小、立刻见效）
文件 `crates/application/src/generation.rs`：
- 行 186 `default_steps` 返回值 `8` → **`64`**
- 行 190 `default_guidance` 返回值 `1.0` → **`8.0`**
- （可选）行 174 `default_music_duration_seconds` `10.0` → `30.0`
- ⚠️ **注意副作用**：`default_steps`/`default_guidance` 被 **SFX** 复用（`SfxGenerationParams` 行 129/131）。SFX 不应吃 64 步。**必须拆分**：
  - 新增 `default_music_steps() -> u32 { 64 }`、`default_music_guidance() -> f64 { 8.0 }`，只给 `MusicGenerationParams` 用（行 45/47 + Default 行 66/67 改指向新函数）。
  - SFX 保留原 `default_steps`/`default_guidance`（8/1.0）不动。
- 同步改测试 `generation.rs:1416-1418`（断言 SFX 默认）——SFX 默认不变，music 默认断言需新增。

### 1.2 instrumental 提升为独立字段
文件 `crates/application/src/generation.rs`：
- `MusicGenerationParams`（行 37-57）新增字段：
  ```rust
  #[serde(default = "default_instrumental")]
  pub instrumental: bool,
  ```
  配 `fn default_instrumental() -> bool { true }`（纯器乐为安全默认，符合本项目基调）。
- `Default impl`（行 60-73）加 `instrumental: default_instrumental(),`。
- **验证逻辑**（`validate` 行 82-116）加一条：`instrumental=true` 时若 lyrics 含"可唱英文词"给 warning 或放行（不强制，记忆 [[music-must-use-sft-not-turbo]] 的合唱经验：instrumental=true 引擎会强制器乐，lyrics 有词也不唱，所以放行即可）。

### 1.3 offload 随时长联动（防长曲失败）
文件 `crates/infrastructure/src/generation_engine.rs`（worker_request 行 155-201，见调查报告）：
- 现 `offload_to_cpu` 写死 `true`、`offload_dit_to_cpu` 写死 `false`。
- 改为**按 duration 派生**：`duration_seconds >= 90.0` 时 `offload_dit_to_cpu = true`（3min 必开，记忆 [[acestep-3min-needs-offload-to-cpu]]）；否则 false。`offload_to_cpu` 保持 true。
- 这样长曲不再撞 8GB 静态预检失败，用户无感。

### 1.4 instrumental 传导到 worker
文件 `crates/infrastructure/src/generation_engine.rs`：
- 现 `instrumental` 由 `lyrics=="[instrumental]"` 派生（行 156）。
- 改为**读 `params.instrumental` 字段**直接传给 worker.py 的 `parameters.instrumental`。
- `use_cot_lyrics` 现 = `!instrumental`（行 194）——保持这个联动（纯器乐不需要 lyrics CoT）。

### 1.5 IPC 契约同步
文件 `apps/desktop/src/ipc/generation.ts`（`MusicGenerationParams` 行 8-19）：
- 加 `instrumental: boolean;` 字段。

### 1.6 MCP schema 同步
文件 `crates/mcp-server/src/lib.rs`（generate_music schema 行 296-315）：
- properties 加 `instrumental: { type: "boolean" }`。
- ⚠️ schema 是 `additionalProperties:false`（行 300），不加字段会导致新参数被拒。

### 1.7 App.tsx 最小同步（块1 必须一起改，否则 tsc 失败）
> 冲突发现（Codex 报，2026-08-04）：`App.tsx` 自己硬编码 music 默认值并负责构造 IPC 参数。块1 改了 IPC 契约（加必填 instrumental），App.tsx 不同步则前端编译失败、且默认值仍是 8/1。故把以下**最小改动**纳入块1（不提前整个块5 的三模式重构）：
文件 `apps/desktop/src/App.tsx`：
- `MUSIC_DEFAULTS`（行 82-93）：`steps "8"→"64"`、`guidance "1"→"8"`、新增 `instrumental: true`。
- `MusicFormState` 类型加 `instrumental: boolean`。
- `validateMusicForm`（构造 IPC 参数处）：把 `instrumental` 传进 `MusicGenerationParams`。
- 现有音乐表单加一个 checkbox「纯器乐（无人声）」，与 `lmThinking` 那个 toggle-field（行 206-209）并列，绑 `form.instrumental`。默认勾选。
- 这样块1 自洽（编译通过 + 默认达标 + instrumental 有 UI 入口）；块5 只做三模式切换重构，不与此重复。

## 不改动（红线保护）
- **不开放** dit 档选择（永远 sft）、quantization、vae_device、LM 档——这些留在基础设施层写死，用户无从选 turbo。符合硬红线。

## 验收
- GUI 默认打开就是 steps=64/guidance=8（不再是 8/1）。
- 传 `instrumental:true` + 任意 lyrics → 出纯器乐；`instrumental:false` + 元音 lyrics → 出无词合唱（复现我们手搓的第四版能力）。
- 生成 180s 曲子不再因 offload 失败。
- SFX 默认未被污染（仍 8 步）。
- MCP 传 instrumental 不被拒。
