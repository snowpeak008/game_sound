# BATCH2 · DTO + application 契约(Codex 执行简报)

你是执行 worker。严格按本简报,不改 plan。本批只做 **P2 = 契约层**:给音乐生成 DTO 加可选的"叠加真实乐器层"字段,守住红线校验。**本批不接基础设施两段渲染(那是 P3)、不碰前端(P4)、不碰 Python worker。**

## 先完整读

- `plan/multitrack-layer-integration/00-overview.md`(总览 + 全局红线)
- `crates/application/src/generation.rs`(`MusicGenerationParams`、`validate()`、`EngineGenerationInput`、DTO 测试、持久化 ledger)
- `crates/application/src/lib.rs`(re-export 面)
- `crates/ipc/src/lib.rs`(`generate_music` 命令、DTO 用法)
- `workers/instrument-layer/worker.py`(预设 allowlist 的**权威来源**:PRESETS = warm-underscore / epic-orchestral / atmospheric-shimmer;key/bpm/duration/structure/seed 语义)

## 背景(P1 已交付)

P1 已产出 `workers/instrument-layer/worker.py`:给定 `(style_preset, key, bpm, duration_seconds, structure, seed)` 产出一个 48kHz PCM24 立体声真实乐器铺底 WAV,预设=上面 3 个,授权门控 fail-closed,已验收。P3 会在 AceStep 出声后调它、同栅格叠混。**P2 只负责让产品的音乐请求能"带上"这个层的意图,并在 application 层校验死。**

## 做什么

### 1. 新增 DTO 子结构 `InstrumentLayer`(在 `generation.rs`)
```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstrumentLayer {
    pub preset: String,            // 必须 ∈ allowlist
    #[serde(default = "default_layer_gain_db")]
    pub gain_db: f64,              // 支撑电平,封顶
}
```
- **allowlist**:`warm-underscore` / `epic-orchestral` / `atmospheric-shimmer`(与 worker.py 的 PRESETS 完全一致)。用一个 `const` 数组或函数集中定义,便于 P3/后续同步。
- `default_layer_gain_db()` 取一个保守支撑值(建议 `-6.0`)。
- **绝不**加 preset 之外的自由字段;**绝不**有路径/instrument_id/sfz/命令类字段。`deny_unknown_fields` 必须保留。

### 2. `MusicGenerationParams` 加可选字段
```rust
#[serde(default)]
pub instrument_layer: Option<InstrumentLayer>,   // None = 关闭(默认)
```
- 必须 `#[serde(default)]` 且默认 `None`:①老调用方/不带该字段的 JSON 照常工作;②已持久化的旧 job 记录(`restore_jobs` / `PersistedJobRecord`)反序列化不破。
- `MusicGenerationParams::default()` 里补 `instrument_layer: None`。
- `deny_unknown_fields` 保留不动(加**已知**可选字段不冲突)。

### 3. `validate()` 增校验(红线核心)
在 `MusicGenerationParams::validate()` 末尾:若 `instrument_layer` 为 `Some(layer)`:
- `layer.preset` 不在 allowlist → `GenerationError::invalid("instrumentLayer.preset", ...)`。
- `layer.gain_db` 非有限 / 超范围 → 拒。范围用**支撑封顶**:建议 `-24.0 ..= 0.0`(**绝不允许 > 0 dB**,保证层永远压在 AceStep 主体之下,不喧宾夺主)。复用现有 `validate_finite_range` 风格。
- 保持"先校验后入队"不变:非法 layer 不得到达引擎(对齐现有 `invalid_params_do_not_reach_engine` 测试精神)。

### 4. 让字段流到引擎请求(仅数据流,不实现渲染)
- `EngineGenerationInput::Music(MusicGenerationParams)` 已整体携带 params,新字段**自动**随之流到 `GenerationEngineRequest`。确认这一点即可,**不要**在 `crates/infrastructure` 里实现两段渲染或读取该字段(P3 的活)。infra 现状会忽略该字段,能编译通过即可。
- 若 `lib.rs` 需要 re-export `InstrumentLayer` 供 IPC/前端类型使用,补上 re-export。

### 5. IPC 层
- `generate_music` 命令已收 `MusicGenerationParams`,新字段自动随之进入,通常**无需改命令签名**。只需确认 `crates/ipc` 编译通过、DTO 序列化仍是 camelCase、`deny_unknown_fields` 生效。

## 红线(本批必须守)
- 音乐仍只 sft;**绝不**引入/暴露 dit/turbo/vae/offload 字段。
- DTO `deny_unknown_fields` + `validate` 守死;翻译层(专家模式)**本批不动**——只有显式 `generate_music` 的 params 获得该可选字段,AI 自动选预设是后续阶段。
- 预设只认 allowlist;gain 封顶 ≤ 0 dB;无路径/instrument_id/命令类字段。
- 不碰 `crates/infrastructure` 的渲染逻辑、不碰 `apps/*`、不碰 `workers/*`。

## 验收(我会亲自跑)
1. `cargo test -p timbre-application`(或工作区相关包)全绿;现有 music/sfx DTO 测试不回归。
2. 新增测试覆盖:
   - 不带 `instrumentLayer` 的 JSON 反序列化 → `None`,`validate` ok(向后兼容)。
   - 合法 `instrumentLayer`(合法 preset + gain 在范围)→ `validate` ok,camelCase 往返一致。
   - 未知 preset → `validate` 报 `instrumentLayer.preset`。
   - `gain_db > 0` 或超范围 / 非有限 → 拒。
   - 带未知多余字段的 `instrumentLayer` JSON → 因 `deny_unknown_fields` 反序列化失败。
   - 旧持久化 ledger(无该字段)仍能 `restore_jobs` 成功。
3. `cargo build` 工作区通过(infra 忽略新字段但编译过)。

## 交付
- 产物**不 commit**,留我验收。
- 完成后 PTY 报告:改动文件清单(按 crate)、新增测试名、`cargo test`/`cargo build` 结果摘要。
- 遇 plan 与代码现状不符 → 停下报告,不擅改 plan、不放宽 `deny_unknown_fields`、不动红线字段。
