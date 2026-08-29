# SA3 Small SFX 取包手把手流程(给用户的 runbook) — Codex 执行 Plan

> Leader: Claude · Worker: Codex · 日期: 2026-08-01
> 目标:给一个**不熟悉 HF 的用户**写一份能直接照做的取包 runbook——从"去哪里、点什么、敲什么命令、文件放哪、怎么校验"全程步骤化。
> **只写文档,不下载/不登录/不接受gate/不写token/不运行/不commit。** 命令用占位符(如 `<HF_TOKEN>`),严禁写入真实 token。

## 背景(已定,直接用)
- 目标模型 `stabilityai/stable-audio-3-small-sfx`,官方 safetensors 路线(A),第三方 GGUF 暂缓。
- 详细文件清单/gate 结构见同目录 `../PX-096-sa3-sfx-acquisition/DOSSIER.md`,直接引用别重查。
- 本机 HF 直连=000 不可达;ModelScope 无该原生包。目标机 Windows + RTX 3060 Ti 8GB。

## 交付物:`.project-evidence/tests/PX-096-sa3-sfx-acquisition/RUNBOOK.md`
要求:**中文、面向新手、步骤编号、命令可复制、关键处配'为什么'一句话**。含:

### 第 1 步 — 过 gate(带截图指引式描述)
- 精确 URL、登录、要审阅/存档的条款清单、确认 <100万营收、点哪个 Agree、怎么存 receipt。逐步写清"页面上看到什么、点哪里"。

### 第 2 步 — 建 HF token
- 在 HF 哪个页面建(给 URL:Settings→Access Tokens)、选 read/最小权限、怎么保存、**绝不粘哪里**(聊天/文件/日志/命令历史)。

### 第 3 步 — 选取包通道(决策树)
给一个"你符合哪条就走哪条"的决策树,每条**配可复制命令**:
- **通道 1:本机能通官方 HF(有代理/VPN)** → 用 `huggingface_hub`/`hf` CLI,`HF_TOKEN` 走环境变量,`hf download stabilityai/stable-audio-3-small-sfx --revision <REV> --include ...` 只取清单文件到指定目录。给 Windows PowerShell 和 bash 两种设 token 的写法。
- **通道 2:本机走 hf-mirror.com** → 设 `HF_ENDPOINT=https://hf-mirror.com` + 带 token 的下载命令;注明这是第三方、token 会发给镜像、要接受该风险、下完必须比对官方 hash。
- **通道 3:另一台能上网的机器下好再离线拷进来(最稳)** → 在机器B用官方 HF 下完整 snapshot,校验后用 U盘/局域网拷到本机某目录。给机器B的命令 + 拷贝注意。
- 每条都写清:装什么(`pip install huggingface_hub` 等)、下到哪个目录、只取 DOSSIER 列的文件、别取 GGUF/base/SAME。

### 第 4 步 — 放到本机哪里 + 校验
- 指定落地目录(建议 `offline-cache/staging/stable-audio-3-small-sfx/`,保持官方目录结构含 `t5gemma-b-b-ul2/`)。
- 给一段**校验步骤**:列文件、算每个文件 SHA-256、确认 LICENSE.md/LICENSE_GEMMA.md/NOTICE 在、记 revision;给 Windows(`Get-FileHash`)和 bash(`sha256sum`)两种命令。

### 第 5 步 — 交给 Codex
- 一句话告诉用户:弄完在对话里说"文件在 <目录>",leader 就派 Codex 接手 intake+测试。

## 附:一个参数化下载脚本模板(可选但推荐)
若可行,附一个 `download-sa3.ps1` 或 `.sh` 模板(token 从环境变量读、含 revision 与 include 列表、下完自动算 hash),但**不执行**,只作模板写进 RUNBOOK 或同目录。

## 收尾(必须做)
1. `mcp__ccpanes__update_task_binding(id="<WORKER_ID>", status="completed", progress=100, completionSummary="RUNBOOK.md 已出:gate+token+3通道决策树+校验+脚本模板")`
2. `mcp__ccpanes__report_to_leader(workerId="<WORKER_ID>", status="completed", summary="...")`
3. report 返回 {queued:true} 不重试。
