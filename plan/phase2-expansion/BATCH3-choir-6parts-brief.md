# 第三批 · 合唱 6 单声部 demo（分开渲，供抽听）

> 用户实听反馈:合唱要更多层次,要求**一次把 6 单声部全渲、分开听**。本批只做 demo 抽听,不进产品预设(听完用户挑保留哪些再 productize)。

## 6 个单声部（各一条独立 demo）
1. 童男 boys choir
2. 童女 girls choir
3. 青年男 young adult male choir
4. 青年女 young adult female choir
5. 中年男 mature/middle-aged male choir
6. 中年女 mature/middle-aged female choir

## 技术路 = AceStep 生成（复用 vocal-demos harness 模式）
- **新建 `workers/choir-demos/`**，照搬 `workers/vocal-demos/` 已验证的 harness 结构:thin composition root，只构造公开 `MusicGenerationParams` DTO → 调 `GenerationService::generate_music` → 轮询正常 job API。**不直接调 Python worker、不碰 provider/runtime 字段**。
- 6 个 choir profile，每个一条**手写 caption**描述"多人合唱、该年龄×性别、齐唱/群声混融、无词元音(ah/ooh)"——**是合唱不是独唱**(caption 里写 multiple voices / choir / unison ensemble,别写 solo lead)。
- 参数:`instrumental=false`、`lm_thinking=true`(合唱走人声路必开)、约 30s、steps=30、GPU-VAE(由 adapter 拥有)。lyrics 用精简无词元音段落标签(如 `[Intro] Ah [Build] Ooh ah [Peak] Ah ah ah [Outro] Ooh`)。
- caption 参考(可微调,保持"合唱/多人/该年龄性别/无词元音"三要素):
  - 童男:`children's boys choir, multiple young boy voices in unison, bright innocent tone, wordless vowels, natural blend, spacious hall`
  - 童女:`children's girls choir, multiple young girl voices in unison, sweet light bright tone, wordless vowels, pure blend, spacious hall`
  - 青年男:`young adult male choir, several young men voices in unison, warm focused tenor-baritone blend, wordless vowels, resonant, hall`
  - 青年女:`young adult female choir, several young women voices in unison, clear bright soprano-alto blend, wordless vowels, smooth, hall`
  - 中年男:`mature middle-aged male choir, seasoned weathered men voices, grounded warm low blend, wordless vowels, full-bodied, hall`
  - 中年女:`mature middle-aged female choir, seasoned women voices, rounded warm resonant blend, wordless vowels, rich, hall`

## 输出
- `workers/choir-demos/generated/*.wav`(6 条) + `manifest.json`(声部 → 文件 → caption/lyrics 摘要 + GPU 名 + 峰值显存)。

## 预防针（写进报告,别粉饰）
- AceStep 年龄控制是软的、有偏年轻倾向:**中年/老年可能只部分像,单声部纯净度不保证**。这是模型特性,渲出来如实标注,用户耳判。

## 红线（不变）
dit=sft 永禁 turbo;人声/合唱必开 thinking;GPU VAE;走正规用例经 DTO deny_unknown_fields,不碰 infra 字段、不硬编 turbo/vae/offload;**不 commit**。

## 停止条件
单条 >12min 不出 / OOM / CPU-VAE 回退 → 停,报已完成部分,不反复重试。建议先渲 2-3 条 checkpoint 确认显存没爆再续。

## 收尾（workerId 由 leader 发你）
1. `update_task_binding(id=<workerId>, status="completed", progress=100, completionSummary="合唱6单声部:渲成N/6")`
2. `report_to_leader(workerId=<workerId>, status="completed", summary="合唱6单声部完成,详见PTY")`
3. queued/leader busy → 不重试。
