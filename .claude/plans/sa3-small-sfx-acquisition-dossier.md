# Stable Audio 3 Small SFX 取包+许可 dossier — Codex 执行 Plan(只读零下载)

> Leader: Claude(只规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 目标:为用户过 gate + 取包给出**精确步骤 + 文件清单 + 第三方转换件许可核实**,避免白费劲或踩雷。
> **绝对约束:只读检索,不下载/不联网安装/不登录HF/不接受任何gated条款/不写token/不运行模型/不commit/不open_folder。信息缺失写「未知/需核实」,不编造,每条附来源URL。**

## 背景(leader 已定)
SFX 目标 = `stabilityai/stable-audio-3-small-sfx`(技术最强,但双 gate:Stability+Gemma)。本机 HF 不可达。参考已有 `open-small-acquisition.md` 的方法论。**AudioFly 教训**:第三方转换/顶层许可标签可能藏 CC-BY-NC 等冲突,必须逐组件核。

## 交付物:`.project-evidence/tests/PX-096-sa3-sfx-acquisition/DOSSIER.md`

### T1 — 官方 gate 精确步骤
- SA3 Small SFX 的 HF gate 到底要接受哪些(Stability License + Privacy + **Gemma Terms** + 共享联系信息),逐条列出,附官方 gate 文本/文档 URL。
- 商用条件细节:营收门槛、注册、AUP、署名(`Powered by Stability AI` 是否强制)、输出权利/免责——引官方许可原文。
- Gemma 层:T5Gemma 受哪些限制(Section 3.2、Prohibited Use Policy)、分发/传递义务。

### T2 — 官方文件清单(用于 intake,不下载)
- 官方 gated Files 页匿名可列名的文件 + 页面显示大小(精确 bytes/SHA/revision 标 [U] 未知)。
- 文本编码器 T5Gemma(`t5gemma-b-b-ul2` 等)所需文件清单 + 其 gate/许可。
- 标明哪些是运行必需、哪些冗余(勿重复取 ckpt/safetensors)。

### T3 — audio.cpp GGUF 路线核实(重点,防 AudioFly 式雷)
- `audio.cpp` 的 Stable Audio 3 Small SFX GGUF(F16 2.36GB/Q8 1.68GB):**转换者是谁、provenance、是否声明沿用上游许可、有无独立 LICENSE/NOTICE**。
- 关键判断:走 GGUF **是否仍需先在官方 HF 完成 Stability+Gemma gate**(几乎必然是),GGUF 不能绕 gate;转换件本身的商用许可风险。
- audio.cpp 的 Windows CUDA 构建/预编译包要求(compute capability、driver 版本)、8GB 适配已知信息。

### T4 — 取包路径比较(本机 HF 000)
- 官方 PyTorch 权重路径 vs audio.cpp GGUF 路径,各自:是否需你本人 gate、是否需 token、是否第三方、供应链风险、Windows/8GB 适配。给推荐顺序。

## 收尾(必须执行)
1. `mcp__ccpanes__update_task_binding(id="<WORKER_ID>", status="completed", progress=100, completionSummary="SA3 SFX dossier: gate步骤/文件清单/GGUF许可核实 已出")`
2. `mcp__ccpanes__report_to_leader(workerId="<WORKER_ID>", status="completed", summary="...")`
3. report 返回 {queued:true} 不重试。
