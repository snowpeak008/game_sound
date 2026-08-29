# SFX 候选二轮扩搜 — 5 路 Codex 并行 Plan(只读检索)

> Leader: Claude(只规划/汇总) · Workers: 5×Codex(并行检索) · 日期: 2026-08-01
> 目标:在 PX-087 一轮调研 + 决策表基础上,**并行铺开二轮更广更深的检索**,拿回更多候选与更硬的信息,补足现有盲区(尤其"能过商用关的模型"和"音质证据")。

## 0. 全体硬约束(每个 lane 都必须遵守)

- **纯只读检索**:只查公开模型卡、公开代码仓库、许可证页、ModelScope 索引、公开 benchmark/评测/社区帖。
- **禁止**:下载权重/代码、安装依赖、登录 HF、接受任何 gated 条款、写入 token、运行任何模型、git commit、open_folder、修改任何已有文档。
- 信息缺失一律写 `未知/需核实`,**严禁编造** bytes/SHA/许可证名/benchmark 数字。
- 每条结论**附来源 URL**;区分[官方模型卡]/[代码仓库]/[许可证页]/[第三方评测]。
- 项目底线上下文:绝对离线、商用发行、Windows-first、目标机 RTX 3060 Ti **8GB**、目标是 7 类游戏音效(雪地脚步/熊吼/虎啸/连续剑击/枪声/空调声/女孩非言语啜泣)。
- **商用许可是第一过滤器**:非商用(CC-BY-NC 等)只作参照,重点找能真正商用的。
- 已知事实:MOSS-SoundEffect v2.0 已被用户实听否决;Stable Audio Open Small 已被用户选为当前取包目标(存疑许可,hard gated)。别在这两个上重复基础调研,除非有**新增**信息。

## 1. 输出位置

每个 lane 写到 `.project-evidence/tests/PX-087-sfx-model-comparison-plan/research-round2/lane-<N>-<主题>.md`。
不覆盖一轮的 `sfx-candidate-*.md` / `DECISION-TABLE.md`;这轮是增量。

## 2. 五路分工(互不重叠)

### Lane 1 — 漏网/新候选(2025–2026)
找我们 17 候选清单**之外**的 SFX/Foley/text-to-audio/text-to-sound 模型,尤其:
- 2025–2026 新发布的;许可为 **Apache-2.0 / MIT / CC-BY(可商用)** 的优先;
- 能本地推理(有开源权重+推理代码,不是纯闭源云 API);
- 覆盖环境音/拟音/动物/金属冲击/枪械等游戏音效类型。
每个新候选给:repo id、许可、参数量/采样率/最长时长、是否专用SFX、来源。

### Lane 2 — 商用许可深挖 + 四 lane 复核
- 专门检索**明确 permissive 许可**且能做 SFX 的模型(把"能过商用关"这条主线做厚);
- 对一轮已有的关键候选(Stable Audio 3 Small SFX、Stable Audio Open Small、Dasheng-AudioGen、及任何存疑项)复核**权重/代码/依赖/输出四 lane**各自的许可与商用边界,找一轮没查清的条款细节(营收门槛、AUP、署名/分发义务、输出权利归属)。

### Lane 3 — 8GB / 量化 / Windows-CUDA 可行性
- Dasheng-AudioGen 的 **GGUF Q4/Q8** 到底能不能在 Windows+CUDA+8GB 跑,有无社区实证、质量损失报告;
- Stable Audio Open Small / Stable Audio 3 Small SFX 在 8GB 上的实际显存占用、offload/半精度/量化方案、Windows 跑通案例;
- 其他候选在消费级 8GB 卡上的可行性证据。给具体数字+来源,没有就写`未知`。

### Lane 4 — 取包 / 镜像 / 合规源
- 对候选(尤其可商用的)找 **ModelScope 原生 Windows/CUDA 包、hf-mirror token 透传、其他合规镜像**的可得性;
- 哪些 permissive 候选**无 gate 可直取**(这对绕开 HF 不可达问题最有价值);
- 每条路径注明是否需登录/授权/token,是否第三方,权利是否闭合。

### Lane 5 — 音质 / 横评 / 盲评证据
- 找 SFX/Foley 模型的**独立 benchmark、盲评、排行榜、社区质量帖**(如 AudioGen vs Stable Audio vs Tango vs MMAudio vs Dasheng 的横评,FAD/CLAP 分数,主观 MOS);
- 特别关注**近景金属脆响、枪械、动物吼叫、非言语哭声**这类难点的表现报告;
- 明确区分[客观指标]与[主观评测],标注样本量/来源可信度。这是我们最缺的音质信号。

## 3. 每个 worker 的收尾(必须执行,不能跳)

1. `mcp__ccpanes__update_task_binding(id="<你的 WORKER_ID>", status="completed", progress=100, completionSummary="Lane<N>: 找到X个新候选/Y条关键发现,文件=lane-<N>-*.md")`
2. `mcp__ccpanes__report_to_leader(workerId="<你的 WORKER_ID>", status="completed", summary="Lane<N> 关键收获: ...")`
3. 若 report 返回 `{queued:true, leader busy}` 不重试,引擎会补投。

## 4. Leader 汇总(worker 全回来后)
合并 5 份 lane 文件 → 更新/补充决策表 → 向用户汇报新增候选、能过商用关的选项、音质证据、更优取包路径。
