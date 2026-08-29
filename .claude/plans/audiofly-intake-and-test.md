# AudioFly 取包 + 许可闭环 + 8GB 实测 + 7 场景生成 — Codex 执行 Plan

> Leader: Claude(只规划/验收) · Worker: Codex(执行) · 日期: 2026-08-01
> 目标:把 AudioFly(科大讯飞,Apache-2.0,专用SFX,44.1kHz)从 ModelScope 取到本地,做许可/安全闭环,实测 8GB 可行性,生成 7 场景给用户盲听。
> **本 plan 只做"测试候选",不下 green、不 commit、不声称可商用发布。人工盲听是唯一质量裁决。**

## 0. 授权边界与铁律

- 已获用户授权:从 **ModelScope 官方 `iflytek/AudioFly`** 取包(Apache-2.0,非 gated,匿名)。**仅此一个模型、仅官方源**。
- 禁止:取任何第三方镜像/转换件;接受任何 gated 条款;把 token 发给第三方;联网调用云 API;修改用户 Unity 工程 / accepted 产物 / offline-cache 既有模型;git commit;删除任何东西(要移只移 _trash)。
- 遇任何组件许可无法闭环、或反序列化审计发现风险 → **停下 report_to_leader,不要继续生成**。
- 所有产物写到 `.project-evidence/tests/PX-095-audiofly-intake/`(evidence 已 gitignored)。

## T1 — 取包 + 完整性校验
1. 用 ModelScope 官方客户端/API 取 `iflytek/AudioFly`,**固定 revision(master 当前 commit,记下 commit id)**,存到隔离 staging 目录(如 `offline-cache/staging/AudioFly/`,不要直接进正式 models/)。
2. 逐文件复算 SHA-256,与 Lane4 已记录的公开索引比对(model.ckpt=e14b6a…、flan-t5 pytorch_model.bin=93249e…、bigvgan_generator.pt=b42626…、vae.ckpt=951948…)。不一致立即停。
3. 保存官方文件清单、bytes、SHA-256、模型卡快照、LICENSE(若有)到 evidence。

## T2 — 许可四 lane 闭环
对 AudioFly 逐件核 **权重/代码/依赖/输出**:根有无 LICENSE/NOTICE;捆绑 FLAN-T5(应 Apache)、BigVGAN(核其许可)、VAE(核来源与许可)、`.cu`/Python 代码许可。写 `LICENSE-CLOSURE.md`:每件=组件·许可·来源·verdict(闭合/存疑/失败)。**任一件失败或存疑到影响商用 → 标注并停下报 leader,先别生成正式测试资产**(可先只做 8GB 冒烟不留资产)。

## T3 — 隔离安全审计
`.ckpt/.pt` 是高风险反序列化格式:在隔离环境用安全方式检查(如 `torch.load` 前先静态扫描 pickle opcodes / 用 weights_only 或等价手段);审 Gitee 推理代码 `trust_remote_code` 面。写 `SECURITY-AUDIT.md`。有可疑即停。

## T4 — 建环境 + 8GB 实测
1. 按 AudioFly 官方要求建**隔离 Python 环境**(勿污染 ACE venv 3.11);装依赖(尽量用已授权网络/本地 wheel)。
2. 先跑**单场景冒烟**(连续剑击),`nvidia-smi` + `torch.cuda.max_memory_allocated/reserved` 记录 **RTX 3060 Ti 8GB 真实峰值**、冷/热启动、生成耗时、RTF、采样率。
3. 若 OOM → 记录并试半精度/降配;仍 OOM 就停下报 leader(结论:8GB 不可行)。

## T5 — 7 场景生成 + 后处理 + QA
8GB 冒烟通过后,生成 7 场景各 1–2 seed:雪地脚步 / 熊吼 / 虎啸 / 连续剑击 / 枪声 / 空调声 / 女孩非言语啜泣。用项目已有确定性 FFmpeg 后处理成 48kHz stereo PCM24 + audio-qa.json。写 `blind-listening-pack.md`(每条:场景/prompt/seed/路径/客观指标)。**不下音质结论**,留给用户实听。

## T6 — findings
写 `FINDINGS.md`:取包完整性、许可闭环结论、安全审计、8GB 实测数字、7 场景产物清单、仍未知项。**不判 green/yellow/red,不 commit。**

## 收尾(必须执行)
1. `mcp__ccpanes__update_task_binding(id="<WORKER_ID>", status="completed", progress=100, completionSummary="AudioFly: 取包/许可/安全/8GB=…,7场景产物在 PX-095")`
2. `mcp__ccpanes__report_to_leader(workerId="<WORKER_ID>", status="completed", summary="…")`
3. 中途任一 gate(许可失败/安全风险/8GB不可行)触发 → 停下用同样方式上报当前进度,别硬扛。
4. report 返回 `{queued:true}` 不重试。
