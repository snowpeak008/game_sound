# MOSS-SoundEffect 官方档(100步)重测 — Codex 执行 Plan

> Leader: Claude(规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 背景:此前 MOSS 只跑了 2~4 步(官方推荐 100 步),导致"呜呜呜"噪声。本轮按官方档重测,让用户听 MOSS 真实水平。
> **禁止下载/联网/换模型;不动既有 PX-078/PX-079 产物;MOSS 已在本地。**
> **GPU 串行前提:本 plan 只在 GPU 空闲时跑(生成前 nvidia-smi 确认无其它 ACE/python 占用);单 8GB 卡一次只跑一个生成。**

## 官方推荐参数(来自 offline-cache/models/MOSS-SoundEffect-v2.0/README.md)
`num_inference_steps=100`、`cfg_scale=4.0`、`sigma_shift=5.0`、`seconds` 按场景(2~10s)。脚本 `tools/sfx/run_moss_soundeffect_v2.py` 已支持 `--steps/--cfg-scale/--sigma-shift/--seconds/--max-inference-seconds/--prompt/--negative-prompt/--seed/--output`。用与此前成功运行相同的 MOSS python 环境(参考 PX-078/PX-079 的实际调用方式复用,先确认可加载再跑)。

## T0 — 环境确认(不吃 GPU)
- 确认 MOSS 代码目录 `offline-cache/MOSS-TTS/moss_soundeffect_v2` 与其 python 环境可用;复用 PX-078/PX-079 里记录的成功调用方式(prompt/负prompt 也可复用 PX-079 各段现成描述)。
- 输出根:`.project-evidence/tests/moss-sfx-official-100steps/`。

## T1 — 单场景步数消融探针(关键,先做,做完停)
目的:一次同时回答"MOSS 真实水平"和"几步收敛"。选 **1 个最能证伪、且 PX-079 有现成 prompt 可 A/B 对比旧 4 步产物的场景:连续剑击(continuous sword clashes)**,**复用 PX-079 `04-sword-clash-rhythm` 段的 prompt + negative_prompt 原样、同 seed(20260801)、同 cfg 4/sigma 5/seconds 4**,只变步数,串行各跑一次:
- **steps=50** → 输出 `.../moss-sfx-official-100steps/sword-steps050.wav`
- **steps=100** → `.../sword-steps100.wav`
- **steps=150** → `.../sword-steps150.wav`
(枪声不在 PX-079 现有集内,放到 T2 批量,用 leader 另发的 gunshot prompt。)每次生成前 nvidia-smi 确认 GPU 空闲,严格串行。
- 逐个记录 **wall time(load + generation)**、显存峰值、48k 与否、有无有效瞬态/事件结构。
- **三首跑完立即 report_to_leader**,附:各步数的耗时 + 三个 wav 路径 + 客观是否成形。**之后暂停等 leader**(由 leader+用户对比听,决定用哪个步数批量、或改后台长跑)。
- **不设人为时间硬中断(旧 15 分钟 cap 已废除——它会砍掉正要测的结果)。** 为防单条命令撞 Codex ~30min 预算被截断、留下僵尸攥 GPU:**把每档生成放后台进程跑(nohup/后台 &)+ 短命令轮询完成**,跑到真完成为止,记录真实 wall time。
- 仅在 **OOM** 或**明显卡死(≥60 分钟无输出增长)** 才中断该首并报告;其余让它跑完拿真实数字。
- 若你判断自身命令预算撑不住这个后台轮询模式,**停下 report_to_leader 说明**,由 leader 用不受 30min 限制的后台任务接管长跑。
- 说明:MOSS 非蒸馏档,预期 50→100 有可闻提升、100→150 大概率趋平;用这三档实测确认收敛点与真实耗时。

## T2 —(仅 leader 批准后)批量重测其余场景
leader 确认耗时可接受后,按官方档串行补跑其余最硬场景,建议顺序:
1. 连续剑击(continuous sword clashes,`--seconds 4`)
2. 熊吼(bear roar,`--seconds 3`)
3. 虎啸(tiger roar,`--seconds 3`)
4. 雪地脚步(snow footsteps,`--seconds 2`)
5. 空调低频嗡鸣(air-conditioner hum,`--seconds 6`)
6. 女孩非言语哭泣(girl nonverbal sobbing,`--seconds 4`)
每首 `--steps 100 --cfg-scale 4.0 --sigma-shift 5.0`,prompt 复用 PX-079 对应段。**GPU 串行**,每首生成前 nvidia-smi 确认空闲。

## T3 — 后处理 + QA
每首归一化(峰值 −1~−3 dBFS,去 DC,尾部淡出)与 PX-078 一致;产 `*.wav.json` 记录参数+采样率+时长+峰值。

## T4 — 汇总
写 `.project-evidence/tests/moss-sfx-official-100steps/summary.md`:每场景 steps=100 的耗时/显存/输出路径,与旧 2~4 步产物对比说明(仅客观:是否出现有效瞬态/事件结构),人声/音色好坏留 leader+用户实听。**不下 green/yellow、不 commit、不 open_folder。**

## 收尾
- `update_task_binding(id=<WORKER_ID>)` + `report_to_leader(workerId=<WORKER_ID>)`:T1 计时结论(最重要)、各场景产物路径、有无 OOM/超时。
- 遇 OOM / 单首 >15min / 撞预算被截断风险,**停下报 leader**(长批量可由 leader 后台兜底)。
