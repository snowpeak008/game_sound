# Stable Audio 3 Small SFX — intake + 许可闭环 + 8GB 实测 + 7 场景生成 Plan

> Leader: Claude · Worker: Codex · 日期: 2026-08-01
> 目标:官方 snapshot 已在本地,做完整性/许可/安全闭环,实测 8GB,生成 7 场景给用户盲听。
> **本 plan 是"测试候选",不下 green、不 commit、不声称可发布。人工盲听是唯一质量裁决。**

## 0. 已知事实(直接用)
- 官方 snapshot 已下载:`offline-cache/staging/stable-audio-3-small-sfx/`,revision `ae12755283df9d62ca39a9b050a39a0b607b8c20`,17 文件(含 `t5gemma-b-b-ul2/`),`LICENSE.md`+`LICENSE_GEMMA.md`+`NOTICE` 齐。model.safetensors 2270384940 bytes、t5gemma model.safetensors 1183022944 bytes。
- 权重是 **safetensors(安全格式,不执行代码)**,反序列化风险远低于 AudioFly 的 .ckpt。
- 取包细节/gate 结构见 `../PX-096-sa3-sfx-acquisition/DOSSIER.md`。

## 0.1 铁律
- 不下载其它模型(推理代码等官方开源依赖可装,但只从官方源:Stability-AI/stable-audio-3 GitHub、PyPI);不接受任何新 gated 条款;不联网调用云 API;不 commit;不删除(要移只移 _trash);不改用户 Unity/accepted 产物。
- 任一 gate(许可失败/安全风险/8GB OOM)→ 停下 report_to_leader,别硬扛。
- 产物写 `.project-evidence/tests/PX-097-sa3-sfx-intake/`。

## T1 — 完整性 + revision 记录
逐文件算 SHA-256,写 `T1-INTEGRITY.json`(路径/bytes/sha256/revision)。确认 17 文件与 DOSSIER 清单一致、无多取 GGUF/base/SAME。

## T2 — 许可四 lane 闭环
核 权重/代码/依赖/输出:官方 `LICENSE.md`(Stability Community)+`LICENSE_GEMMA.md`(Gemma,T5Gemma)+`NOTICE` 都在,逐条记义务(营收门槛/AUP/署名 `Powered by Stability AI`/Gemma §3.2 传递)。写 `LICENSE-CLOSURE.md`,verdict 预期"结构可闭合"。**注明:商用注册(<100万)是发布前用户/法务动作,本测试阶段仅生成候选给用户听、不发布,不构成越权**;若发现任何 NC/冲突组件则停下报 leader。

## T3 — 安全审计
safetensors 安全格式,做基本核验(确认确为 safetensors、无夹带可执行 pickle);审官方推理代码依赖面。写 `SECURITY-AUDIT.md`。

## T4 — 建环境 + 8GB 实测
1. 按官方 `Stability-AI/stable-audio-3` 要求建**隔离 Python 环境**(勿污染 ACE venv);装官方推理栈(优先 FP16 CUDA 路径)。用本地 staging snapshot 作模型路径,别联网重下权重。
2. 单场景冒烟(连续剑击),记 **RTX 3060 Ti 8GB 真实峰值**(`torch.cuda.max_memory_allocated/reserved` + nvidia-smi)、冷/热启动、生成耗时、RTF、采样率。
3. OOM → 试 FP16/分块解码/降配;仍 OOM 停下报 leader。

## T5 — 7 场景生成 + 后处理 + QA
8GB 冒烟过后,生成 7 场景各 1–2 seed:雪地脚步/熊吼/虎啸/连续剑击/枪声/空调声/女孩非言语啜泣。确定性 FFmpeg 后处理成 48kHz stereo PCM24 + audio-qa.json。写 `blind-listening-pack.md`(场景/prompt/seed/路径/客观指标)。**不下音质结论**,留给用户实听。先 FP16 基线,Q8/量化以后另说。

## T6 — findings
写 `FINDINGS.md`:完整性、许可闭环、安全、8GB 实测数字、7 场景产物清单、未知项。不判 green、不 commit。

## 收尾(必须做)
1. `mcp__ccpanes__update_task_binding(id="<WORKER_ID>", status="completed", progress=100, completionSummary="SA3: 许可/安全/8GB=…,7场景在 PX-097")`
2. `mcp__ccpanes__report_to_leader(workerId="<WORKER_ID>", status="completed", summary="…")`
3. 中途任一 gate 触发就停下同样方式上报。report 返回 {queued:true} 不重试。
