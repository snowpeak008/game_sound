# 第三批-b · 合唱 6 单声部重跑（放宽超时）

> 上次(BATCH3)首条 boys-choir 超 12min 被护栏停,0/6。harness 没坏,纯粹超时线太紧(8GB 上合唱单条 ~12-15min,首条还要冷加载模型)。本批只改超时重跑。

## 唯一改动
- `workers/choir-demos/src/main.rs`:`PER_PART_TIMEOUT` 从 `12 * 60` 改为 `25 * 60`(25min),给足冷加载+慢档余量。
- **其余一律不动**:仍 6 单声部、steps=30、instrumental=false、lm_thinking=true、走 `GenerationService::generate_music` 经 DTO、GPU-VAE 由 adapter 拥有。

## 执行
- 重跑全 6 单声部:boys-choir / girls-choir / young-adult-male-choir / young-adult-female-choir / middle-aged-male-choir / middle-aged-female-choir。
- 建议先渲 2 条 checkpoint(如 boys-choir + young-adult-female-choir)确认能在 25min 内出且显存没爆,再续 4 条。
- 落 `workers/choir-demos/generated/*.wav`(6) + 更新 manifest(声部→文件→caption+GPU峰值)。
- 预期总耗时较长(6×~12-15min ≈ 90min+),正常,别因慢就中途放弃。

## 红线（不变）
dit=sft 永禁 turbo;合唱必开 thinking;GPU VAE;走正规用例经 DTO deny_unknown_fields,不碰 infra 字段、不硬编 turbo/vae/offload;不 commit。

## 停止条件
单条 >25min 不出 / OOM / CPU-VAE 回退 → 停,报已完成部分,不反复重试。

## 预防针（报告里如实写）
AceStep 年龄控制软、偏年轻,中年/童声可能只部分像、单声部纯净度不保证——渲出来如实标,用户耳判。

## 收尾（workerId 由 leader 发你）
1. `update_task_binding(id=<workerId>, status="completed", progress=100, completionSummary="合唱6单声部重跑:渲成N/6")`
2. `report_to_leader(workerId=<workerId>, status="completed", summary="合唱6单声部重跑完成,详见PTY")`
3. queued/leader busy → 不重试。
