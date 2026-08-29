# 第二批-c · W2 人声 demo 重跑（30 步）

> 承接 BATCH2 的 C 部分：vocal-demos harness 正确，但 64 步在 8GB 上单条 >10min 触发护栏。用户拍板：**降到 30 步（记忆采纳配置 sft+30步）重跑全 8 档**。

## 唯一改动
- 在 `workers/vocal-demos/` harness 里把生成步数 **64 → 30**（这是 `MusicGenerationParams` 的公开 steps 参数，不是 infra 字段，可改）。
- 把 per-profile 超时从 300s **放宽到 720s(12min)**，防 30 步渲染(~4-6min)被误停。
- **其余一律不动**：仍走 `GenerationService::generate_music` 正规用例、经 DTO `deny_unknown_fields`；`instrumental=false`、`lm_thinking=true` 不变；sft/GPU-VAE 由 adapter 拥有不碰。

## 执行
- 跑全 8 档：female-warm-mid / female-breathy / female-clear-high / male-warm-low / male-clear-high / androgynous-airy / power-belt / rhythmic-chant。
- 每条约 30s、人声、开 thinking。渲好落 `workers/vocal-demos/generated/*.wav`，更新 `manifest.json`（每条记 GPU 名 + 峰值显存 + 用的 caption/lyrics 摘要）。
- 建议先 4 档 checkpoint（README 里那组）确认速度/显存没爆，再续跑剩 4 档。

## 红线（不变）
- dit=sft（turbo 永禁）；人声必开 thinking；GPU VAE；不绕 DTO、不碰 infra 字段、不引入 turbo/vae/offload 硬编（offload 由 adapter 自己决定，harness 不设）；不 commit。

## 停止条件
- 单档 >12min 不出 / OOM / CPU-VAE 回退 → 停，报已完成部分，不反复重试。

## 完成后收尾（workerId 由 leader 发你）
1. `update_task_binding(id=<workerId>, status="completed", progress=100, completionSummary="W2人声demo: 30步渲成N/8档")`
2. `report_to_leader(workerId=<workerId>, status="completed", summary="人声demo重跑完成,详见PTY")`
3. queued/leader busy → 不重试。
