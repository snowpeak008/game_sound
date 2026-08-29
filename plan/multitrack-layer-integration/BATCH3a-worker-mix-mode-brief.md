# BATCH3a · 层 worker 产品混音模式(Codex 执行简报)

你是执行 worker。严格按本简报,不改 plan。本批只改 **`workers/instrument-layer/worker.py`(+ 必要的自测)**,给它加"产品混音模式"。**不碰 crates/*、apps/*、其它 worker。** 这批仍是纯 Python,可独立测,不接 Rust(那是 P3b)。

## 先完整读

- `plan/multitrack-layer-integration/00-overview.md`(总览 + 红线 + 关键集成约束段)
- `workers/instrument-layer/worker.py`(P1 已交付的现状,你要在其上扩展)
- `workers/shared/engine_protocol.py`(stdio 协议)
- `crates/infrastructure/src/engine_worker.rs` 里的 **`EngineWorkerResult` 结构体**(第 190-215 行附近)——这是产品模式 result 载荷**必须逐字段对齐**的权威契约,注意它是 `#[serde(deny_unknown_fields)]`

## 背景

P1 的层 worker 现在是"独立渲染":输入 `{style_preset,key,bpm,duration_seconds,structure,seed}` → 输出一个纯层 WAV,stdout result 载荷带 `style_preset/stem_count/manifest_path` 等富字段。

P3b(下一批)会让 infra 在 AceStep 出声后调这个 worker,把 AceStep 成品 WAV 作为**可信 underlay**传进来,让 worker 渲染层并**叠在 underlay 之下**输出最终成品。但 infra 用 `EngineWorkerResult`(deny_unknown_fields)解析 stdout result——P1 现在的富载荷会被拒。本批就是补上"产品混音模式 + infra 兼容 result 信封"。

## 做什么

### 1. 输入扩展:runtime 增加可选的可信 underlay(仅 infra 提供)
产品模式的 job(infra 下发)在 `runtime` 里带:
```
"runtime": {
  "underlay_wav_path": "<绝对路径,infra 暂存的 AceStep 成品 WAV>",
  "layer_gain_db": -6.0        // 来自 DTO 的 instrument_layer.gain_db,范围 -24..0
}
```
- `parameters` 仍是 `{style_preset,key,bpm,duration_seconds,structure,seed}`(不变)。
- **模式判定**:`runtime.underlay_wav_path` 存在 = 产品混音模式;不存在(runtime 为空)= P1 的独立渲染模式(**必须保留,别破坏 P1 自测**)。
- `underlay_wav_path` 是**infra 可信输入**(不是 DTO/用户),允许是路径——但仍要校验:必须绝对路径、`.wav`、存在、可读、且是 48kHz/2ch/24bit PCM(用现成的 `inspect_pcm24_wav` 或等价校验);不合法 → `WorkerInputError`。`layer_gain_db` 必须有限且 ∈ [-24, 0],否则拒。

### 2. 混音逻辑(产品模式)
- 照常渲染层(stems → 混响 → 层混音),得到内部的"层信号"(与 P1 相同的 pedalboard 处理,别改音色)。
- **对齐**:读 underlay 的实际帧数 N;把层信号**整数帧对齐**到 N——不足补静音、超出截断(两者都 48kHz,不重采样)。
- **叠混**:`final = underlay + (10**(layer_gain_db/20)) * layer`,即层按 gain 压在 AceStep 成品之下。
- **峰值保护**:复用 P1 现有的峰值保护策略(别让层把总和推爆);若 clip 风险,按现有做法限幅/归一。underlay 本体不做额外混响/展宽(它已是成品),只做求和 + 峰值保护。
- 输出**单个 48kHz PCM24 立体声 WAV** 到 job 的 output_path,帧数 = N(与 underlay 一致),原子提升。

### 3. 产品模式的 stdout result 载荷(严格对齐 EngineWorkerResult)
产品模式下,stdout `result` 事件的 payload 字段**必须恰好是** `EngineWorkerResult` 的字段,不多不少(infra deny_unknown_fields):
```
engine="instrument_layer", output_path, sample_rate_hz=48000, channels=2,
sample_width_bits=24, frames=N, bytes, sha256,
elapsed_seconds, initialize_seconds, generation_seconds,
gpu_peak_allocated_bytes=0, gpu_peak_reserved_bytes=0, gpu_name="cpu"(或""),
runtime_revision, model_revision
```
- `initialize_seconds`/`generation_seconds`:据实填(可用渲染各阶段耗时,或 initialize=0.0、generation=elapsed)。
- gpu_* = 0、gpu_name 用固定占位(如 `"cpu"`);runtime_revision/model_revision 用稳定标识(如 worker 版本 / sfizz 版本 / catalog 版本,任意稳定字符串)。
- **富审计信息(style_preset、stems、exposed_solo、license_gate 等)照旧写进 sidecar `.instrument-layer.json` manifest 文件**,**不要**进 stdout result 载荷(否则被 infra 拒)。
- **P1 独立模式的 result 载荷保持原样**(富字段),只有产品模式用严格信封。两种模式分支清晰。

### 4. 红线(本批必须守)
- 授权门控、预设 allowlist、拒路径型 preset、`exposed_solo:false` —— **全部保留 P1 的行为不放宽**。
- underlay 混音**不改层的音色链**(pedalboard 混响/展宽逻辑不动),只加"对齐 + 求和 + 峰值保护"。
- 无 AceStep/GPU/网络访问;临时文件清理;取消/错误按 shared 协议。
- 不碰 crates/*、apps/*、其它 worker。

## 验收(我会亲自跑)
1. **独立模式不回归**:P1 的 6 条自测(3 预设合法 WAV、拒未知/路径预设、空授权阻断、确定性字节一致、stdio 对齐、exposed_solo:false)仍全过。
2. **产品混音模式**:我用一个已知 48kHz/2ch/24bit 的 underlay(例如 P1 的某个 sample 或临时生成)+ 合法 runtime,跑出成品:
   - 输出 48kHz/PCM24/stereo、帧数 = underlay 帧数(对齐正确)。
   - stdout result 载荷字段**恰好等于 EngineWorkerResult**(我会用 serde deny_unknown_fields 视角核:无多余字段、无缺失字段)。
   - 富审计进了 sidecar manifest,没混进 result 载荷。
   - 同参数(含同 underlay)两次 → 成品字节一致(确定性)。
3. **对抗**:underlay 非 48k/非 2ch/非 24bit / 不存在 / 相对路径 → 拒;`layer_gain_db` >0 或超范围 → 拒。
4. 无 GPU/网络;无临时残留。

## 交付
- 产物不 commit,留我验收。
- PTY 报告:worker.py 改动点摘要、产品模式样例成品 WAV 路径 + 其 result 载荷字段清单、独立模式回归结果、对抗测试结果。
- 遇 plan 与现状不符 → 停下报告,不擅改 plan、不放宽授权/红线。
