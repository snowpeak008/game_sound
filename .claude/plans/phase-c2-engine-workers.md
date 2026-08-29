# Plan C2: 引擎 worker — AceStep + SA3 Sidecar

> 角色: Codex worker 执行, Claude leader 验收。目标: `workers/music`(AceStep)、`workers/sfx`(SA3) 填真实推理脚本 + `timbre-infrastructure` 的 Rust worker adapter,命令行/测试能**真生成一次音乐 + 一次音效(最小参数冒烟,只验管道通,不追质量)**。见 `.claude/design/target-architecture.md` 决策 D2。

## 现状 / 可用资源
- `workers/music`、`workers/sfx` 只有 8 行 manifest,无代码。
- 参考脚本: `tools/music/run_acestep_v4.py`(AceStep)、`.project-evidence/tests/PX-097-sa3-sfx-intake/run_sa3_px097.py`(SA3)。**照抄参数与调用方式,别重新发明。**
- 现成 runtime(别重装、别联网): `offline-cache/ACE-Step-1.5-v0.1.8/`(AceStep runtime/venv/source)、`offline-cache/staging/stable-audio-3-runtime/`(SA3 runtime)。
- 模型权重: `offline-cache/models/ACE-Step1.5/`、`offline-cache/staging/stable-audio-3-small-sfx/`。
- `timbre-infrastructure` 已有 worker protocol / Windows Job Object / ModelPack 雏形,复用。
- schemas 有 music/sfx 的 request/result 合同,收敛 target-only 引用。

## 任务
- **T1 worker 调用契约**: 定义两 worker 的稳定接口 —— 读 JSON job 参数(文件或 stdin),生成 WAV 到指定输出路径,进度/状态以 JSON 行输出(stdout),退出码表成败,错误结构化。字段对齐 schemas。写进 `workers/README` 或各 worker 的接口说明。
- **T2 workers/music (AceStep)**: 以 `run_acestep_v4.py` 为参考填 `workers/music` 推理脚本,用 offline-cache 的 AceStep runtime+模型,接受 prompt/duration/seed/steps/guidance/lyrics/LM-thinking 开关等,输出 48kHz WAV。
- **T3 workers/sfx (SA3)**: 以 `run_sa3_px097.py` 为参考填 `workers/sfx`,用 offline-cache 的 SA3 runtime+weights,接受 prompt/negative/duration/seed/steps/CFG,输出 48kHz stereo PCM24 WAV。
- **T4 Rust worker adapter (timbre-infrastructure)**: 实现能 spawn Python worker(用现成 runtime 的 python 解释器)、传 job 参数、收进度/结果 WAV 路径、**支持取消**(子进程树用 Job Object 托管);复用现有 worker protocol/Job Object。提供供 C3 调用的稳定 port(trait)。
- **T5 端到端冒烟(GPU 独占, 串行, 最小参数)**:
  1. `nvidia-smi` 确认 GPU 空闲;
  2. 真跑一次 AceStep 出 WAV(**最小参数: 短时长 + 低步数,目标跑通非质量**);
  3. 真跑一次 SA3 出 WAV(冷约 2.7s,直接跑最小参数);
  4. **长跑防卡**: 若 AceStep 冒烟 >~10min,改后台进程 + 短命令轮询产物/日志,别用单条长前台命令死等;只在 OOM 或真卡死中断报我;
  5. 产物写到 `.project-evidence/tests/PX-099-c2-engine-smoke/`(别污染既有保留证据);验证 48k 格式、非空、有效。
- **T6 验证**: `cargo build --workspace --offline` 绿;adapter 单元测试(Python 可 mock)绿;两个真实 WAV 冒烟产物存在且格式正确。
- **T7 收尾**: commit 到 `cleanup/phase-b`(`feat(c2): acestep + sa3 engine workers with rust adapter`);`update_task_binding` 完成 + `report_to_leader` 附: 两 WAV 路径/参数/耗时、adapter port 契约、GPU 峰值、取消路径是否验证、遗留项。

## 硬约束
- **用 offline-cache 现成 runtime,别重装环境、别联网下载**;若现成 runtime 缺关键包,先停下报我,别擅自 pip install 联网。
- 冒烟**最小参数**,只证明端到端出 WAV,不做质量评审。
- GPU 一次一个,串行;跑前 nvidia-smi 确认空闲。
- **Timbre 命名**,注释不引旧 P 编号;健壮(错误/取消/超时/OOM 处理)。
- **不越界**: 不接 UI、不做完整 job 生命周期/状态机(C3)、不建 MCP(C5)。本批只做"引擎能被 Rust 驱动出 WAV"。
- 只读用 AceStep/SA3 缓存与模型,不改动它们;不碰 `.claude/`、`licenses/`、其他 `.project-evidence` 保留证据。
- 任一验证不绿、或 GPU/环境异常,立即停下报 leader,不硬扛长跑。
