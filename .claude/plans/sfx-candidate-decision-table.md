# SFX 候选决策表 — Codex 执行 Plan(零下载)

> Leader: Claude(只规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 目标:把 PX-087 已有的分散调研整合成**一张让用户拍板下哪个 SFX 模型的决策表**。
> **绝对约束:不下载、不联网、不安装、不接受任何 gated 条款、不运行任何模型、不 commit、不 open_folder。**

## 1. 背景(leader 已查证的事实,直接采信)

- **MOSS-SoundEffect v2.0 已被否决**:2026-08-01 按官方档做步数消融(连续剑击,50/100/150 步,证据见 `.project-evidence/tests/moss-sfx-official-100steps/`),用户实听 100 步版结论=**仍破音/糊/不清脆,质量差**。结论:是模型音色天花板,非步数问题。MOSS 不再作 SFX 主线。
- 本地 `offline-cache/models/` 无任何其他 SFX 模型(只有 MOSS/ACE-Step/Kokoro/Qwen)。
- 因此需要在 PX-087 的候选里选一个替代模型,选定后**另开任务**才会(经用户授权)下载。本任务只产出选型依据,**不下载**。

## 2. 输入材料(全部只读,禁止改动)

- `.project-evidence/tests/PX-087-sfx-model-comparison-plan/sfx-candidate-research.md`
- `.../sfx-candidate-deepdive.md`
- `.../sfx-candidate-expanded.md`(含 AudioLDM2/Tango(+2)/MMAudio/Meta AudioGen/Stable Audio Open Small/TangoFlux/AudioX/Auffusion/Woosh/Foley 等)
- `.../open-small-acquisition.md`(Stable Audio Open Small 取包路径核实)
- `knowledge/ai_memory/project_understanding/sfx_model_research.md`
- 项目铁律:绝对离线、商用发行、gated 模型须用户亲自接受、Windows-first、目标机 RTX 3060 Ti 8GB。

## 3. 交付物

在 `.project-evidence/tests/PX-087-sfx-model-comparison-plan/` 下写 **`DECISION-TABLE.md`**,包含:

### T1 — 单一决策表(每个候选一行,来源可溯)
列(务必齐全,信息缺失写 `未知/需核实`,**不许猜**):
1. 候选模型(名 + HF/ModelScope repo id)
2. **商用许可**:给明确 verdict —— `合格(可商用)` / `不合格(非商用/研究限定)` / `存疑(需核实)`,并注明许可证名(如 Apache-2.0 / Stability Community License / CC-BY-NC 等)。**这是第一过滤器:不合格的直接沉底。**
3. 是否 gated / 需接受条款 / 需登录才能取包
4. **离线可行性**:权重+推理代码能否本地跑(是否依赖闭源云 API、是否有本地推理路径)
5. **8GB 显存可行性**(3060Ti,参数量/已知显存占用)
6. 采样率 / 最长时长 / 是否专用 SFX(vs 通用音频/音乐)
7. 中/英 prompt 支持
8. 音质口碑与 SFX 适配(仅引用公开模型卡/评测措辞,**不得声称已验收**)
9. 取包路径(公开直链 / 需 HF 登录 / ModelScope)
10. 来源引用(文档名或 URL)

### T2 — leader 用的推荐排序
- 按「商用合格 → 离线可跑 → 8GB 可行 → SFX 适配」四关做排序,给 **Top-2 推荐 + 每个的下载授权代价**(要不要登录 HF、要不要接受条款、包多大)。
- 明确列出**被商用许可一票否决**的候选(如 CC-BY-NC 类)。
- 结尾一句话:给用户的「建议下哪个 + 为什么」,但**不替用户决定、不声称音质结论**。

## 4. 完成校验(worker 自检)
- `DECISION-TABLE.md` 每个候选每列都有值或标 `未知/需核实`;许可 verdict 三选一;每行有来源。
- 全程无下载/联网/安装痕迹;git status 不新增被 commit 的东西(evidence 本就 gitignored)。
- 不修改任何输入文档、不动 MOSS/accepted 产物。

## 5. 收尾(必须执行)
1. `mcp__ccpanes__update_task_binding(id=<WORKER_ID>, status="completed", progress=100, completionSummary="DECISION-TABLE.md 已出,Top-2=…,一票否决=…")`
2. `mcp__ccpanes__report_to_leader(workerId=<WORKER_ID>, status="completed", summary="…")`
3. 若 report 返回 `{queued:true, leader busy}` 不重试,引擎会补投。
