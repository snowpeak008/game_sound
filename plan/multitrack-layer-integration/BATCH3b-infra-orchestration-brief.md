# BATCH3b · 基础设施两段编排(Codex 执行简报)

你是执行 worker。严格按本简报,不改 plan。本批做 **P3b = infra 两段编排**:让"音乐带 instrument_layer"的 job 先跑 AceStep 出成品(暂存),再调层 worker 把采样层叠在其下,产出最终成品。**主要改 `crates/infrastructure`;不碰 apps/*(P4);不改 `workers/*` 行为(P3a 已就绪);不改 application DTO(P2 已就绪)。**

## 先完整读

- `plan/multitrack-layer-integration/00-overview.md`(总览 + 红线 + 关键集成约束)
- `crates/infrastructure/src/generation_engine.rs`(`run()`、`worker_request()`、config;两段编排在这里)
- `crates/infrastructure/src/engine_worker.rs`(`EngineWorkerJob` 枚举、`PythonWorkerLaunch`、`EngineWorkerResult`、`validate_worker_output`、`PythonEngineWorkerAdapter`)
- `crates/application/src/generation.rs`(`MusicGenerationParams.instrument_layer`、`InstrumentLayer{preset,gain_db}`、`EngineGenerationInput`)
- `workers/instrument-layer/worker.py`(P3a 产品模式输入契约:runtime `{underlay_wav_path, layer_gain_db}` + parameters `{style_preset,key,bpm,duration_seconds,structure,seed}`;输出严格 `EngineWorkerResult` 信封)

## 背景 / 现状

- P2:`MusicGenerationParams` 已有可选 `instrument_layer: Option<InstrumentLayer{preset, gain_db}>`,校验死(preset allowlist、gain −24..0),已随 `EngineGenerationInput::Music` 流到 `GenerationEngineRequest`。
- P3a:层 worker 已有产品混音模式,输入=可信 underlay + gain,输出成品并吐**严格 `EngineWorkerResult` 信封**(已实测字段逐一对齐、帧对齐 underlay、确定性)。
- 现 infra `run()` 是**单段**:`worker_request()` 造一个 job → `worker.run()` → 映射结果。
- 层 worker venv:`workers/instrument-layer/.venv/Scripts/python.exe`(已存在);脚本:`workers/instrument-layer/worker.py`。

## 做什么

### 1. `PythonGenerationEngineConfig` 增字段(generation_engine.rs)
- `instrument_layer_python: PathBuf` = `root.join("workers/instrument-layer/.venv/Scripts/python.exe")`
- `instrument_layer_worker_script: PathBuf` = `root.join("workers/instrument-layer/worker.py")`
- `instrument_layer_timeout: Duration` = `Duration::from_secs(5 * 60)`
- 在 `from_repository_root` 里补齐。现有字段/默认全部保持不变(红线:AceStep 仍 sft、GPU VAE、offload 逻辑一字不改)。

### 2. `EngineWorkerJob` 增变体(engine_worker.rs)
```rust
#[serde(rename = "instrument_layer")]
InstrumentLayer {
    schema_version: String,
    job_id: String,
    output_path: PathBuf,
    runtime: InstrumentLayerRuntime,
    parameters: InstrumentLayerParameters,
},
```
- `InstrumentLayerRuntime { underlay_wav_path: PathBuf, layer_gain_db: f64 }`(`deny_unknown_fields`,与 P3a worker 的 runtime 键名一致:`underlay_wav_path`/`layer_gain_db`)。
- `InstrumentLayerParameters { style_preset: String, key: String, bpm: Option<u16>, duration_seconds: f64, structure: String, seed: u64 }`(`deny_unknown_fields`,键名与 P3a worker parameters 一致)。
- 更新 `job_id()`/`output_path()`/`schema_version()`/`engine_name()` 的 match 臂:`engine_name()` 返回 `"instrument_layer"`(必须与 worker result 的 `engine` 字段一致,`validate_worker_output` 会核对)。
- `EngineWorkerResult` **不用改**(P3a 已按它对齐);`validate_worker_output` 的 48k/2ch/24bit + sha256 + 字段核对**自动适用**层 job。

### 3. 让 adapter 可注入 worker(便于两段编排的单测)
- 现在 `PythonGenerationEngineAdapter.worker: Arc<PythonEngineWorkerAdapter>` 是具体类型。改成 `Arc<dyn EngineWorkerPort>`,`new()` 默认注入 `PythonEngineWorkerAdapter`,并加一个 `with_worker(config, Arc<dyn EngineWorkerPort>)` 之类的测试构造器。**运行时行为不变**,只是为单测能注入 mock 两段序列。

### 4. `run()` 改为两段编排(核心)
判定:`EngineGenerationInput::Music(params)` 且 `params.instrument_layer.is_some()` → 两段;其余(无 layer 的 Music、Sfx)→ **保持现单段路径不变**。

两段流程:
1. **stage1 AceStep**:用现有 `worker_request` 的 AceStep 分支逻辑,但 `output_path` 改为**暂存 bed 路径**——在 `request.output_path` 的父目录下造一个绝对 `.wav` 暂存名(如 `.{job_id}.bed.wav`)。跑 `worker.run()`(music_timeout)。
2. **stage2 InstrumentLayer**:构造 `EngineWorkerJob::InstrumentLayer`,`output_path = request.output_path`(最终成品),`runtime.underlay_wav_path = 暂存 bed`,`runtime.layer_gain_db = params.instrument_layer.gain_db`,parameters 从 `params` 取 `key/bpm/duration_seconds/structure/seed` + `style_preset = instrument_layer.preset`。launch 用新 config 的 instrument_layer_python/script,working_directory 用 worker 脚本父目录。跑 `worker.run()`(instrument_layer_timeout)。
3. **收尾**:成功 → 组装最终 `GenerationEngineResult`(取 stage2 的 WAV 元数据;`engine` 设为 `"acestep+instrument_layer"` 以示叠加;其余字段用 stage2 result)。**删除暂存 bed**(无论成败都清)。
4. **取消/超时贯穿两段**:复用现有 cancel monitor 模式,每段都挂;段间也检查 `cancel_token.is_cancelled()`,取消则清暂存并返回 `Cancelled`。stage1 失败/取消 → 不进 stage2、清暂存、透传分类错误(`map_worker_error`)。
5. 进度:stage1 进度映射到整体前半(如 0–0.7),stage2 映射后半(0.7–1.0),保持单调(可简单线性缩放)。

### 5. 红线(本批必须守)
- **无 layer 的 Music、Sfx 路径逐字节不变**(现有 4 个 mapping 测试必须仍绿)。
- AceStep runtime 一字不改:sft、`quantization=None`、`vae_device=Gpu`、offload 逻辑、lm 设置全不动。
- 层 job 只走 allowlist 预设(preset 来自已校验的 DTO);infra 只向 worker 传**暂存路径/预设/网格参数/gain**,不拼用户命令串。
- 暂存 bed 必清(成功/失败/取消/超时都清)。
- 不碰 apps/*;不改 workers/* 与 application DTO。

## 验收(我会亲自跑)
1. `cargo test -p timbre-infrastructure` 全绿;现有 4 个 mapping 测试(music sft/instrumental/offload/sfx)**不回归**。
2. 新增单测(用注入的 mock `EngineWorkerPort`,不跑真 Python):
   - Music+layer → **两段**:mock 记录到两次 `worker.run`,第一次是 AceStep job(输出=暂存 bed)、第二次是 InstrumentLayer job(underlay=该暂存 bed、gain=DTO 值、preset/key/bpm/duration/structure/seed 正确透传)。
   - Music 无 layer → **单段**(只一次 run,AceStep,输出=最终路径)。
   - stage1 失败 → 不调 stage2、返回分类错误、暂存被清。
   - 取消:段间取消 → 返回 Cancelled、暂存被清。
   - 最终成功结果 `engine == "acestep+instrument_layer"`,wav_path == request.output_path。
3. `cargo build` 工作区通过。
4. **真实端到端(能跑就跑)**:用真 AceStep venv + 层 worker,对一个短器乐(如 duration=12–20s,instrumental,preset=warm-underscore)真跑一次两段,产出最终成品 WAV 到某个明确路径并在报告里给出路径(留 leader/用户耳验)。若本机 AceStep 端到端耗时过长或环境不具备,**不要**伪造——如实说明未跑,把可复现的调用方式写清即可。

## 交付
- 产物不 commit,留我验收。
- PTY 报告:改动文件(按 crate)、新增/改动测试名、`cargo test`/`build` 结果、真实端到端是否跑成 + 成品 WAV 路径(或未跑的原因 + 复现命令)。
- 遇 plan 与现状不符 → 停下报告,不擅改 plan、不动 AceStep 红线、不放宽 DTO/授权。
