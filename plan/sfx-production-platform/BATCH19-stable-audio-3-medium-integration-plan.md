# Batch 19 — Stable Audio 3 Medium 可替换接入与有界验证计划

状态：实现完成；真实 CUDA 烟测通过；仍为 `diagnostic_only`，等待有界 6 条人工质量验收  
日期：2026-08-16

## 1. 目标

在不覆盖 Stable Audio 3 Small-SFX、MOSS、Woosh/TangoFlux 历史证据的前提下，把
`stabilityai/stable-audio-3-medium` 接入现有 SoundEffects ModelPack 槽位。公开 SFX
请求、任务、盲评和交付合同保持不变；模型差异只存在于签名 ModelPack、私有 Worker
设置和诊断资格状态中。

本批不声明 Medium 已达到产品质量。只有真实本地权重、固定 revision/bytes/SHA-256、
离线 CUDA 推理、技术门禁和有界人工试听全部闭合后，才允许产生资格结论。

## 2. 已知约束

- 目标机器为 RTX 3060 Ti 8 GiB；官方公布的短音频 FP16 峰值显存低于 8 GiB，但仍须
  在本机验证，不能把官方数字当成本地通过证据。
- 官方 Medium 仓库需要 Hugging Face 人工同意条款并登录。AI 不代替用户接受条款，
  不伪造 token，也不把 HTTP 401 写成下载成功。
- 当前原生 Windows 环境没有 `flash_attn`；官方代码存在 PyTorch SDPA 路径，但是否能在
  本机以可接受速度和显存运行必须通过真实烟测。不得静默回落到其它模型。
- 权重、Python/CUDA 运行时与应用软件继续分离，最终通过外置 ModelPack 安装和验证。

## 3. 实施范围

1. `timbre-runtime.v1.json` 对 `stable-audio-3` 强制声明严格的 `model_variant`：
   `small-sfx` 或 `medium`；其它引擎不得携带该字段。
2. Rust runtime resolution 保存并重验该身份；source-development 旧 Small 路径显式投影
   为 `small-sfx`，不再依赖目录名推断。
3. 已验证的外置 Stable Audio 3 ModelPack 统一走 provider-neutral Worker envelope；
   Medium 设置携带 `model_variant=medium`，Small 旧开发路径继续兼容原 envelope。
4. Stable Audio Worker 支持 manifest-bound `timbre-model-identity.v1.json`，逐文件重验模型
   与文本编码器 SHA-256；输出报告使用该身份，不硬编码冒充 Small。
5. Provider selector 对 Medium 只报告 `available_unapproved`，禁止进入正式 candidate planning；
   资格提升必须由后续固定 profile + 独立审查完成。
6. 提供可恢复、不会接受条款的下载/准备脚本。脚本只有在用户已完成官方许可且提供本机
   Hugging Face 登录后才开始下载，并在项目的 `offline-cache/staging` 内暂存。

## 4. 有界质量验证

首次真实验证固定为 3 类 × 2 seeds，共 6 条，不无限扩张：

- 具体拟音：雪地脚步或金属踏板脚步；
- 技能/科幻：清晰单次能量技能；
- 持续声景：风雨、燃烧或森林中的一种短窗口。

自动门禁先检查可解码、时长、声道、峰值/削波、静音、重复/退化和显存；通过后才生成
一次盲评包。人工只需评价这 6 条，结论用于决定“继续调参一次、保留为局部路由、或淘汰”，
不得自动追加无上限轮次。

## 5. 退出条件

- Rust/JSON Schema 对模型 variant、缺失/null/未知值/跨引擎字段保持严格一致；
- Medium ModelPack 未获许可、缺文件、hash 不符、CUDA/依赖不闭合时 fail-closed；
- 旧 Small source-development 与现有 MOSS 路径无回归；
- 真实烟测前状态只能是 `blocked_gated_access` 或 `diagnostic_only`；
- 没有真实试听证据时，任何类别不得标记 `qualified`。
