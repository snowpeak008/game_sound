# 关键文件清单

> 这里只记录理解项目和恢复开发所需的关键文件，不列全部源码。

## 入口与权威文档

| 文件 | 作用 | 读取状态 |
|---|---|---|
| `AI_README.md` | AI 协作入口和记忆系统规则 | 已读 |
| `AGENTS.md` | Codex 入口，要求继续读 AI_README 和 INDEX | 已读 |
| `README.md` | 项目一句话说明、当前状态和固定边界 | 已读 |
| `plan/00_INDEX.md` | 计划文档权威顺序、已确认决策、专题索引 | 已读 |
| `plan/01_PRODUCT_SCOPE.md` | 产品范围、MVP、发布门禁 | 已读 |
| `plan/04_SYSTEM_ARCHITECTURE.md` | 分层、进程拓扑、核心组件、数据流 | 已读 |
| `plan/12_AI_MODEL_AND_WORKERS.md` | provider、modelpack、worker、TTS、门禁 | 已读 |
| `plan/16_COMMERCIAL_LICENSE_COMPLIANCE.md` | 商用、许可证、gated 模型和人工审批 | 已读 |
| `plan/17_TEST_AND_QUALITY.md` | 测试金字塔、音频 golden、安全和性能门禁 | 已读 |
| `PHASE0_EXECUTION_PLAN.md` | Phase 0 工作包与停止条件 | 已读 |
| `DEVELOPMENT_PLAN.md` | 历史调研与完整产品计划来源 | 已读摘要 |
| `PROJECT_TRANSFER_MEMORY_AND_PLAN.md` | D 盘迁移、P0-020 恢复点和 E 盘清理策略 | 已读 |

## 原子任务与人工门禁

| 文件 | 作用 | 读取状态 |
|---|---|---|
| `plan/devplan/00_INDEX.md` | 原子开发计划总入口 | 已读 |
| `plan/devplan/02_PHASE0_TASKS.md` | P0-001..P0-030 任务表 | 已读 |
| `plan/devplan/07_PHASE5_TASKS.md` | P5-001..P5-021 加固、安装与商用发布任务表 | 已读 |
| `plan/devplan/08_MANUAL_GATES.md` | MG-000..MG-007 操作卡 | 已读 |
| `plan/devplan/09_EXECUTION_ORDER.md` | 自动连续执行、失败和停止规则 | 已读 |

## 工程入口

| 文件 | 作用 | 读取状态 |
|---|---|---|
| `package.json` | npm workspace、Node/npm 版本和 JS CI | 已读 |
| `Cargo.toml` | Rust workspace、crate 清单和 lint 策略 | 已读 |
| `pyproject.toml` | Python/uv worker workspace | 已读 |
| `toolchain-lock.json` | 锁定工具链版本、来源、hash 和许可记录 | 已读 |
| `tools/ci/Invoke-Ci.ps1` | 离线总 CI 入口 | 已读 |

## 最新任务证据

| 文件/目录 | 作用 | 读取状态 |
|---|---|---|
| `licenses/runtime/P0-018_FINDINGS.md` | 英文 Kokoro TTS spike 结论 | 已读 |
| `licenses/runtime/P0-019_FINDINGS.md` | procedural DSP SFX fallback 结论 | 已读 |
| `.project-evidence/tests/P0-018/` | 英文 TTS 实测输出与报告 | 已发现 |
| `.project-evidence/tests/P0-019/` | SFX DSP 候选与报告 | 已发现 |
| `.project-evidence/tests/P0-020/` | BGM spike 本地证据：首个 60 秒 raw/normalized/loop/QA/manifest、3 个清晰配器变体与 variant-summary；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-021/blind-pack/` | P0-021 当前本地盲听包：playlist、answer key、score sheet、README、manifest、2 个已归一化样本；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-022/offline-security-audit.json` | P0-022 app-level 离线/CSP/loopback-token 安全夹具报告；OS 防火墙发布级门禁按 `ADR-004` deferred | 已生成 |
| `.project-evidence/tests/P0-023/thin-slice/` | P0-023 Brief→ProjectDocument→RenderPlan/FFmpeg→Unity-style bundle schema 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-024/` | P0-024 Unity Editor/UPM 骨架验证证据：`unity-validation-report.json` 与 `unity-editor-open.log`；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-025/` | P0-025 Unity 真实导入/ForceUpdate/GUID/Windows Player smoke 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-026/` | P0-026 最低/推荐硬件资源基线：`hardware-resource-report.json` 与 `HARDWARE_RESOURCE_REPORT.md`；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-027/` | P0-027 provider decisions、Phase 0 SBOM 与许可/安全/性能综合报告；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-028/` | P0-028 traceability 校验报告：`traceability-check.json` 与 `TRACEABILITY_REPORT.md`；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-029/` | P0-029 Phase 0 Go/No-Go 技术审查 JSON 与 Markdown；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P0-030/` | P0-030 internal baseline 证据：`baseline-report.json` 与 `BASELINE_REPORT.md`；目录被 `.gitignore` 忽略 | 已生成 |
| `tools/music/run_acestep_spike.py` | P0-020/PX-042 ACE-Step runner，带阶段事件/失败证据/GPU VAE 参数；PX-042 已支持歌词、lyric file、有人声/纯音乐、vocal language、BPM、key、time signature 和 fade 参数；PX-071 已增加 UTF-8 stdio hardening 与 lyrics/caption integrity evidence；PX-085 已扩展 `task_type`、`src_audio`、`reference_audio`、repaint window、cover strength 和 ACE 5Hz LM thinking 参数 | 已更新 |
| `tools/music/analyze_bgm_candidate.py` | P0-020 BGM QA 工具：ffprobe/ffmpeg 解码、peak/RMS、loop seam、10 次 repeat decode | 已新增 |
| `tools/music/run-vocal-quality-pack.mjs` | PX-042 ACE-Step 有人声听审包生成器：多 seed 生成、FFmpeg 归一化、技术 QA、候选评分和 manifest 输出；PX-044 支持 `--preset-manifest`/`--no-default-presets`，PX-045 支持 preset 级 `instrumental` mode；PX-071 固定 child env 的 UTF-8/offline 边界 | 已更新 |
| `tools/music/vocal_quality_presets/party-reunion-60s.zh.json` | PX-042 家庭聚会/朋友酒会/兴奋氛围中文有人声 60s preset 与歌词 | 已新增 |
| `tools/music/vocal_quality_presets/love-after-separation-60s.zh.json` | PX-042 爱情分离后伤心主题中文有人声 60s preset 与歌词 | 已新增 |
| `tools/music/vocal_quality_presets/heartbreak-electronic-60s.zh.json` | PX-077 失恋后电子音乐中文有人声 60s preset 与歌词《凌晨还亮着》 | 已新增 |
| `tools/music/vocal_quality_reviews/px-042-user-review.zh.json` | PX-043 记录用户对 PX-042 的人工初审：源码开发阶段可通过但需优化，非最终质量、非 MG-003、非 provider green | 已新增 |
| `tools/music/music-quality-iteration.mjs` | PX-043 将 PX-042 manifest 和人工初审转成 2-15 后续质量开发顺序与下一批生成策略 | 已新增 |
| `tools/music/build-vocal-optimization-presets.mjs` | PX-044 生成 6 个 ACE-Step 优化 preset、48 次候选尝试计划和 batch runner 命令预览 | 已新增 |
| `tools/music/vocal-batch-screening.mjs` | PX-047 读取 PX-044 生成结果，按机器 QA 和 score 给每首歌保留 top 2 技术候选 | 已新增 |
| `tools/music/vocal-listening-pack.mjs` | PX-048 从 PX-047 top 候选生成 human-only 听审包、评分模板和 CSV，不允许 AI 自批最终质量 | 已新增 |
| `tools/music/vocal_quality_reviews/px-048-user-source-review.zh.json` | PX-048 记录用户对当前人工审核的判断：源码阶段可继续，但质量仍需优化，非最终质量、非 MG-003、非 provider green | 已新增 |
| `tools/music/build-px-049-acestep-provider-result.mjs` | PX-049 将 PX-048 existing audio source pack 包装成标准 MusicProviderResult 与 candidate batch | 已新增 |
| `tools/music/acestep-provider-admission-pack.mjs` | PX-068 ACE-Step provider admission：将 PX-048 existing-audio source-pack route 纳入 provider catalog，active generation route 仍 blocked | 已新增 |
| `tools/music/acestep-source-development-gate-pack.mjs` | PX-069 ACE-Step source-development gate：把用户源码阶段人工审核转为 8 条可执行生成队列，并保留非最终质量边界 | 已新增 |
| `tools/music/acestep-generation-recovery-pack.mjs` | PX-070 ACE-Step generation recovery matrix：读取 PX-044/PX-050/PX-069，固化失败分类、retry/reprocess/QA rerun/hard block 策略 | 已新增 |
| `tools/music/acestep-lyrics-encoding-pack.mjs` | PX-071 ACE-Step lyrics UTF-8 audit：检查 runner/spike hardening、歌词输入 SHA 完整性和旧日志 mojibake warning | 已新增 |
| `tools/music/music-representative-quality-pack.mjs` | PX-073 音乐代表性质量听审包：从 vocal/instrumental/loop repair/encoding/SFX gap 证据选出 3+3 盲化音乐条目，不复制或改写音频 | 已新增 |
| `tools/reviews/music-listening-review-recorder.mjs` | PX-074 音乐听审结果记录器：绑定 PX-073 pack/WAV SHA，拒绝 AI reviewer、stale pack、缺 notes/时间和 incomplete complete，可生成整改草稿 | 已新增 |
| `tools/reviews/music-source-internal-baseline-preflight.mjs` | PX-075 源码阶段 internal baseline fail-closed 预检：汇总 music/SFX 证据并输出 blocker，不创建 tag/release 或代填听审 | 已新增 |
| `tools/sfx/sfx-modelpack-intake-kit.mjs` | PX-076 SFX ModelPack intake kit：为 Stable Audio 3 Small SFX 生成模板，或扫描本地 source dir 生成 hash-linked `modelpack.draft.json`，不安装/不接受条款/不运行模型 | 已新增 |
| `tools/sfx/build-requested-sfx-check-pack.mjs` | PX-077 生成用户请求的单文件 SFX 检查包；当前为 procedural DSP fallback，不是真实 SFX ModelPack 输出 | 已新增 |
| `tools/reviews/build-px-077-request-check.mjs` | PX-077 本地 source-stage 风险检查：校验歌曲/SFX hash、技术合同、提示词风险词和重复引用 | 已新增 |
| `tools/music/build-instrumental-quality-batch.mjs` | PX-050 生成无人声 BGM instrumental batch manifest，并复制本轮 preset 输入 | 已新增 |
| `tools/music/music-structure-postprocess-pack.mjs` | PX-052 对 vocal/instrumental top 候选做本地 WAV probe、section evidence 和 loop risk proxy 汇总 | 已新增 |
| `tools/sfx/sfx-model-route-plan.mjs` | PX-053 生成 SFX true modelpack 路线计划，覆盖 5 类音效并保持 provider blocked | 已新增 |
| `tools/sfx/build-sfx-brief-suite.mjs` | PX-054 生成 8 个 SFX AudioBrief/Intent，覆盖 object impact、footstep、ambience、human nonverbal、weapon | 已新增 |
| `tools/sfx/sfx-modelpack-adapter-contract.mjs` | PX-055 固定未来 SFX modelpack adapter DTO、输出 WAV 合同和 scheduler/ledger/security 边界 | 已新增 |
| `tools/sfx/run-sfx-modelpack-batch.mjs` | PX-056 SFX modelpack batch entrypoint；provider 未 ready 时只写 blocked attempts，不调用 run | 已新增 |
| `tools/reviews/audio-quality-audit-pack.mjs` | PX-057 本地音频审核辅助包：读取 PX-052/PX-056，计算音乐指纹、重复/近似相似和风险标记，SFX 无真实音频时阻断 | 已新增 |
| `tools/reviews/generated-asset-intake-pack.mjs` | PX-058 生成资产工程链路 dry-run：从 PX-057 选择源码阶段 eligible 音乐候选，生成 ProjectDocument dry-run 和 Unity Bundle blockers | 已新增 |
| `tools/music/instrumental-loop-repair-pack.mjs` | PX-059 instrumental loop 修复包：读取 PX-052 risky loop，输出 endpoint-window proxy repair WAV、wrapped-crossfade listening WAV 和修复指标 | 已新增 |
| `tools/reviews/repaired-music-asset-intake-pack.mjs` | PX-060 repaired music asset intake dry-run：合并 PX-058 vocal 草案和 PX-059 repaired instrumental loop，生成 8 资产 ProjectDocument dry-run | 已新增 |
| `tools/sfx/sfx-modelpack-readiness-pack.mjs` | PX-061 Stable Audio 3 Small SFX ModelPack readiness dry-run：检查本地 pack schema/hash/roles/security/MG-002 receipt，默认 blocked no local pack | 已新增 |
| `tools/sfx/sfx-modelpack-install-probe.mjs` | PX-062 SFX ModelPack 显式 install/probe guard：只有 PX-061 ready 且显式 allow-install 才调用 registry，默认不安装 | 已新增 |
| `tools/sfx/sfx-technical-quality-pack.mjs` | PX-064 SFX 技术质量筛查工具：分析未来真实 modelpack WAV 的 contract/hash/峰值/瞬态/尾音/loop boundary/human review flags，默认无真实音频 blocked | 已新增 |
| `tools/sfx/sfx-human-review-pack.mjs` | PX-065 SFX human-only 听审包工具：从 PX-064 技术通过候选生成 review manifest/template/score sheet，AI reviewer 被拒绝 | 已新增 |
| `tools/reviews/sfx-reviewed-asset-intake-pack.mjs` | PX-067 SFX reviewed asset intake dry-run：从 PX-065 human-promoted item 生成 SFX ProjectDocument dry-run、ExportProfile 指纹和 Unity Bundle blockers | 已新增 |
| `tools/music/instrumental_quality_presets/game-town-warm-loop-60s.zh.json` | PX-045 无人声温暖小镇聚会循环 BGM preset | 已新增 |
| `tools/music/instrumental_quality_presets/sad-rain-memory-loop-60s.zh.json` | PX-045 无人声雨后回忆循环 BGM preset | 已新增 |
| `tools/music/music-structure-contract.mjs` | PX-046 解析有人声 lyric section tags，并为无人声 preset 生成 intro/loop/outro 结构合同 | 已新增 |
| `tools/music/procedural-bgm-renderer.mjs` | PX-001/PX-039/PX-040/PX-041 本地 procedural BGM renderer：生成清晰分层 48 kHz stereo PCM24 WAV；PX-039 增加三种 60s longform style profile，PX-040 增加三种 24s premium-short best-effort profile，PX-041 增加三种 32s melodic-groove profile，不需要模型、网络或 worker | 已更新 |
| `tests/js/procedural-bgm-renderer-px-001.test.mjs` | PX-001 测试：确定性 WAV、PCM24 header、loop metrics passed、MG-003 保留、无网络/进程/ProjectDocument 写入 | 已新增 |
| `tools/music/build-px-039-listening-pack.mjs` | PX-039 本地听审包生成器：离线生成三种 60s intro/loop/outro 音乐 WAV、manifest 和 README | 已新增 |
| `tests/js/procedural-longform-listening-pack-px-039.test.mjs` | PX-039 测试：三种 longform WAV、PCM24/60s/intro-loop-outro 合同、distinct hashes、音频代理指标和本地离线边界 | 已新增 |
| `.project-evidence/tests/PX-039/listening-pack/manifest.json` | PX-039 本地听审包 manifest：三首 60s WAV 的路径、hash、结构、指标和边界 | 已生成 |
| `.project-evidence/tests/PX-039/listening-pack/README.md` | PX-039 本地听审包说明：三首 WAV 的听审重点 | 已生成 |
| `tools/music/build-px-040-best-short-pack.mjs` | PX-040 本地短时高质量试听包生成器：离线生成三种 24s best-effort 音乐 WAV、manifest 和 README | 已新增 |
| `tests/js/procedural-best-short-pack-px-040.test.mjs` | PX-040 测试：三种 24s best-effort WAV、短结构、PCM24、distinct hashes、音频代理指标和本地离线边界 | 已新增 |
| `.project-evidence/tests/PX-040/best-short-pack/manifest.json` | PX-040 本地短时高质量听审包 manifest：三首 24s WAV 的路径、hash、结构、指标和边界 | 已生成 |
| `.project-evidence/tests/PX-040/best-short-pack/README.md` | PX-040 本地短时高质量听审包说明：三首 WAV 的听审重点 | 已生成 |
| `tools/music/build-px-041-melodic-groove-pack.mjs` | PX-041 本地旋律/律动修复包生成器：离线生成三种 32s、16 小节 melodic groove WAV、manifest 和 README | 已新增 |
| `tests/js/procedural-melodic-groove-pack-px-041.test.mjs` | PX-041 测试：三种 32s melodic groove WAV、16th grid、backbeat、syncopated bass、melody motif、PCM24、distinct hashes 和本地离线边界 | 已新增 |
| `.project-evidence/tests/PX-041/melodic-groove-pack/manifest.json` | PX-041 本地旋律/律动修复包 manifest：三首 32s WAV 的路径、hash、结构、指标和边界 | 已生成 |
| `.project-evidence/tests/PX-041/melodic-groove-pack/README.md` | PX-041 本地旋律/律动修复包说明：三首 WAV 的听审重点 | 已生成 |
| `.project-evidence/tests/PX-042-vocal-quality-pack/manifest.json` | PX-042 ACE-Step 有人声听审包主 manifest：两首 60s 中文有人声歌曲、多 seed、选中 WAV、hash、QA 与边界 | 已生成 |
| `.project-evidence/tests/PX-042-vocal-quality-pack/party-reunion-60s-zh/manifest.json` | PX-042 家庭聚会/酒会主题候选 manifest，选中 seed `2026071903` | 已生成 |
| `.project-evidence/tests/PX-042-vocal-quality-pack/love-after-separation-60s-zh/manifest.json` | PX-042 爱情分离伤心主题候选 manifest，选中 seed `2026071912` | 已生成 |
| `docs/product-experience/PX-042_FINDINGS.md` | PX-042 当前结论：真实本地 ACE-Step 有人声样曲已生成并通过技术 QA，等待用户听审；不批准最终音质或 MG-003 | 已新增 |
| `.project-evidence/tests/PX-043-quality-iteration/quality-iteration-plan.json` | PX-043 质量迭代计划：记录 PX-042 初审结论、2-15 顺序和下一批 8 seed x 3 prompt variant 策略 | 已生成 |
| `.project-evidence/tests/PX-043-quality-iteration/README.md` | PX-043 质量迭代证据说明 | 已生成 |
| `.project-evidence/tests/PX-044-vocal-optimization-batch/manifest.json` | PX-044 优化 preset batch manifest：6 个 preset、48 次 planned generation attempts、runner 命令预览 | 已生成 |
| `.project-evidence/tests/PX-044-vocal-optimization-batch/README.md` | PX-044 优化 preset batch 说明 | 已生成 |
| `.project-evidence/tests/PX-044-vocal-optimization-batch/generated/manifest.json` | PX-044 实际 batch 生成总 manifest：6/6 presets、48/48 normalized WAV candidates | 已生成 |
| `.project-evidence/tests/PX-047-vocal-batch-screening/screening-report.json` | PX-047 机器筛选报告：每首 top 2 技术候选和机器 QA 边界 | 已生成 |
| `.project-evidence/tests/PX-047-vocal-batch-screening/README.md` | PX-047 筛选报告摘要和 top candidates | 已生成 |
| `.project-evidence/tests/PX-048-vocal-listening-pack/manifest.json` | PX-048 top 4 vocal listening pack manifest，等待/记录 human-only 源码阶段 review | 已生成 |
| `.project-evidence/tests/PX-048-vocal-listening-pack/README.md` | PX-048 听审包说明和音频条目列表 | 已生成 |
| `.project-evidence/tests/PX-049-acestep-source-pack-provider/manifest.json` | PX-049 source-pack provider DTO 生成证据，默认生成 provider 仍 blocked | 已生成 |
| `.project-evidence/tests/PX-068-acestep-provider-admission/manifest.json` | PX-068 provider admission 证据：source-stage existing-audio route ready，active generation route blocked | 已生成 |
| `.project-evidence/tests/PX-068-acestep-provider-admission/provider-catalog.source-stage.json` | PX-068 source-stage provider catalog：existing-audio route enabled，active generation disabled | 已生成 |
| `.project-evidence/tests/PX-068-acestep-provider-admission/provider-results/` | PX-068 per-track MusicProviderResult smoke DTO：2 条 vocal track source-pack provider result | 已生成 |
| `.project-evidence/tests/PX-069-acestep-source-development-gate/manifest.json` | PX-069 source-development gate 证据：8 条 ACE 队列 ready，可继续 2-15 源码阶段迭代 | 已生成 |
| `.project-evidence/tests/PX-069-acestep-source-development-gate/generation-queue.source-stage.json` | PX-069 8 条源码阶段 ACE generation queue，6 条 vocal、2 条 instrumental | 已生成 |
| `.project-evidence/tests/PX-070-acestep-generation-recovery/manifest.json` | PX-070 recovery matrix 证据：64/64 candidates ready，0 failed/incomplete，恢复策略已固化 | 已生成 |
| `.project-evidence/tests/PX-070-acestep-generation-recovery/recovery-matrix.json` | PX-070 ACE-Step generation retry/reprocess/QA rerun/hard block 决策矩阵 | 已生成 |
| `.project-evidence/tests/PX-071-acestep-lyrics-encoding/manifest.json` | PX-071 UTF-8 hardening 证据：64/64 input integrity pass，legacy log warnings recorded | 已生成 |
| `.project-evidence/tests/PX-071-acestep-lyrics-encoding/lyrics-encoding-report.json` | PX-071 lyrics/caption input SHA、runner hardening 和旧日志 mojibake warning 报告 | 已生成 |
| `.project-evidence/tests/PX-073-music-representative-quality-pack/manifest.json` | PX-073 代表性音乐质量包证据：3 vocal + 3 repaired instrumental ready，SFX blocked | 已生成 |
| `.project-evidence/tests/PX-073-music-representative-quality-pack/blind-listening-index.csv` | PX-073 盲化音乐听审索引，列出 6 个 MUSIC-xx 标签、音频路径和 SHA | 已生成 |
| `.project-evidence/tests/PX-073-music-representative-quality-pack/answer-key.json` | PX-073 听审后追踪用 answer key：blind label 到 track/preset/seed/source evidence | 已生成 |
| `.project-evidence/tests/PX-073-music-representative-quality-pack/human-review-template.json` | PX-073 human-only 源码阶段音乐听审模板 | 已生成 |
| `.project-evidence/tests/PX-074-music-listening-review-recorder/manifest.json` | PX-074 human-only 音乐听审记录器证据：6 个音乐条目 pending，reviewed_count=0，SFX blocked | 已生成 |
| `.project-evidence/tests/PX-074-music-listening-review-recorder/listening-review-template.json` | PX-074 可填写听审输入模板，绑定 PX-073 manifest SHA 和每个 MUSIC-xx WAV SHA | 已生成 |
| `.project-evidence/tests/PX-074-music-listening-review-recorder/remediation-tasks.json` | PX-074 人工 fail/reject 后的整改草稿输出；默认无人工结论所以 task_count=0 | 已生成 |
| `.project-evidence/tests/PX-075-source-internal-baseline-preflight/manifest.json` | PX-075 internal baseline 预检：当前 5 pass/6 blocked，ready_for_source_internal_baseline=false | 已生成 |
| `.project-evidence/tests/PX-075-source-internal-baseline-preflight/blockers.json` | PX-075 当前 6 个阻断项：音乐听审未完成与 SFX 无真实音频/技术/人工/intake 通过 | 已生成 |
| `.project-evidence/tests/PX-076-sfx-modelpack-intake-kit/manifest.json` | PX-076 SFX ModelPack intake kit 证据：当前 template-only，等待本地 Stable Audio 3 Small SFX source dir | 已生成 |
| `.project-evidence/tests/PX-076-sfx-modelpack-intake-kit/drafts/modelpack.template.json` | PX-076 `modelpack.json` 模板；不是已验证 source manifest，不可直接视为安装授权 | 已生成 |
| `.project-evidence/tests/PX-076-sfx-modelpack-intake-kit/drafts/mg002-acceptance-template.json` | PX-076 MG-002 acceptance 模板；AI 不可填写 accepted=true | 已生成 |
| `.project-evidence/tests/PX-077-heartbreak-electronic-song/heartbreak-electronic-60s-zh/manifest.json` | PX-077 失恋电子有人声歌曲候选 manifest，选中 seed `2026071977` | 已生成 |
| `.project-evidence/tests/PX-077-heartbreak-electronic-song/heartbreak-electronic-60s-zh/seed-2026071977/normalized-24bit.wav` | PX-077 选中歌曲 WAV：48 kHz stereo PCM24，60 秒，SHA-256 `30aa48005eeb8a5113916d2814781dce70dd63993cda999ba785b35b0adeaf56` | 已生成 |
| `.project-evidence/tests/PX-077-requested-sfx-check-pack/manifest.json` | PX-077 用户请求 SFX 单文件检查包 manifest；SFX 为 procedural fallback | 已生成 |
| `.project-evidence/tests/PX-077-requested-sfx-check-pack/requested-sfx-check-combined.wav` | PX-077 合并 SFX WAV：雪地脚步、熊吼、虎吼、连续刀剑碰撞，段间 2 秒，SHA-256 `ab069eec69a1d522a7fca4d68d3044a25c242998e42bb8e9eea2ee927a313d02` | 已生成 |
| `.project-evidence/tests/PX-077-request-risk-check/risk-check.json` | PX-077 本地风险检查：状态 `px077_request_local_risk_check_pass_source_stage`，risk_flags=[] | 已生成 |
| `knowledge/music_design_experience/INDEX.md` | PX-083 后新增音乐设计经验包入口：model-led 路线、duration 规则、Route A/B、ACE 探测结论和来源策略 | 已新增 |
| `knowledge/music_design_experience/music_director_contract.md` | `MusicDesignPlan` 合同草案：LLM 音乐导演输出自然时长、section map、配器、模型调用、修复和听审清单 | 已新增 |
| `knowledge/music_design_experience/genre_playbooks.md` | 初版流派/编曲经验包：战争悲伤、中国世界杯主题、失恋电子、聚会酒会和游戏自适应音乐 | 已新增 |
| `.project-evidence/tests/PX-083-acestep-advanced-capability-probe/manifest.json` | PX-083 本机 ACE-Step 高级能力探测：8GB tier3、0.6B LM 推荐但本地缺失、Turbo 支持 repaint/cover、base-only lego/complete/extract 当前 blocked | 已生成 |
| `schemas/music/music-design-plan.v1.schema.json` | PX-084 MusicDesignPlan v1 严格合同：自然时长、段落、轨道、生成策略、组装和修补策略 | 已新增 |
| `tools/music/music-design-plan.mjs` | PX-084 MusicDesignPlan validator/builder：校验段落连续、强度/张力曲线、层数、多轨引用和 motif 复现 | 已新增 |
| `tools/music/prompts/music-design-director-system.v1.txt` | PX-084 本地音乐导演提示词：要求输出 schema-valid JSON，禁止散文式长 prompt 和最终质量声明 | 已新增 |
| `schemas/music/acestep-generation-plan.v1.schema.json` | PX-085 ACE-Step advanced generation plan 合同：Route A 分段 text2music、Route B repaint、模型目录、命令参数和 readiness | 已新增 |
| `tools/music/acestep-advanced-plan.mjs` | PX-085 ACE-Step 高级计划器：从 MusicDesignPlan 生成每段 runner 命令、组装顺序、repaint 窗口，并显式阻断缺失 `acestep-5Hz-lm-0.6B` | 已新增 |
| `schemas/music/music-plan-quality-report.v1.schema.json` | PX-086 MusicPlanQualityReport 合同：计划检查、音频检查、修补建议和非最终质量边界 | 已新增 |
| `tools/music/music-plan-quality-report.mjs` | PX-086 音乐计划达成度/质量门禁：拦截长空白、削波、段落能量不动和计划强度-实际音频不匹配 | 已新增 |
| `tests/js/music-design-plan-px-084.test.mjs` | PX-084 定向测试：验证战争感 MusicDesignPlan、拒绝 flat plan、确保本地 schema 驱动 | 已新增 |
| `tests/js/acestep-advanced-plan-px-085.test.mjs` | PX-085 定向测试：验证分段/repair 命令、缺 LM 阻断、LM 存在时 thinking route ready | 已新增 |
| `tests/js/music-plan-quality-report-px-086.test.mjs` | PX-086 定向测试：验证 plan-only 报告、强度匹配音频通过、长静音音频被拒绝 | 已新增 |
| `.project-evidence/tests/PX-050-instrumental-quality-batch/manifest.json` | PX-050 instrumental batch 输入 manifest：2 preset x 8 seed | 已生成 |
| `.project-evidence/tests/PX-050-instrumental-quality-batch/generated/manifest.json` | PX-050 实际 instrumental 生成总 manifest：16 个候选 | 已生成 |
| `.project-evidence/tests/PX-051-instrumental-batch-screening/screening-report.json` | PX-051 instrumental 机器筛选报告，16/16 candidates 通过技术筛选 | 已生成 |
| `.project-evidence/tests/PX-052-structure-postprocess-pack/manifest.json` | PX-052 结构 postprocess evidence：8 items，4 个 instrumental loop proxy risky | 已生成 |
| `.project-evidence/tests/PX-053-sfx-model-route/manifest.json` | PX-053 SFX modelpack 路线计划：provider ready=false，generation_enabled_now=false，5 类音效覆盖 | 已生成 |
| `.project-evidence/tests/PX-054-sfx-brief-suite/manifest.json` | PX-054 SFX brief suite：8 个 briefs/intents，5 类音效覆盖，generated_audio_count=0 | 已生成 |
| `.project-evidence/tests/PX-055-sfx-modelpack-adapter-contract/manifest.json` | PX-055 SFX modelpack adapter contract：schema 支持 modelpack_generated_audio DTO，provider still blocked | 已生成 |
| `.project-evidence/tests/PX-056-sfx-modelpack-batch/manifest.json` | PX-056 SFX blocked batch evidence：8/8 attempts blocked，provider.run 未调用，generated_audio_count=0 | 已生成 |
| `.project-evidence/tests/PX-057-audio-quality-audit/manifest.json` | PX-057 本地音频审核辅助证据：8 个 music items，4 个 loop risky，SFX generated_audio_count=0，外部版权库未使用 | 已生成 |
| `.project-evidence/tests/PX-058-generated-asset-intake/manifest.json` | PX-058 资产 dry-run 证据：4 个 PX-047 vocal eligible、4 个 blocked、Unity Bundle 仍因 rendered/right/MG-003 阻断 | 已生成 |
| `.project-evidence/tests/PX-058-generated-asset-intake/project-document.dry-run.json` | PX-058 schema-valid ProjectDocument dry-run；只用于工程链路验证，不写用户项目 | 已生成 |
| `.project-evidence/tests/PX-059-instrumental-loop-repair/manifest.json` | PX-059 loop 修复证据：4 个 risky instrumental loop 输出 proxy repair 与 wrapped-crossfade listening WAV，4/4 机器 proxy 和 boundary 均 ok-needs-listening | 已生成 |
| `.project-evidence/tests/PX-060-repaired-music-asset-intake/manifest.json` | PX-060 combined intake 证据：4 个 vocal + 4 个 repaired instrumental 共 8 个音乐资产 dry-run，Unity Bundle 仍 blocked | 已生成 |
| `.project-evidence/tests/PX-060-repaired-music-asset-intake/project-document.dry-run.json` | PX-060 schema-valid ProjectDocument dry-run；只用于合并资产链路验证，不写用户项目 | 已生成 |
| `.project-evidence/tests/PX-061-sfx-modelpack-readiness/manifest.json` | PX-061 SFX ModelPack readiness 证据：当前 no local pack/no MG-002 receipt/hash closure missing，generated_audio_count=0 | 已生成 |
| `.project-evidence/tests/PX-062-sfx-modelpack-install-probe/manifest.json` | PX-062 SFX ModelPack install/probe guard 证据：当前 PX-061 not ready，install_invoked=false，generated_audio_count=0 | 已生成 |
| `.project-evidence/tests/PX-064-sfx-technical-quality/manifest.json` | PX-064 SFX 技术筛查默认证据：当前无真实 SFX 音频，analyzed_audio_count=0，等待 PX-063 真实 batch | 已生成 |
| `.project-evidence/tests/PX-064-sfx-technical-quality/README.md` | PX-064 技术筛查证据说明：列出本地筛查边界与无最终音质批准 | 已生成 |
| `.project-evidence/tests/PX-065-sfx-human-review-pack/manifest.json` | PX-065 SFX human review pack 默认证据：当前 no technical-pass SFX，review_item_count=0 | 已生成 |
| `.project-evidence/tests/PX-065-sfx-human-review-pack/human-review-template.json` | PX-065 人工听审模板：仅 human reviewer 可记录源码阶段 SFX 判断 | 已生成 |
| `.project-evidence/tests/PX-065-sfx-human-review-pack/score-sheet.csv` | PX-065 SFX 听审评分表 CSV | 已生成 |
| `.project-evidence/tests/PX-065-sfx-human-review-pack/README.md` | PX-065 听审包说明：默认无真实音频条目且不批准 MG-003 | 已生成 |
| `.project-evidence/tests/PX-067-sfx-reviewed-asset-intake/manifest.json` | PX-067 SFX reviewed intake 默认证据：当前 no human-promoted SFX，planned_assets=0 | 已生成 |
| `.project-evidence/tests/PX-067-sfx-reviewed-asset-intake/project-document.dry-run.json` | PX-067 schema-valid ProjectDocument dry-run；只用于 SFX reviewed intake 链路验证，不写用户项目 | 已生成 |
| `.project-evidence/tests/PX-067-sfx-reviewed-asset-intake/README.md` | PX-067 dry-run 说明：默认 blocked，等待真实 SFX 生成/筛查/人工听审 | 已生成 |
| `.project-evidence/tests/PX-046-structure-contract/manifest.json` | PX-046 当前有人声/无人声 preset 的结构合同 manifest | 已生成 |
| `.project-evidence/tests/PX-046-structure-contract/README.md` | PX-046 结构合同说明 | 已生成 |
| `docs/product-experience/PX-043_FINDINGS.md` | PX-043 当前结论：用户初审可通过但需优化，下一轮质量开发计划就绪 | 已新增 |
| `docs/product-experience/PX-044_FINDINGS.md` | PX-044 当前结论：6 个优化 preset batch 已准备，但未运行 ACE-Step 生成 | 已新增 |
| `docs/product-experience/PX-045_FINDINGS.md` | PX-045 当前结论：无人声 BGM preset 路线与 runner instrumental mode 已准备 | 已新增 |
| `docs/product-experience/PX-046_FINDINGS.md` | PX-046 当前结论：结构合同就绪，但不检查真实音频或替代 MG-003 | 已新增 |
| `docs/product-experience/PX-047_FINDINGS.md` | PX-047 当前结论：PX-044 当前 batch 已筛选完成，但仅为机器 QA 排序 | 已新增 |
| `docs/product-experience/PX-048_FINDINGS.md` | PX-048 当前结论：top vocal listening pack 已准备，用户源码阶段审核可继续但质量仍需优化 | 已新增 |
| `docs/product-experience/PX-049_FINDINGS.md` | PX-049 当前结论：existing audio source pack provider bridge 已生成，不启用默认生成 provider | 已新增 |
| `docs/product-experience/PX-068_FINDINGS.md` | PX-068 当前结论：ACE-Step source-stage provider catalog route 可用，但 active generation 仍 blocked | 已新增 |
| `docs/product-experience/PX-069_FINDINGS.md` | PX-069 当前结论：源码阶段 ACE-Step generation gate ready，但不运行模型或批准最终质量 | 已新增 |
| `docs/product-experience/PX-070_FINDINGS.md` | PX-070 当前结论：ACE-Step generation recovery matrix ready，既有 64 候选均 machine-ready | 已新增 |
| `docs/product-experience/PX-071_FINDINGS.md` | PX-071 当前结论：歌词输入 UTF-8 完整且 runner 已硬化，旧日志 warning 仍保留为诊断线索 | 已新增 |
| `docs/product-experience/PX-073_FINDINGS.md` | PX-073 当前结论：音乐代表性质量包 ready，但 SFX 仍因无真实生成音频 blocked | 已新增 |
| `docs/product-experience/PX-074_FINDINGS.md` | PX-074 当前结论：音乐听审记录器 ready，但尚无人工 review input，不批准最终质量或 MG-003 | 已新增 |
| `docs/product-experience/PX-075_FINDINGS.md` | PX-075 当前结论：源码 internal baseline 预检 blocked，不能封账，release/signing/public_distribution 仍 false | 已新增 |
| `docs/product-experience/PX-076_FINDINGS.md` | PX-076 当前结论：SFX ModelPack intake kit 已可生成模板/本地扫描草案，但默认无 source dir，不生成 SFX | 已新增 |
| `docs/product-experience/PX-077_FINDINGS.md` | PX-077 当前结论：请求歌曲和 SFX 检查包已生成，本地风险检查通过；SFX 为 procedural fallback，仍需用户听审 | 已新增 |
| `docs/product-experience/PX-050_FINDINGS.md` | PX-050 当前结论：instrumental batch 已实际生成 16 个候选，等待筛选与听审 | 已新增 |
| `docs/product-experience/PX-051_FINDINGS.md` | PX-051 当前结论：instrumental 候选已机器筛选，但不是音质或 loop 通过 | 已新增 |
| `docs/product-experience/PX-052_FINDINGS.md` | PX-052 当前结论：结构证据已生成，instrumental loop proxy 全部 risky | 已新增 |
| `docs/product-experience/PX-053_FINDINGS.md` | PX-053 当前结论：true SFX modelpack 路线已规划但 provider blocked、未下载/未运行模型 | 已新增 |
| `docs/product-experience/PX-054_FINDINGS.md` | PX-054 当前结论：SFX brief suite 就绪，但没有下载/运行模型或生成音频 | 已新增 |
| `docs/product-experience/PX-055_FINDINGS.md` | PX-055 当前结论：SFX modelpack adapter DTO 合同就绪，示例 DTO 不是生成音频 | 已新增 |
| `docs/product-experience/PX-056_FINDINGS.md` | PX-056 当前结论：SFX batch entrypoint cleanly blocked，8/8 attempts 未运行模型 | 已新增 |
| `docs/product-experience/PX-057_FINDINGS.md` | PX-057 当前结论：本地审核辅助可用，但非外部版权审查、非法律结论、非音质批准 | 已新增 |
| `docs/product-experience/PX-058_FINDINGS.md` | PX-058 当前结论：资产 dry-run intake 可用，Unity Bundle 仍 blocked，不写用户项目 | 已新增 |
| `docs/product-experience/PX-059_FINDINGS.md` | PX-059 当前结论：instrumental loop 修复 WAV 已生成，但只是机器 loop proxy 修复候选，仍需听审 | 已新增 |
| `docs/product-experience/PX-060_FINDINGS.md` | PX-060 当前结论：repaired music combined intake dry-run 可用，8 个音乐资产仍需 human quality/rights 后才能真实提交 | 已新增 |
| `docs/product-experience/PX-061_FINDINGS.md` | PX-061 当前结论：SFX ModelPack readiness dry-run 可用，但默认没有本地 pack 或 MG-002 receipt，真音效仍未生成 | 已新增 |
| `docs/product-experience/PX-062_FINDINGS.md` | PX-062 当前结论：SFX ModelPack install/probe guard 可用，但默认不安装且 PX-061 未 ready | 已新增 |
| `docs/product-experience/PX-064_FINDINGS.md` | PX-064 当前结论：SFX 技术筛查工具可用，但真实 SFX batch 仍等待 PX-063 ModelPack 生成 | 已新增 |
| `docs/product-experience/PX-065_FINDINGS.md` | PX-065 当前结论：SFX human review pack 工具可用，但默认无 technical-pass 真实 SFX 条目 | 已新增 |
| `docs/product-experience/PX-067_FINDINGS.md` | PX-067 当前结论：SFX reviewed asset intake dry-run 可用，但默认无 human-promoted 真实 SFX 条目 | 已新增 |
| `tests/js/music-quality-iteration-px-043.test.mjs` | PX-043 测试：锁定人工初审边界、质量迭代顺序和本地证据输出 | 已新增 |
| `tests/js/vocal-optimization-presets-px-044.test.mjs` | PX-044 测试：锁定 6 个优化 preset、48 次尝试计划和 runner manifest 支持 | 已新增 |
| `tests/js/vocal-batch-screening-px-047.test.mjs` | PX-047 测试：锁定机器 QA 筛选、pending 状态和不运行模型边界 | 已新增 |
| `tests/js/instrumental-presets-px-045.test.mjs` | PX-045 测试：锁定 instrumental preset 和 runner 参数边界 | 已新增 |
| `tests/js/music-structure-contract-px-046.test.mjs` | PX-046 测试：锁定 lyric section 解析、无人声 intro/loop/outro 和 60s 结构预算 | 已新增 |
| `tests/js/vocal-listening-pack-px-048.test.mjs` | PX-048 测试：锁定 human-only review、score 范围、source review 和 PCM24 extensible WAV probe | 已新增 |
| `tests/js/acestep-source-pack-provider-px-049.test.mjs` | PX-049 测试：锁定 source-pack provider DTO、batch workflow 和不 spawn/联网边界 | 已新增 |
| `tests/js/acestep-provider-admission-pack-px-068.test.mjs` | PX-068 测试：锁定 source-stage provider route admission、active generation blocked 和本地离线边界 | 已新增 |
| `tests/js/acestep-source-development-gate-pack-px-069.test.mjs` | PX-069 测试：锁定用户源码阶段 review gate、8 条 generation queue 和不运行模型/联网边界 | 已新增 |
| `tests/js/acestep-generation-recovery-pack-px-070.test.mjs` | PX-070 测试：锁定 ACE generation recovery matrix、64 候选 ready 和日志裁剪/非生成边界 | 已新增 |
| `tests/js/acestep-lyrics-encoding-pack-px-071.test.mjs` | PX-071 测试：锁定 UTF-8 hardening、input SHA integrity 和 legacy log warning 分类 | 已新增 |
| `tests/js/music-representative-quality-pack-px-073.test.mjs` | PX-073 测试：锁定 3+3 盲化音乐包、missing audio fail-closed 和不 spawn/FFmpeg/联网/复制音频边界 | 已新增 |
| `tests/js/music-listening-review-recorder-px-074.test.mjs` | PX-074 测试：锁定 human-only review guard、完整/部分 review 状态、整改草稿和非模型/非联网边界 | 已新增 |
| `tests/js/music-source-internal-baseline-preflight-px-075.test.mjs` | PX-075 测试：锁定当前 blocked 预检、全量 fixture internal-only ready、部分听审阻断和非模型/非发布边界 | 已新增 |
| `tests/js/sfx-modelpack-intake-kit-px-076.test.mjs` | PX-076 测试：锁定 template-only、fixture source draft ready、坏 source fail-closed 和本地离线/不安装/不跑模型边界 | 已新增 |
| `tests/js/instrumental-quality-batch-px-050.test.mjs` | PX-050 测试：锁定 instrumental batch 输入、seed 计划和非质量批准边界 | 已新增 |
| `tests/js/music-structure-postprocess-pack-px-052.test.mjs` | PX-052 测试：锁定结构 postprocess pack、WAV probe、loop proxy 和不重写音频边界 | 已新增 |
| `tests/js/sfx-model-route-px-053.test.mjs` | PX-053 测试：锁定 blocked SFX modelpack slot、MG-002 gate、5 类音效路线和本地离线边界 | 已新增 |
| `tests/js/sfx-brief-suite-px-054.test.mjs` | PX-054 测试：锁定 SFX brief suite、schema/intent 校验、高风险非语言人声和不生成音频边界 | 已新增 |
| `tests/js/sfx-modelpack-adapter-contract-px-055.test.mjs` | PX-055 测试：锁定 modelpack_generated_audio DTO、输出 WAV 必填和不 spawn/联网边界 | 已新增 |
| `tests/js/sfx-modelpack-batch-px-056.test.mjs` | PX-056 测试：锁定 blocked batch entrypoint 不调用 provider.run、8/8 blocked 和 generated_audio_count=0 | 已新增 |
| `tests/js/audio-quality-audit-pack-px-057.test.mjs` | PX-057 测试：锁定本地指纹/重复审计、SFX blocked evidence 和不 spawn/联网边界 | 已新增 |
| `tests/js/generated-asset-intake-pack-px-058.test.mjs` | PX-058 测试：锁定 dry-run ProjectDocument、asset draft、Unity Bundle blockers 和不写项目/复制音频边界 | 已新增 |
| `tests/js/instrumental-loop-repair-pack-px-059.test.mjs` | PX-059 测试：锁定 risky loop 修复、PCM24 输出、机器 proxy 改善和本地离线边界 | 已新增 |
| `tests/js/repaired-music-asset-intake-pack-px-060.test.mjs` | PX-060 测试：锁定 vocal carry-forward、repaired instrumental intake、dry-run ProjectDocument 和本地离线边界 | 已新增 |
| `tests/js/sfx-modelpack-readiness-pack-px-061.test.mjs` | PX-061 测试：锁定 no-pack blocked、缺 MG-002 blocked、匹配 receipt ready 和本地离线边界 | 已新增 |
| `tests/js/sfx-modelpack-install-probe-px-062.test.mjs` | PX-062 测试：锁定 readiness blocked、ready no-install、显式 allow-install temp registry probe 和不运行模型 | 已新增 |
| `tests/js/sfx-technical-quality-pack-px-064.test.mjs` | PX-064 测试：锁定无真实音频 blocked、合成 WAV 筛查、坏候选 attention 和本地离线边界 | 已新增 |
| `tests/js/sfx-human-review-pack-px-065.test.mjs` | PX-065 测试：锁定 no-pass blocked、technical-pass 听审包、AI reviewer 拒绝和本地离线边界 | 已新增 |
| `tests/js/sfx-reviewed-asset-intake-pack-px-067.test.mjs` | PX-067 测试：锁定 no-human-pass blocked、human-promoted SFX dry-run ProjectDocument 和本地离线边界 | 已新增 |
| `docs/product-experience/PX-001_FINDINGS.md` | PX-001 当前结论：改善源码阶段 BGM 可听预览体验，但不批准主观质量或发布 | 已新增 |
| `apps/desktop/src/candidates/review.ts` | PX-002 候选试听队列摘要：ready/render/blocked/MG-003 计数、推荐候选和 action，不接收 raw model/provider/audio 对象 | 已更新 |
| `apps/desktop/src/dialogue/workbench.ts` | PX-002 对白工作流摘要：visible/ready/review/blocked 计数和下一步 action，不读取音频、不写 ProjectDocument | 已更新 |
| `docs/product-experience/PX-002_FINDINGS.md` | PX-002 当前结论：改善桌面候选试听和对白队列可扫读性，但不替代 MG-003 或发布批准 | 已新增 |
| `apps/desktop/src/audio/preview-session.ts` | PX-003 本地试听会话状态机：summary-only target、播放/暂停/停止/seek/loop、blocked 状态，不解码音频或调用外部进程 | 已新增 |
| `tests/js/audio-preview-session-px-003.test.mjs` | PX-003 测试：目标选择、播放控制、loop、阻断、payload 拒绝和 App transport strip 接入 | 已新增 |
| `docs/product-experience/PX-003_FINDINGS.md` | PX-003 当前结论：升级桌面 transport 交互层，但不批准 MG-003、音质或发布 readiness | 已新增 |
| `apps/desktop/src/audio/procedural-preview.ts` | PX-004 浏览器本地 procedural audition engine：为 summary-only SFX/BGM/Dialogue/Timeline target 合成 stereo preview buffer，并用 Web Audio 播放 offset/loop | 已新增 |
| `tests/js/procedural-preview-px-004.test.mjs` | PX-004 测试：确定性合成、profile 分流、blocked/over-budget 拒绝、Web Audio fake 播放桥和离线边界 | 已新增 |
| `docs/product-experience/PX-004_FINDINGS.md` | PX-004 当前结论：transport 在源码阶段可实际发声，但不批准 MG-003、音质或发布 readiness | 已新增 |
| `apps/desktop/src/audio/preview-progress.ts` | PX-005 本地试听播放进度投影：用开始时间、起始 frame、目标时长和 loop range 驱动 scrub/timecode，不写 ProjectDocument | 已新增 |
| `tests/js/audio-preview-progress-px-005.test.mjs` | PX-005 测试：非循环进度、loop 回绕、blocked/mismatch 边界和 App `requestAnimationFrame` 接入 | 已新增 |
| `docs/product-experience/PX-005_FINDINGS.md` | PX-005 当前结论：播放时 UI 进度跟随本地试听声音，但不批准 MG-003、音质或发布 readiness | 已新增 |
| `apps/desktop/src/audio/preview-target-link.ts` | PX-006 工作台 focus 到试听目标映射：candidate/dialogue/timeline summary ID 转 preview target，missing target 不扰动当前 transport | 已新增 |
| `tests/js/audio-preview-target-link-px-006.test.mjs` | PX-006 测试：target-id 映射、existing/missing target selection、unsafe id 拒绝和 App 选择联动接入 | 已新增 |
| `docs/product-experience/PX-006_FINDINGS.md` | PX-006 当前结论：候选、对白行和时间线 clip 选择可联动试听目标，但不批准 MG-003、音质或发布 readiness | 已新增 |
| `apps/desktop/src/audio/preview-summary.ts` | PX-007 本地试听状态摘要：ready/attention/blocked、进度、loop、engine、下一步 action 和 MG-003 边界，不写 ProjectDocument | 已新增 |
| `tests/js/audio-preview-summary-px-007.test.mjs` | PX-007 测试：摘要状态、blocked/action、loop/engine 显示和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-007_FINDINGS.md` | PX-007 当前结论：transport 与 inspector 显示可读试听状态摘要，但不批准 MG-003、音质或发布 readiness | 已新增 |
| `apps/desktop/src/candidates/audition-compare.ts` | PX-008 候选 A/B 试听对比层：summary-only compare deck、slot selection、blocked/missing target 状态和 MG-003 边界，不写 ProjectDocument | 已新增 |
| `tests/js/candidate-audition-compare-px-008.test.mjs` | PX-008 测试：A/B slot 摘要、目标切换、missing target 保持、unsafe id fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-008_FINDINGS.md` | PX-008 当前结论：候选 A/B 槽可联动本地 transport 快速切换试听，但不批准 MG-003、音质或候选胜者 | 已新增 |
| `tests/js/procedural-preview-profiles-px-009.test.mjs` | PX-009 测试：BGM preview profile 指纹差异、profile 元数据保留、非法 profile fail-closed 和 App 接入 | 已新增 |
| `docs/product-experience/PX-009_FINDINGS.md` | PX-009 当前结论：桌面候选面板可比较 v3/v2/v1 BGM 配器预览 profile，但不批准音质或 provider green | 已新增 |
| `apps/desktop/src/candidates/audition-feedback.ts` | PX-010 候选听感反馈层：summary-only score/tag/disposition/next action，本地 UI 状态，不批准 MG-003 | 已新增 |
| `tests/js/candidate-audition-feedback-px-010.test.mjs` | PX-010 测试：听感反馈状态、非法输入 fail-closed、App/i18n/CSS 接入和无持久化边界 | 已新增 |
| `docs/product-experience/PX-010_FINDINGS.md` | PX-010 当前结论：桌面候选面板可记录 3/2/1 本地听感方向和优化/参考/淘汰处理建议，但不批准音质或候选胜者 | 已新增 |
| `tests/js/candidate-audition-feedback-triage-px-011.test.mjs` | PX-011 测试：听感反馈 triage lane、下一目标、外部候选 fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-011_FINDINGS.md` | PX-011 当前结论：桌面候选面板可按优化/暂留/参考/淘汰/未标记整理听感反馈队列，但不批准音质或候选胜者 | 已新增 |
| `tests/js/candidate-audition-feedback-remediation-px-012.test.mjs` | PX-012 测试：候选修复计划、优先级、问题/步骤派生、外部候选 fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-012_FINDINGS.md` | PX-012 当前结论：桌面候选面板可把本地听感反馈转成修复计划，但不批准音质或候选胜者 | 已新增 |
| `tests/js/candidate-audition-remediation-preview-px-013.test.mjs` | PX-013 测试：修复计划派生本地稀疏钢琴试听 target、非可行动目标 fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-013_FINDINGS.md` | PX-013 当前结论：桌面候选面板可把修复计划切换到本地修复试听 profile，但不批准音质或候选胜者 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-compare.ts` | PX-014 修复前后对比层：把原候选 target 和修复 target 派生为 before/after A/B deck，并保持 disabled/missing/blocked fail-closed | 已新增 |
| `tests/js/candidate-audition-remediation-compare-px-014.test.mjs` | PX-014 测试：原版/修复 target 配对、选择切换、disabled/missing/blocked 状态和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-014_FINDINGS.md` | PX-014 当前结论：桌面候选面板可直接做修复前后本地对比，但不批准音质或候选胜者 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-draft.ts` | PX-015 修复参数草稿层：从 remediation plan 派生层密度、起音间隔、音色柔化、节奏锚定和循环保护参数 | 已新增 |
| `tests/js/candidate-audition-remediation-draft-px-015.test.mjs` | PX-015 测试：参数草稿派生、非可行动计划 fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-015_FINDINGS.md` | PX-015 当前结论：桌面候选面板可读出本地修复参数草稿，但不应用到真实 provider 或批准音质 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-metrics.ts` | PX-016 修复指标对比层：基于原版/修复版 procedural preview buffer stats 派生峰值、RMS、峰均差、声像差和指纹变化 | 已新增 |
| `tests/js/candidate-audition-remediation-metrics-px-016.test.mjs` | PX-016 测试：真实本地 preview buffer 指标对比、disabled/missing/blocked/invalid fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-016_FINDINGS.md` | PX-016 当前结论：桌面候选面板可读出修复前后本地指标差异，但不替代 MG-003 或批准音质 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-readiness.ts` | PX-017 修复行动摘要层：汇总反馈方向、修复试听、前后对比、参数草稿、本地指标和 MG-003 边界，派生下一步动作 | 已新增 |
| `tests/js/candidate-audition-remediation-readiness-px-017.test.mjs` | PX-017 测试：ready/blocked/attention 行动摘要、fail-closed 分类和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-017_FINDINGS.md` | PX-017 当前结论：桌面候选面板可读出源码阶段修复行动清单和下一步，但不替代 MG-003 或批准音质 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-variants.ts` | PX-018 修复变体层：从 remediation plan 和 preview session 派生稀疏钢琴、拨奏节奏、柔和钟音三种本地修复变体和推荐项 | 已新增 |
| `tests/js/candidate-audition-remediation-variants-px-018.test.mjs` | PX-018 测试：变体推荐、disabled/missing/blocked fail-closed、三个本地 profile buffer 差异和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-018_FINDINGS.md` | PX-018 当前结论：桌面候选面板可在源码阶段比较多个修复变体，但不替代 MG-003 或批准音质 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-variant-scorecard.ts` | PX-019 修复变体指标排序层：从 variant deck 和 preview buffer stats 派生 signal score、rank、RMS/峰均差/声像/余量和注意项 | 已新增 |
| `tests/js/candidate-audition-remediation-variant-scorecard-px-019.test.mjs` | PX-019 测试：真实本地 preview stats 排序、missing/blocked/disabled fail-closed、attention 信号和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-019_FINDINGS.md` | PX-019 当前结论：桌面候选面板可读出修复变体指标排序，但不替代 MG-003 或最终音质判断 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-listening-session.ts` | PX-020 修复变体试听清单层：从 PX-019 scorecard 派生首听目标、排序队列、逐变体检查项和下一步动作 | 已新增 |
| `tests/js/candidate-audition-remediation-listening-session-px-020.test.mjs` | PX-020 测试：排序试听清单、attention review、missing/disabled fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-020_FINDINGS.md` | PX-020 当前结论：桌面候选面板可把变体指标排序转为本地试听清单，但不替代 MG-003 或最终胜者选择 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-listening-notes.ts` | PX-021 修复变体本地试听记录层：从 PX-020 试听清单记录 per-variant mark，并派生下一轮修复动作 | 已新增 |
| `tests/js/candidate-audition-remediation-listening-notes-px-021.test.mjs` | PX-021 测试：本地听感标记、下一步动作、invalid/unknown/unmarkable fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-021_FINDINGS.md` | PX-021 当前结论：桌面候选面板可记录本地修复变体听感标记并指导下一轮调整，但不替代 MG-003 或最终胜者选择 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-iteration.ts` | PX-022 下一轮修复调整建议层：从 PX-021 本地试听记录和 PX-015 参数草稿派生可试调步骤、基础值、目标值和增量 | 已新增 |
| `tests/js/candidate-audition-remediation-iteration-px-022.test.mjs` | PX-022 测试：试听记录转参数增量、待记录/禁用草稿 fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-022_FINDINGS.md` | PX-022 当前结论：桌面候选面板可把本地听感记录转成下一轮参数调整计划，但不应用 provider、不替代 MG-003 或最终胜者选择 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-iteration-preview.ts` | PX-023 下一轮本地预览层：从 PX-022 调整计划和 preview session 派生 tone/clarity/loop 下一轮试听 target | 已新增 |
| `tests/js/candidate-audition-remediation-iteration-preview-px-023.test.mjs` | PX-023 测试：下一轮试听 target 选择、待记录/缺目标 fail-closed、三个 iteration profile buffer 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-023_FINDINGS.md` | PX-023 当前结论：桌面候选面板可把下一轮调整计划切换成可试听本地 preview target，但不应用 provider、不替代 MG-003 或最终胜者选择 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-iteration-compare.ts` | PX-024 三段本地试听对比层：从修复计划、PX-023 预览和 preview session 派生 original/current/next slots | 已新增 |
| `tests/js/candidate-audition-remediation-iteration-compare-px-024.test.mjs` | PX-024 测试：三段试听 deck、slot selection、disabled/missing fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-024_FINDINGS.md` | PX-024 当前结论：桌面候选面板可同时对比原版、当前修复和下一轮预览，但不应用 provider、不替代 MG-003 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-iteration-review.ts` | PX-025 下一轮本地记录层：从 PX-023/PX-024 和本地 mark 派生 improved/unclear/tone/loop/worse 后续动作 | 已新增 |
| `tests/js/candidate-audition-remediation-iteration-review-px-025.test.mjs` | PX-025 测试：下一轮结果 mark、issue action 推导、不可记录 fail-closed 和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-025_FINDINGS.md` | PX-025 当前结论：桌面候选面板可记录下一轮试听结果并指导后续调整，但不持久化、不批准 MG-003 | 已新增 |
| `apps/desktop/src/candidates/audition-remediation-iteration-handoff.ts` | PX-026 下一轮交接摘要层：从 PX-025 review 和 PX-024 compare 派生 keep/revise/try-new 行动卡 | 已新增 |
| `tests/js/candidate-audition-remediation-iteration-handoff-px-026.test.mjs` | PX-026 测试：improved/issue/waiting/blocked handoff 推导和 App/i18n/CSS 接入 | 已新增 |
| `docs/product-experience/PX-026_FINDINGS.md` | PX-026 当前结论：桌面候选面板可把三段对比和下一轮记录整理成下一步交接卡，但不应用 provider、不替代 MG-003 | 已新增 |
| `tests/js/procedural-preview-quality-v4-px-027.test.mjs` | PX-027 测试：BGM v4 清晰钢琴脉冲 profile、v3 指纹差异、峰值/峰均差/RMS 稀疏度代理指标和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-027_FINDINGS.md` | PX-027 当前结论：发布线搁置后新增音频质量优先的 v4 BGM 本地试听候选，但不批准最终音质或 MG-003 | 已新增 |
| `apps/desktop/src/candidates/audition-quality-scorecard.ts` | PX-028 候选级音乐质量记分卡：用本地 preview stats、priority 和 clarity flags 排序 v4/v3/v2/v1，fail closed 且不批准 MG-003 | 已新增 |
| `tests/js/candidate-audition-quality-scorecard-px-028.test.mjs` | PX-028 测试：v4 排名第一、missing/attention fail closed、App/i18n/CSS 接入和无持久化/外部调用边界 | 已新增 |
| `docs/product-experience/PX-028_FINDINGS.md` | PX-028 当前结论：新增候选级音乐质量记分卡，辅助音频质量排序但不选择最终胜者 | 已新增 |
| `tests/js/procedural-preview-quality-v5-px-029.test.mjs` | PX-029 测试：BGM v5 柔和钢琴脉冲 profile、v4/v3 指纹差异、RMS 密度/峰均差代理指标、记分卡 v5 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-029_FINDINGS.md` | PX-029 当前结论：新增柔和音色优先的 v5 本地试听候选，保留节奏但不批准最终音质或 MG-003 | 已新增 |
| `tests/js/procedural-preview-roughness-px-030.test.mjs` | PX-030 测试：本地 preview `roughnessProxyDb`、v5 粗糙度低于 v4、质量卡显示粗糙度和无持久化/外部调用边界 | 已新增 |
| `docs/product-experience/PX-030_FINDINGS.md` | PX-030 当前结论：新增本地粗糙度代理指标，辅助区分清晰但刺耳与柔和但有节奏的候选 | 已新增 |
| `tests/js/procedural-preview-natural-palette-px-031.test.mjs` | PX-031 测试：BGM v6 自然 felt-piano profile、v6 粗糙度低于 v5、记分卡 v6 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-031_FINDINGS.md` | PX-031 当前结论：新增自然柔和乐器组合 v6 本地试听候选，但不批准最终音质或 MG-003 | 已新增 |
| `tests/js/procedural-preview-masking-px-032.test.mjs` | PX-032 测试：本地 preview `maskingProxyDb`、质量卡显示浑浊度和无持久化/外部调用边界 | 已新增 |
| `docs/product-experience/PX-032_FINDINGS.md` | PX-032 当前结论：新增低中频遮挡/浑浊代理指标，辅助识别配器低中频堆积风险 | 已新增 |
| `tests/js/procedural-preview-open-palette-px-033.test.mjs` | PX-033 测试：BGM v7 open felt-piano profile、v7 遮挡代理低于 v6、记分卡 v7 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-033_FINDINGS.md` | PX-033 当前结论：新增更开阔、低中频堆积更少的 v7 本地试听候选，但不批准最终音质或 MG-003 | 已新增 |
| `tests/js/procedural-preview-separated-palette-px-034.test.mjs` | PX-034 测试：BGM v8 separated felt-piano profile、presence 代理、低于 v7 的遮挡代理、记分卡 v8 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-034_FINDINGS.md` | PX-034 当前结论：新增分离柔和钢琴 v8 本地试听候选和 presenceProxyDb，但不批准最终音质或 MG-003 | 已新增 |
| `tests/js/procedural-preview-focused-palette-px-035.test.mjs` | PX-035 测试：BGM v9 focused felt-piano profile、transient focus 代理、高于 v8 的瞬态聚焦、记分卡 v9 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-035_FINDINGS.md` | PX-035 当前结论：新增聚焦柔和钢琴 v9 本地试听候选和 transientFocusProxyDb，但不批准最终音质或 MG-003 | 已新增 |
| `tests/js/procedural-preview-cohesive-palette-px-036.test.mjs` | PX-036 测试：BGM v10 cohesive felt-piano profile、timbre cohesion 代理、同族 felt/round-bass 配器、记分卡 v10 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-036_FINDINGS.md` | PX-036 当前结论：新增凝聚柔和钢琴 v10 本地试听候选和 timbreCohesionProxyDb，但不批准最终音质或 MG-003 | 已新增 |
| `tests/js/procedural-preview-consonant-palette-px-037.test.mjs` | PX-037 测试：BGM v11 consonant felt-piano profile、五度/八度协和音程、相对 v10 更低粗糙度/更高瞬态与音色凝聚、记分卡 v11 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-037_FINDINGS.md` | PX-037 当前结论：新增协和柔和钢琴 v11 本地试听候选，用 root+19/24/31/36 替代紧张色彩音程，但不批准最终音质或 MG-003 | 已新增 |
| `tests/js/procedural-preview-open-consonant-palette-px-038.test.mjs` | PX-038 测试：BGM v12 open consonant felt-piano profile、低中频遮挡低于 v11/v10、相对 v11 更低粗糙度/更高瞬态与音色凝聚、记分卡 v12 首选和 App/i18n 接入 | 已新增 |
| `docs/product-experience/PX-038_FINDINGS.md` | PX-038 当前结论：新增开阔协和柔和钢琴 v12 本地试听候选，用更短音符和稀疏圆润低频打开低中频空间，但不批准最终音质或 MG-003 | 已新增 |
| `docs/product-experience/PX-039_FINDINGS.md` | PX-039 当前结论：新增三种 60s 本地 longform 听审 WAV，供用户真实听音色和结构；不批准最终音质或 MG-003 | 已新增 |
| `docs/product-experience/PX-040_FINDINGS.md` | PX-040 当前结论：新增三种 24s 当前 best-effort 短时音乐 WAV，供用户真实听音色质量；不批准最终音质或 MG-003 | 已新增 |
| `docs/product-experience/PX-041_FINDINGS.md` | PX-041 当前结论：针对用户指出 PX-040 没有旋律/节奏的问题，新增三种 32s melodic groove WAV；不批准最终音质或 MG-003 | 已新增 |
| `tools/tts/build_blind_listening_pack.py` | P0-021 盲听包生成器：选取 12/8 目标候选、只合成本地存在声线、随机化、音量匹配、生成评分表和缺口 manifest | 已新增 |
| `tools/security/offline-security-fixture.mjs` | P0-022 app-level 安全夹具：CSP/local URL/capability 静态审计和 loopback Origin/token/Host 动态测试 | 已新增 |
| `tools/bundle/build-phase0-thin-slice.mjs` | P0-023 builder：planner brief、tone source、ProjectDocument、RenderPlan probe、bundle manifest/schema/report | 已新增 |
| `tools/unity/Invoke-P0-024.ps1` | P0-024 Unity batchmode 验证脚本，执行 `MusicAndSound.Editor.Phase0UnityValidation.RunP0_024` 并写证据 | 已新增 |
| `tools/unity/Invoke-P0-025.ps1` | P0-025 Unity batchmode 导入/构建/Player smoke 脚本；使用 `Start-Process -Wait` 避免 GUI 进程早退 | 已新增 |
| `tools/bench/build-p0-026-hardware-report.mjs` | P0-026 资源报告生成器：读取 P0-017/018/019/020/025 证据，轻量探测系统和 `nvidia-smi`，输出 yellow baseline | 已新增 |
| `tools/reports/build-p0-027-provider-decisions.mjs` | P0-027 综合报告生成器：生成 provider decisions、Phase 0 SBOM 和 composite report | 已新增 |
| `tools/traceability/build-p0-028-traceability.mjs` | P0-028 traceability 生成器：解析 MUST 需求、校验任务/门禁/文件引用、输出初始 JSON | 已新增 |
| `tools/reviews/build-p0-029-phase0-review.mjs` | P0-029 Go/No-Go 审查生成器：从 P0-027/P0-028 生成 ADR-001 和 review evidence | 已新增 |
| `tools/baseline/build-p0-030-internal-baseline.mjs` | P0-030 internal baseline 生成器：哈希工具链/schema/决策/工具/evidence，记录不发布和不打 tag 边界 | 已新增 |
| `tools/ci/check-monorepo-boundaries.mjs` | P1-001 monorepo boundary lint：Domain crate 不得依赖外层实现或 adapter surfaces | 已新增 |
| `schemas/unity/unity-bundle.v0.schema.json` | P0-023 最小 Unity-style bundle 合同：hash、rights、音频合同、路径边界 | 已新增 |
| `sound_unity_editor/sound/` | 用户创建的 Unity 项目 fixture，实际版本 `2022.3.62f3c1 (1623fc0bbb97)`；模板为 Universal 2D/URP 风格 | 已新增 |
| `unity/com.vendor.game-audio/` | 专有本地 UPM 包骨架，含 runtime/editor asmdef、schema probe 和 P0-024 editor 验证入口 | 已更新 |
| `licenses/runtime/P0-020_FINDINGS.md` | P0-020 ACE-Step BGM 技术候选结论与边界 | 已新增 |
| `licenses/runtime/P0-021_FINDINGS.md` | P0-021 当前结论：工具完成，实际包 zh-CN=1/en-US=1，缺 11/7 个本地 voice tensor，MG-003 仍 blocked | 已新增 |
| `licenses/runtime/P0-022_FINDINGS.md` | P0-022 当前结论：app-level 安全夹具通过；源码阶段不要求 OS 防火墙阻断，发布级 MG-004 未来再启用 | 已新增 |
| `licenses/runtime/P0-023_FINDINGS.md` | P0-023 当前结论：Brief→Render→Bundle schema 薄切片通过，真实 Unity 仍待 P0-024/P0-025 | 已新增 |
| `licenses/runtime/P0-024_FINDINGS.md` | P0-024 当前结论：本机 Unity `2022.3.62f3c1` + 本地 UPM 骨架 + Unity C# schema 编译验证通过；P0-025 仍待 | 已新增 |
| `licenses/runtime/P0-025_FINDINGS.md` | P0-025 当前结论：P0-023 bundle 真实导入 Unity、ForceUpdate、重复导入 GUID 稳定、Windows Player smoke 通过 | 已新增 |
| `licenses/runtime/P0-026_FINDINGS.md` | P0-026 当前结论：资源报告可复现但为 yellow，不批准 provider；8GB VRAM 余量窄、TTS/SFX 性能缺口、OOM/取消恢复 pending | 已新增 |
| `licenses/runtime/P0-027_FINDINGS.md` | P0-027 当前结论：provider registry release-green No-Go；2 approved-for-Phase0、5 blocked、1 rejected，release-ready provider count 为 0 | 已新增 |
| `licenses/runtime/provider-decisions.p0-027.json` | P0-027 机器可读 provider decisions：approved/rejected/blocked、理由、替代、证据与后续任务 | 已新增 |
| `licenses/runtime/phase0-sbom.p0-027.json` | P0-027 Phase 0 SBOM snapshot：组件、许可、状态、发行范围和阻断/拒绝清单 | 已新增 |
| `licenses/runtime/P0-028_FINDINGS.md` | P0-028 当前结论：50 个 MUST traceability 初版校验通过，保留 covered/partial/blocked/future 状态 | 已新增 |
| `traceability/phase0-traceability.v1.json` | P0-028 机器可读 MUST traceability：设计、任务、测试、门禁、证据、状态、缺口 | 已新增 |
| `licenses/runtime/P0-029_FINDINGS.md` | P0-029 当前结论：Phase 0 技术 No-Go for release green；继续内部工程，不改变范围，不授予人工批准 | 已新增 |
| `docs/adr/ADR-001-phase0-technical-no-go.md` | P0-029 ADR：Phase 0 release-green No-Go，P0-030/Phase 1 可继续，scope change 需另行用户批准 ADR | 已新增 |
| `docs/adr/ADR-004-source-development-network-scope.md` | 源码开发阶段网络范围 ADR：OS firewall non-loopback deny deferred，应用运行时仍离线不主动联网，开发下载另算 | 已新增 |
| `licenses/runtime/P0-030_FINDINGS.md` | P0-030 当前结论：internal baseline 已固化，release=false，tag deferred dirty worktree | 已新增 |
| `baselines/phase0-internal-baseline.p0-030.json` | P0-030 内部基线 manifest：71 个 hash、provider summary、known limitations、Phase 1 输入边界 | 已新增 |
| `docs/phase1/P1-001_FINDINGS.md` | P1-001 当前结论：初始 monorepo dependency boundary lint 通过并进入 npm test | 已新增 |
| `docs/phase1/P1-002_FINDINGS.md` | P1-002 当前结论：桌面 i18n registry、中文默认 catalog、缺键/参数错误和伪本地化测试通过 | 已新增 |
| `apps/desktop/src/i18n/index.ts` | P1-002 i18n registry：`zh-CN` 默认、稳定错误码、参数校验、`qps-PLOC` 伪本地化、不写 ProjectDocument | 已更新 |
| `apps/desktop/src/i18n/zh-CN.json` | P1-002 中文消息 catalog，包含参数化 `project.revision.loaded` | 已更新 |
| `tests/js/i18n-registry-p1-002.test.mjs` | P1-002 registry 测试：真实 TS 源码转译执行、缺键/参数错/伪本地化/ProjectDocument 边界 | 已新增 |
| `docs/phase1/P1-003_FINDINGS.md` | P1-003 当前结论：ThemePack schema、dark-neutral、invalid fallback 与裸颜色扫描通过 | 已新增 |
| `schemas/ui/themepack.v1.schema.json` | P1-003 ThemePack v1 JSON Schema：必需语义 token、版本、主题元数据和未知可选 token 约束 | 已新增 |
| `apps/desktop/src/theme/index.ts` | P1-003 ThemePack runtime：校验、稳定错误码、CSS 变量应用、invalid custom fallback、不写 ProjectDocument | 已更新 |
| `apps/desktop/src/theme/dark-neutral.json` | P1-003 内置 versioned `dark-neutral` ThemePack | 已更新 |
| `tests/js/theme-pack-p1-003.test.mjs` | P1-003 测试：schema、缺 token、错误类型、未来 major、fallback、rollback safety、裸颜色扫描 | 已新增 |
| `docs/phase1/P1-004_FINDINGS.md` | P1-004 当前结论：工作台 shell、pane、路由、任务/错误抽屉和键盘 smoke 通过 | 已新增 |
| `apps/desktop/src/App.tsx` | P1-004 workbench shell：本地 route/drawer state、resource/editor/inspector panes、task/error drawers、键盘 smoke | 已更新 |
| `apps/desktop/src/styles.css` | P1-004 工作台布局样式：1280x720 baseline、200% DPI/低高度紧凑规则、无裸颜色 | 已更新 |
| `apps/desktop/src-tauri/tauri.conf.json` | P1-004/P5-006 Tauri 配置：默认窗口高度 720；CSP/local runtime URL/devtools/WebView 配置纳入 P5-006 审计 | 已更新 |
| `apps/desktop/src-tauri/capabilities/default.json` | P5-006 Tauri capability：main window 现为 zero-permission capability，禁止当前 UI 获得 `core:default` IPC 命令集 | 已更新 |
| `apps/desktop/src-tauri/gen/schemas/capabilities.json` | P5-006 生成 capability 快照：与 zero-permission source capability 对齐 | 已更新 |
| `tests/js/workbench-shell-p1-004.test.mjs` | P1-004 测试：pane/drawer/route、本地 state、键盘 smoke、message key、1280x720/200%DPI 布局约束 | 已新增 |
| `docs/phase1/P1-005_FINDINGS.md` | P1-005 当前结论：Domain IDs、FrameRange、Asset/Clip/Track 值对象与不变量测试通过 | 已新增 |
| `crates/domain/src/error.rs` | P1-005 DomainError：ID/frame/source/channel/gain/pan/track/duplicate clip invariant errors | 已新增 |
| `crates/domain/src/ids.rs` | P1-005 ProjectDocument-compatible UUID ID wrappers | 已新增 |
| `crates/domain/src/time.rs` | P1-005 48k integer frame time：safe `FramePosition`、`FrameCount`、half-open `FrameRange` | 已新增 |
| `crates/domain/src/audio.rs` | P1-005/P1-006 `Asset`、`Clip`、`Track`、kind/channel/fade 值对象与 bounds/gain/pan/duplicate/split invariants | 已新增 |
| `crates/domain/src/lib.rs` | P1-005 Domain crate module exports | 已更新 |
| `docs/phase1/P1-006_FINDINGS.md` | P1-006 当前结论：edit command、inverse/memento、undo round-trip 和单命令单 revision 通过 | 已新增 |
| `crates/application/src/edit.rs` | P1-006/P1-007 in-memory edit session、typed command、undo inverse/memento、read model、stable stale revision error | 已新增 |
| `crates/application/src/lib.rs` | P1-006/P1-007 application edit/read API exports | 已更新 |
| `docs/phase1/P1-007_FINDINGS.md` | P1-007 当前结论：read model projection、stable stale revision error 和 no-write safety 通过 | 已新增 |
| `docs/phase1/P1-008_FINDINGS.md` | P1-008 当前结论：ProjectDocument codec、canonical JSON、future-major read-only 和 failed staging preserve 通过 | 已新增 |
| `tools/project-document/project-document-codec.mjs` | P1-008 ProjectDocument codec：复用 v1 schema validator、canonical key order、parse future major read-only、serialize/stageWrite | 已新增 |
| `tests/js/project-document-codec-p1-008.test.mjs` | P1-008 测试：canonical JSON、不变输入、future major read-only、serialize 拒绝、失败保留旧文本、无文件写职责 | 已新增 |
| `docs/phase1/P1-009_FINDINGS.md` | P1-009 当前结论：ProjectDocument store、atomic save、backup rotation、recovery candidates 和故障回滚通过 | 已新增 |
| `tools/project-document/project-document-store.mjs` | P1-009 ProjectDocument 文件仓储：same-directory staging、backup、atomic replace、verify、rotation、recovery scan | 已新增 |
| `tests/js/project-document-store-p1-009.test.mjs` | P1-009 测试：保存/备份/轮换、disk-full、kill-before-commit、file-lock、verify failure rollback | 已新增 |
| `docs/phase1/P1-010_FINDINGS.md` | P1-010 当前结论：SQLite 派生库 migration、WAL/FK/busy timeout、Unit of Work 和损坏/删除重建通过 | 已新增 |
| `tools/project-document/project-derived-db.mjs` | P1-010/P1-011 Node 内置 SQLite 派生库：migration、UoW、asset/job/cache/export 表、ProjectDocument/manifest rebuild、search helpers | 已新增 |
| `tests/js/project-derived-db-p1-010.test.mjs` | P1-010 测试：migration 幂等、ProjectDocument 重建 asset_search、UoW commit/rollback、删除/损坏重建、未来版本 fail-closed | 已新增 |
| `docs/phase1/P1-011_FINDINGS.md` | P1-011 当前结论：asset/job/search 派生索引重建、manifest 恢复搜索、job history 状态、DB 不回写 ProjectDocument 通过 | 已新增 |
| `tests/js/project-derived-index-p1-011.test.mjs` | P1-011 测试：删除 DB 后从 ProjectDocument/manifest 恢复搜索，job manifest 恢复历史，无 manifest 标记不可恢复，invalid rebuild rollback | 已新增 |
| `docs/phase1/P1-012_FINDINGS.md` | P1-012 当前结论：BlobStore SHA-256 内容寻址、去重、rights 保留、引用保护和延迟垃圾区通过 | 已新增 |
| `tools/project-document/blob-store.mjs` | P1-012 BlobStore：`blob-index.v1.json`、content-addressed blob files、references、rights_record_ids、trash/recover/cleanup | 已新增 |
| `tests/js/blob-store-p1-012.test.mjs` | P1-012 测试：同内容去重且 rights 不丢、引用资产不删、垃圾区可恢复、延迟清理、protected hash 保留 | 已新增 |
| `docs/phase1/P1-013_FINDINGS.md` | P1-013 当前结论：safe import、allowed root、WAV probe、workcopy、BlobStore 注册和原文件只读通过 | 已新增 |
| `tools/project-document/safe-audio-import.mjs` | P1-013/P5-005 安全导入：源路径 canonicalize/allowed-root guard、symlink/non-file 阻断、WAV 探测、项目内 source workcopy；P5-005 增加 byte/frame resource budget | 已新增 |
| `tests/js/safe-audio-import-p1-013.test.mjs` | P1-013 测试：中文/空格/长路径/traversal/坏音频/非 48k/原文件只读 | 已新增 |
| `docs/phase1/P1-014_FINDINGS.md` | P1-014 当前结论：streaming peaks、versioned cache、30min chunked、删除缓存重建通过 | 已新增 |
| `tools/project-document/peak-cache.mjs` | P1-014 peak cache：小头部 WAV probe、chunked PCM/float peaks、多级 min/max、版本化 cache key、原子写入 | 已新增 |
| `tests/js/peak-cache-p1-014.test.mjs` | P1-014 测试：多级 peaks、30 分钟稀疏素材不全解码、精准失效、删除重建、项目路径边界 | 已新增 |
| `docs/phase1/P1-015_FINDINGS.md` | P1-015 当前结论：Web Audio transport clock、seek/loop/10min drift、worklet fallback 通过 | 已新增 |
| `apps/desktop/src/audio/transport.ts` | P1-015 transport：48k 整数 frame clock、play/pause/stop/seek/loop/rate/timecode、AudioContext clock adapter | 已新增 |
| `tests/js/audio-transport-p1-015.test.mjs` | P1-015 测试：seek/loop、10min drift <= 1 frame、meter worklet 失败 fallback、无持久写入/React timer | 已新增 |
| `docs/phase1/P1-016_FINDINGS.md` | P1-016 当前结论：虚拟化 timeline/waveform viewport、10k clips、长 BGM peak 降级通过 | 已新增 |
| `apps/desktop/src/timeline/viewport.ts` | P1-016 viewport：bucketed timeline index、visible clip query、waveform peak level/window planner、render budget degradation | 已新增 |
| `tests/js/timeline-viewport-p1-016.test.mjs` | P1-016 测试：10k clips 窄视口、30min BGM peak 层级选择、降级不改 canonical 数据、App 接入 | 已新增 |
| `docs/phase1/P1-017_FINDINGS.md` | P1-017 当前结论：preview ghost→commit bridge、sample-frame 精确 MoveClip DTO、stale rollback 通过 | 已新增 |
| `apps/desktop/src/timeline/ghost-commit.ts` | P1-017 ghost bridge：begin/update/commit/cancel/resolve、integer frame rounding、conflict rollback | 已新增 |
| `tests/js/preview-ghost-p1-017.test.mjs` | P1-017 测试：release sample 精确、stale rollback、cancel 丢弃临时状态、无持久写入 | 已新增 |
| `docs/phase1/P1-018_FINDINGS.md` | P1-018 当前结论：selection/move/trim/split/undo/failure rollback UI 状态层通过 | 已新增 |
| `apps/desktop/src/timeline/interactions.ts` | P1-018 interactions：selection、move release、trim/split DTO、undo envelope、command failure rollback | 已新增 |
| `tests/js/timeline-interactions-p1-018.test.mjs` | P1-018 测试：mouse-style move release、keyboard undo、trim/split DTO、失败回滚、App selection entry | 已新增 |
| `docs/phase1/P1-019_FINDINGS.md` | P1-019 当前结论：clip parameter controls、canonical gain/fade、preview-only pan/mute/solo/loop/crossfade 通过 | 已新增 |
| `apps/desktop/src/timeline/clip-parameters.ts` | P1-019 参数层：gain/pan/fade/crossfade/loop 校验、SetGain/SetFade DTO、preview-only patch | 已新增 |
| `tests/js/clip-parameters-p1-019.test.mjs` | P1-019 测试：Domain canonical 参数范围、gain/fade DTO、preview-only 标记、Inspector controls | 已新增 |
| `docs/phase1/P1-020_FINDINGS.md` | P1-020 当前结论：RenderPlan builder、target 裁剪、节点 cache key、tool/builder fingerprint 和旧 JSON 兼容通过 | 已新增 |
| `crates/infrastructure/src/audio_render.rs` | P0-009/P1-020 RenderPlan、FFmpeg argv 编译、builder、target/timeline 字段和 render-node cache key | 已更新 |
| `docs/phase1/P1-021_FINDINGS.md` | P1-021 当前结论：FFmpeg runner、staging、取消、两遍 loudnorm、ffprobe 校验和 hash 后提升通过 | 已新增 |
| `crates/infrastructure/src/audio_render_runner.rs` | P1-021 FFmpeg runner：进程执行、staging、取消、loudness、ffprobe、promote 和测试 fake executor | 已新增 |
| `crates/render-probe/src/main.rs` | P0-009/P1-021 RenderPlan golden probe；现在通过 infrastructure runner 执行真实 FFmpeg/ffprobe | 已更新 |
| `docs/phase1/P1-022_FINDINGS.md` | P1-022 当前结论：ExportProfile schema、内置 SFX/BGM/Dialogue profile、非法 target 和 rerender/reexport 判定通过 | 已新增 |
| `schemas/export/export-profile.v1.schema.json` | P1-022 ExportProfile v1 schema：target/audio/loudness/unity_import/render_invalidation 合同 | 已新增 |
| `tools/export/export-profile.mjs` | P1-022 ExportProfile helper：内置 profile、fingerprint、compareExportProfiles、无持久化写入 | 已新增 |
| `tests/js/export-profile-p1-022.test.mjs` | P1-022 测试：schema/version/非法 target/fingerprint/rerender/reexport/无写入边界 | 已新增 |
| `docs/phase1/P1-023_FINDINGS.md` | P1-023 当前结论：Unity Bundle v1 manifest builder、diff、hash/path/audio/rights 校验通过 | 已新增 |
| `schemas/unity/unity-bundle.v1.schema.json` | P1-023 Unity Bundle v1 schema：project/profile/diff/rights/files/audio contract | 已新增 |
| `tools/export/unity-bundle-builder.mjs` | P1-023 纯 manifest builder：校验 ProjectDocument rendered asset、ExportProfile、rights、diff，不写 Unity 项目 | 已新增 |
| `tests/js/unity-bundle-builder-p1-023.test.mjs` | P1-023 测试：schema/hash/path/rights/diff/profile_changed/no Unity writes | 已新增 |
| `licenses/runtime/acestep-p0-020-runtime.v1.json` | ACE-Step P0-020 runtime/model/license/performance 记录 | 已新增 |
| `release/rc/rc-contract-freeze.p5-001.json` | P5-001 RC schema/protocol/compatibility freeze manifest：42 schema、27 fixtures、5 generated consumers、Unity target 和 reset/ADR rule | 已新增 |
| `tools/release/build-p5-001-rc-contract-freeze.mjs` | P5-001 生成器：离线读取 schema/fixture/generated consumer/compatibility evidence，输出 freeze manifest 和 evidence | 已新增 |
| `tests/js/rc-contract-freeze-p5-001.test.mjs` | P5-001 测试：冻结产物、generated consumer hash、fixture version、Unity 兼容矩阵和 release boundary | 已新增 |
| `docs/phase5/P5-001_FINDINGS.md` | P5-001 当前结论：冻结通过，非 public release，后续 contract 变更需 RC reset + ADR | 已新增 |
| `licenses/runtime/phase5-dependency-sbom.p5-002.json` | P5-002 release-source dependency/secret/binary/SBOM scan：541 components、secret=0、unapproved binary=0、unknown/unapproved/GPL blockers=0 | 已新增 |
| `tools/release/build-p5-002-release-compliance-scan.mjs` | P5-002 生成器：离线扫描 package-lock、locked/offline cargo metadata、pyproject、secret pattern 和二进制 payload | 已新增 |
| `tests/js/release-compliance-p5-002.test.mjs` | P5-002 测试：SBOM/evidence 输出、零 blocker、离线 cargo metadata 边界和 release boundary | 已新增 |
| `docs/phase5/P5-002_FINDINGS.md` | P5-002 当前结论：release-source 合规扫描通过，非 public release，P5-003/P5-004 仍需继续 | 已新增 |
| `.project-evidence/tests/P5-002/release-compliance-scan.json` | P5-002 本地 JSON 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-002/P5-002_RELEASE_COMPLIANCE_SCAN.md` | P5-002 本地 Markdown 报告；目录被 `.gitignore` 忽略 | 已生成 |
| `licenses/runtime/phase5-ffmpeg-sbom.p5-003.json` | P5-003 FFmpeg review/SBOM：archive/exe hash、config flags、runtime DLLs、LGPL notice/source material 和 ffplay exclusion | 已新增 |
| `tools/release/build-p5-003-ffmpeg-release-review.mjs` | P5-003 生成器：运行本地 `ffmpeg -version`/`ffprobe -version`，核对 lock/hash/config/license/replacement material | 已新增 |
| `tests/js/ffmpeg-release-review-p5-003.test.mjs` | P5-003 测试：实际 binary hash、shared LGPL config、GPL/nonfree absence、notice/source material 和 release boundary | 已新增 |
| `docs/phase5/P5-003_FINDINGS.md` | P5-003 当前结论：FFmpeg release review 通过，非 public release，P5-019/P5-020 仍需最终 notices/SBOM/legal approval | 已新增 |
| `licenses/third-party/ffmpeg/THIRD_PARTY_NOTICES.p5-003.md` | P5-003 FFmpeg notice material 草案；需 MG-005 再审 | 已新增 |
| `licenses/third-party/ffmpeg/SOURCE-OFFER.p5-003.md` | P5-003 FFmpeg source/replacement material 草案；需 MG-005 再审 | 已新增 |
| `.project-evidence/tests/P5-003/ffmpeg-release-review.json` | P5-003 本地 JSON 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-003/P5-003_FFMPEG_RELEASE_REVIEW.md` | P5-003 本地 Markdown 报告；目录被 `.gitignore` 忽略 | 已生成 |
| `licenses/runtime/phase5-rights-closure.p5-004.json` | P5-004 rights closure review/SBOM：当前 release ModelPack、voice preset、user media、Unity bundle audio asset 均为 0，fixture 不算 release registry，MG-005 仍需人工批准 | 已新增 |
| `tools/release/build-p5-004-rights-closure.mjs` | P5-004 生成器：读取 P5-002/P5-003/Phase4/provider/license/voice/Unity rights evidence，扫描 release payload，生成 rights closure review | 已新增 |
| `tests/js/rights-closure-p5-004.test.mjs` | P5-004 测试：验证空 release asset inventory、provider scope、voice fixture exclusion、Unity rights gate、MG-005 manual boundary | 已新增 |
| `docs/phase5/P5-004_FINDINGS.md` | P5-004 当前结论：rights closure 通过但非 public release；未来加入 ModelPack/voice/user media 后必须重跑并形成批准快照 | 已新增 |
| `.project-evidence/tests/P5-004/rights-closure-review.json` | P5-004 本地 JSON 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-004/P5-004_RIGHTS_CLOSURE_REVIEW.md` | P5-004 本地 Markdown 报告；目录被 `.gitignore` 忽略 | 已生成 |
| `release/fuzz/phase5-fuzz-hardening.p5-005.json` | P5-005 fuzz hardening review：路径/schema/媒体 runtime fuzz 和 ModelPack archive guard 合同，18/18 controlled cases，`public_release_ready=false` | 已新增 |
| `tools/release/build-p5-005-fuzz-hardening.mjs` | P5-005 生成器：本地临时 fuzz corpus、safe import/dialogue oversized media budget checks、Unity/ProjectDocument schema checks、ModelPack archive guard hash review | 已新增 |
| `tools/dialogue/dialogue-postprocess-batch.mjs` | P3-013/P5-005 对白后处理：本地 48 kHz mono WAV trim/loudness/staging promote；P5-005 增加输入 byte/frame resource budget，超大源在 decode 前拒绝 | 已更新 |
| `tests/js/fuzz-hardening-p5-005.test.mjs` | P5-005 测试：验证证据输出、当前 corpus、path/schema/media/archive suite、resource bomb cases 和 release boundary | 已新增 |
| `docs/phase5/P5-005_FINDINGS.md` | P5-005 当前结论：路径/归档/schema/媒体 fuzz 扩展通过，corpus 可回退，不降低安全规则 | 已新增 |
| `.project-evidence/tests/P5-005/fuzz-hardening-review.json` | P5-005 本地 JSON 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-005/P5-005_FUZZ_HARDENING_REVIEW.md` | P5-005 本地 Markdown 报告；目录被 `.gitignore` 忽略 | 已生成 |
| `release/security/phase5-tauri-security-audit.p5-006.json` | P5-006 Tauri security audit：CSP、runtime URL、WebView devtools、capability、IPC、依赖插件审计均通过，`public_release_ready=false` | 已新增 |
| `tools/release/build-p5-006-tauri-security-audit.mjs` | P5-006 生成器：读取 Tauri config/capability/generated ACL/Rust/frontend/dependency lock，输出安全审计和 evidence | 已新增 |
| `tests/js/tauri-security-p5-006.test.mjs` | P5-006 测试：锁定无 remote/devtools、zero capability、无 Tauri API/invoke、无 forbidden plugin 和 release boundary | 已新增 |
| `docs/phase5/P5-006_FINDINGS.md` | P5-006 当前结论：Tauri CSP/capability/IPC 安全审计通过；发布级 OS firewall 留给 P5-009/MG-004 | 已新增 |
| `.project-evidence/tests/P5-006/tauri-security-audit.json` | P5-006 本地 JSON 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-006/P5-006_TAURI_SECURITY_AUDIT.md` | P5-006 本地 Markdown 报告；目录被 `.gitignore` 忽略 | 已生成 |
| `release/security/phase5-worker-redteam.p5-007.json` | P5-007 worker red-team audit：Job Object、worker protocol、ModelPack 恶意包和 12/12 red-team scenarios 均通过，`public_release_ready=false` | 已新增 |
| `tools/release/build-p5-007-worker-redteam.mjs` | P5-007 生成器：读取 P0 worker/JobObject/ModelPack evidence、P5-006 审计和相关源码，输出 red-team review/evidence/report | 已新增 |
| `tests/js/worker-redteam-p5-007.test.mjs` | P5-007 测试：锁定 Job Object 孙进程/listener 清理、worker protocol、ModelPack link/traversal/signature/install-script 阻断和 release boundary | 已新增 |
| `docs/phase5/P5-007_FINDINGS.md` | P5-007 当前结论：worker Job Object、权限与恶意 pack 红队测试通过；发布级 OS firewall/AppContainer 留给 MG-004/P5-009 | 已新增 |
| `workers/shared/job_tree_helper.py` | P5-007 Job Object helper：打开 loopback listener 并生成长寿命孙进程，供 Job Object cleanup probe 验证 | 已更新 |
| `crates/job-object-probe/src/main.rs` | P5-007 Job Object probe：读取 helper parent/child/listener port 并输出 cleanup evidence | 已更新 |
| `tools/workers/Test-JobObject.ps1` | P5-007 Job Object 审计脚本：验证 parent/child PIDs 和 loopback listener 在 Job Object close 后均被清理 | 已更新 |
| `tools/modelpacks/modelpack-registry.mjs` | P5-007 目录型 ModelPack installer：使用 `lstat()` 拒绝 symlink entries，避免复制 pack root 外部目标 | 已更新 |
| `tests/js/modelpack-registry-p2-004.test.mjs` | P5-007/P2-004 回归测试：目录型 ModelPack symlink guard 静态检查；当前 Windows 无 symlink 权限时行为测试可 skip | 已更新 |
| `.project-evidence/tests/P5-007/worker-redteam.json` | P5-007 本地 JSON 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-007/P5-007_WORKER_REDTEAM.md` | P5-007 本地 Markdown 报告；目录被 `.gitignore` 忽略 | 已生成 |
| `release/fault/phase5-fault-injection-matrix.p5-008.json` | P5-008 fault injection matrix：power-loss/DB/disk-full/worker/Unity 14/14 cases passed，最后成功 revision/output 和非工具资产完整 | 已新增 |
| `tools/release/build-p5-008-fault-injection-matrix.mjs` | P5-008 生成器：运行 P1 ProjectDocument/DB recovery、P2 generation failure、P3 dialogue failure，并读取 P4 Unity transaction/EditMode evidence | 已新增 |
| `tests/js/fault-injection-p5-008.test.mjs` | P5-008 测试：锁定矩阵覆盖、最后成功 revision/output、零正式半成品、Unity 非工具资产保护和 release boundary | 已新增 |
| `docs/phase5/P5-008_FINDINGS.md` | P5-008 当前结论：故障注入矩阵通过但不是真实断电测试，不批准 OS firewall、签名、法律/商业或公开发布 | 已新增 |
| `.project-evidence/tests/P5-008/fault-injection-matrix.json` | P5-008 本地 JSON 证据；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-008/P5-008_FAULT_INJECTION_MATRIX.md` | P5-008 本地 Markdown 报告；目录被 `.gitignore` 忽略 | 已生成 |
| `.project-evidence/tests/P5-008/runtime/` | P5-008 本地运行证据：P1 recovery、P2 failure injection、P3 dialogue failure injection runtime reports | 已生成 |
| `release/security/phase5-network-deny.p5-009.json` | P5-009 network deny review：当前 `p5_009_os_firewall_deferred_source_development_internal_not_public_release`，源码阶段无需用户防火墙操作 | 已新增 |
| `tools/release/build-p5-009-network-deny-review.mjs` | P5-009 生成器：源码阶段读取 ADR-004 deferred；发布级仍校验 main/child DNS/TCP/UDP non-loopback blocked、loopback passed、firewall rule export hash | 已新增 |
| `tools/security/Test-MG004-NetworkDeny.ps1` | MG-004 手工证据采集脚本：不创建防火墙规则；管理员应用规则后采集 main/child canary 与 loopback evidence，child 通过真实 `-ChildProbe` PowerShell 进程运行 | 已新增 |
| `tests/js/network-deny-p5-009.test.mjs` | P5-009 测试：源码阶段缺 MG-004 证据时 deferred、无 ADR 时 blocked、合成管理员证据通过、partial evidence 拒绝、CI 不触网不改 firewall | 已新增 |
| `docs/phase5/P5-009_FINDINGS.md` | P5-009 当前结论：源码开发阶段 deferred，`user_firewall_action_required_now=false`；公开发布前再启用 MG-004 | 已新增 |
| `.project-evidence/tests/P5-009/network-deny-review.json` | P5-009 本地 JSON checkpoint 证据；当前 source-development deferred | 已生成 |
| `.project-evidence/tests/P5-009/P5-009_NETWORK_DENY_REVIEW.md` | P5-009 本地 Markdown checkpoint 报告；当前 source-development deferred | 已生成 |
| `release/performance/phase5-performance-regression.p5-010.json` | P5-010 performance regression review：按 ADR-005 源码阶段 deferred；startup/10k/30min/BGM/Unity 工程预算通过，发布级 TTS/SFX/推荐硬件实测留给 RC | 已更新 |
| `tools/e2e/phase2-performance-gate.mjs` | P2-023/P5-010 性能门禁：复跑 peak-cache reuse 前清理自身 runtime 子目录，避免旧 cache 污染 cold-cache 断言 | 已更新 |
| `tools/release/build-p5-010-performance-regression.mjs` | P5-010 生成器：读取 ADR-005，源码阶段可 deferred release-grade TTS/SFX/推荐硬件实测；仍阻断 startup/Phase2/Unity 工程回归 | 已更新 |
| `tests/js/performance-regression-p5-010.test.mjs` | P5-010 测试：当前证据 source-development deferred、缺 ADR 时 blocked、合成 release measurements 路径、startup regression 和 release boundary | 已更新 |
| `docs/phase5/P5-010_FINDINGS.md` | P5-010 当前结论：源码开发阶段无需用户 benchmark；公开发布/RC 前仍需 release-grade 性能证据 | 已更新 |
| `.project-evidence/tests/P5-010/performance-regression.json` | P5-010 本地 JSON checkpoint 证据；当前 source-development performance deferred | 已生成 |
| `.project-evidence/tests/P5-010/P5-010_PERFORMANCE_REGRESSION.md` | P5-010 本地 Markdown checkpoint 报告；当前 source-development performance deferred | 已生成 |
| `.project-evidence/tests/P5-010/runtime/` | P5-010 runtime evidence：P2-023 performance gate rerun report | 已生成 |
| `docs/adr/ADR-005-p5-010-performance-scope.md` | P5-010 源码开发阶段性能范围 ADR：release-grade TTS/SFX 和推荐硬件直接实测 deferred | 已新增 |
| `docs/adr/ADR-006-source-development-soak-scope.md` | P5-011 源码开发阶段 soak 范围 ADR：72h soak deferred，使用本地工程 soak readiness checkpoint | 已新增 |
| `docs/adr/ADR-007-source-development-installer-scope.md` | P5-013 源码开发阶段 installer 范围 ADR：实际 installer/clean VM evidence deferred，先固化数据隔离 profile | 已新增 |
| `docs/adr/ADR-008-source-development-rollback-scope.md` | P5-016 源码开发阶段 rollback 范围 ADR：真实 release package rollback/release-evidence rollback deferred，先固化三类 rollback readiness profile | 已新增 |
| `docs/adr/ADR-009-source-development-reproducible-build-scope.md` | P5-017 源码开发阶段 reproducible build 范围 ADR：真实 unsigned RC 双构建/签名 deferred，先固化输入与差异归因 profile | 已新增 |
| `docs/adr/ADR-010-source-development-clean-machine-smoke-scope.md` | P5-018 源码开发阶段 clean-machine smoke 范围 ADR：真实 clean Windows release smoke 与 MG-004 deferred，先固化离线 smoke readiness profile | 已新增 |
| `release/performance/phase5-soak-readiness.p5-011.json` | P5-011 soak readiness review：任务恢复、缓存、Unity runtime engineering soak 通过；72h soak source-development deferred | 已新增 |
| `tools/release/build-p5-011-soak-readiness.mjs` | P5-011 生成器：读取 P5-010/P5-008/P2-023/P4-024/ADR-006，本地汇总 soak readiness，不运行 Unity/模型/网络 | 已新增 |
| `tests/js/soak-readiness-p5-011.test.mjs` | P5-011 测试：source-development deferred、缺 ADR blocked、Unity soak regression blocked、release boundary/offline source | 已新增 |
| `docs/phase5/P5-011_FINDINGS.md` | P5-011 当前结论：源码开发阶段无需用户 72h soak；公开发布/RC 前再计时重跑 | 已新增 |
| `.project-evidence/tests/P5-011/soak-readiness.json` | P5-011 本地 JSON checkpoint 证据；当前 source-development 72h soak deferred | 已生成 |
| `.project-evidence/tests/P5-011/P5-011_SOAK_READINESS.md` | P5-011 本地 Markdown checkpoint 报告；当前 source-development 72h soak deferred | 已生成 |
| `release/runtime/phase5-offline-runtime-profile.p5-012.json` | P5-012 offline runtime profile：desktop external runtime URL=0、FFmpeg runtime binaries=9、packaged ModelPack=0、restricted pack included=false | 已新增 |
| `tools/release/build-p5-012-offline-runtime-profile.mjs` | P5-012 生成器：读取 P5-003/P5-004/P5-006/P5-007/P5-011/UPM/Tauri config，生成源码阶段离线 runtime 和空 ModelPack 分发 profile | 已新增 |
| `tests/js/offline-runtime-profile-p5-012.test.mjs` | P5-012 测试：当前 profile、ModelPack 误入包阻断、FFmpeg runtime 回归阻断、release boundary/offline source | 已新增 |
| `docs/phase5/P5-012_FINDINGS.md` | P5-012 当前结论：源码开发阶段离线 runtime 与空 ModelPack 分发 profile 已完成，可继续 P5-013 | 已新增 |
| `.project-evidence/tests/P5-012/offline-runtime-profile.json` | P5-012 本地 JSON checkpoint 证据；当前 internal not public release | 已生成 |
| `.project-evidence/tests/P5-012/P5-012_OFFLINE_RUNTIME_PROFILE.md` | P5-012 本地 Markdown checkpoint 报告；当前 internal not public release | 已生成 |
| `release/install/phase5-installer-data-isolation.p5-013.json` | P5-013 installer/data isolation profile：程序文件、设置、日志、缓存、ModelPack、用户项目目录隔离；actual installer/clean VM deferred | 已新增 |
| `tools/release/build-p5-013-installer-data-isolation.mjs` | P5-013 生成器：读取 P5-012/P5-006/Tauri/package/release policy/ADR-007，生成源码阶段安装器数据隔离 profile | 已新增 |
| `tests/js/installer-data-isolation-p5-013.test.mjs` | P5-013 测试：source-development profile、缺 ADR blocked、Program Files mutable/cache regression blocked、P5-012 dependency blocked、release boundary | 已新增 |
| `docs/phase5/P5-013_FINDINGS.md` | P5-013 当前结论：源码开发阶段 installer/data isolation profile 已完成，可继续 P5-014；正式 installer 留给 RC | 已新增 |
| `.project-evidence/tests/P5-013/installer-data-isolation.json` | P5-013 本地 JSON checkpoint 证据；当前 source-development internal not public release | 已生成 |
| `.project-evidence/tests/P5-013/P5-013_INSTALLER_DATA_ISOLATION.md` | P5-013 本地 Markdown checkpoint 报告；当前 source-development internal not public release | 已生成 |
| `release/install/phase5-install-uninstall-policy.p5-014.json` | P5-014 install/uninstall policy profile：默认仅删应用文件，项目永远保留，用户/共享 ModelPack 默认保留，缓存删除需显式选项；actual install/uninstall/VM rollback deferred | 已新增 |
| `tools/release/build-p5-014-install-uninstall-policy.mjs` | P5-014 生成器：读取 P5-013/release policy/ADR-007，生成源码阶段安装/卸载策略 profile，不运行 installer/VM/网络 | 已新增 |
| `tests/js/install-uninstall-policy-p5-014.test.mjs` | P5-014 测试：source-development profile、P5-013 dependency blocked、项目扫描/误删 blocked、ModelPack/缓存误删 blocked、release boundary | 已新增 |
| `docs/phase5/P5-014_FINDINGS.md` | P5-014 当前结论：源码开发阶段 install/uninstall policy profile 已完成，可继续 P5-015；真实 install/uninstall/VM rollback 留给 RC | 已新增 |
| `.project-evidence/tests/P5-014/install-uninstall-policy.json` | P5-014 本地 JSON checkpoint 证据；当前 source-development internal not public release | 已生成 |
| `.project-evidence/tests/P5-014/P5-014_INSTALL_UNINSTALL_POLICY.md` | P5-014 本地 Markdown checkpoint 报告；当前 source-development internal not public release | 已生成 |
| `release/upgrade/phase5-offline-upgrade-readiness.p5-015.json` | P5-015 offline upgrade readiness profile：签名离线包策略、写前空间预算、20% 安全余量、配置/DB/ProjectDocument 备份和 on-open preview migration | 已新增 |
| `tools/release/build-p5-015-offline-upgrade-readiness.mjs` | P5-015 生成器：读取 P5-014/release policy/ProjectDocument store/derived DB/ADR-007，生成源码阶段升级 readiness profile，不运行 installer/upgrade/网络 | 已新增 |
| `tests/js/offline-upgrade-readiness-p5-015.test.mjs` | P5-015 测试：source-development profile、P5-014 dependency blocked、release policy 缺项 blocked、空间预算/批量迁移/备份回归 blocked、release boundary | 已新增 |
| `docs/phase5/P5-015_FINDINGS.md` | P5-015 当前结论：源码开发阶段 offline upgrade readiness profile 已完成，可继续 P5-016；真实 upgrade package/smoke 留给 RC | 已新增 |
| `.project-evidence/tests/P5-015/offline-upgrade-readiness.json` | P5-015 本地 JSON checkpoint 证据；当前 source-development internal not public release | 已生成 |
| `.project-evidence/tests/P5-015/P5-015_OFFLINE_UPGRADE_READINESS.md` | P5-015 本地 Markdown checkpoint 报告；当前 source-development internal not public release | 已生成 |
| `release/rollback/phase5-rollback-readiness.p5-016.json` | P5-016 rollback readiness profile：application/ModelPack/UPM 三类回滚 readiness、不可逆迁移新门禁、release rollback evidence deferred | 已新增 |
| `tools/release/build-p5-016-rollback-readiness.mjs` | P5-016 生成器：读取 P5-015/P5-008/P4-012/P4-025/ModelPack/ADR-008，生成源码阶段 rollback readiness profile，不运行 installer/VM/网络 | 已新增 |
| `tests/js/rollback-readiness-p5-016.test.mjs` | P5-016 测试：source-development profile、P5-015 dependency blocked、缺 ADR blocked、三类 rollback regression blocked、release boundary | 已新增 |
| `docs/phase5/P5-016_FINDINGS.md` | P5-016 当前结论：源码开发阶段 rollback readiness profile 已完成，可继续 P5-017；真实 release rollback receipts 留给 RC | 已新增 |
| `.project-evidence/tests/P5-016/rollback-readiness.json` | P5-016 本地 JSON checkpoint 证据；当前 source-development internal not public release | 已生成 |
| `.project-evidence/tests/P5-016/P5-016_ROLLBACK_READINESS.md` | P5-016 本地 Markdown checkpoint 报告；当前 source-development internal not public release | 已生成 |
| `release/reproducibility/phase5-reproducible-build-readiness.p5-017.json` | P5-017 reproducible build readiness profile：21 个 pinned build inputs、两轮 canonical manifest hash 一致、0 未解释差异、缓存污染需 clean rebuild | 已新增 |
| `tools/release/build-p5-017-reproducible-build-readiness.mjs` | P5-017 生成器：读取 P5-012/P5-016/Tauri config/ADR-009，生成源码阶段可复现构建输入与差异归因 profile，不运行 build/sign/Unity/网络 | 已新增 |
| `tests/js/reproducible-build-readiness-p5-017.test.mjs` | P5-017 测试：source-development profile、P5-012 dependency blocked、缺 ADR blocked、已解释差异通过、未解释差异阻断、release boundary | 已新增 |
| `docs/phase5/P5-017_FINDINGS.md` | P5-017 当前结论：源码开发阶段 reproducible build readiness profile 已完成，可继续 P5-018；真实 RC 双构建/签名留给 RC | 已新增 |
| `.project-evidence/tests/P5-017/reproducible-build-readiness.json` | P5-017 本地 JSON checkpoint 证据；当前 source-development internal not public release | 已生成 |
| `.project-evidence/tests/P5-017/P5-017_REPRODUCIBLE_BUILD_READINESS.md` | P5-017 本地 Markdown checkpoint 报告；当前 source-development internal not public release | 已生成 |
| `release/smoke/phase5-clean-machine-offline-smoke-readiness.p5-018.json` | P5-018 clean-machine offline smoke readiness profile：桌面三工作流、Unity Player smoke/soak、MG-001 与离线边界聚合，真实 clean Windows/MG-004 deferred | 已新增 |
| `tools/release/build-p5-018-clean-machine-smoke-readiness.mjs` | P5-018 生成器：读取 P5-012/P5-009/P1-024/P2-021/P3-018/P4-023/P4-024/ADR-010，生成源码阶段 clean-machine smoke readiness | 已新增 |
| `tests/js/clean-machine-smoke-readiness-p5-018.test.mjs` | P5-018 测试：source-development profile、缺 ADR blocked、desktop/audio/Unity readiness regression blocked、release boundary/offline source | 已新增 |
| `docs/phase5/P5-018_FINDINGS.md` | P5-018 当前结论：源码开发阶段 clean-machine offline smoke readiness profile 已完成，可继续 P5-019；真实 clean Windows install/smoke 与 MG-004 留给 RC | 已新增 |
| `.project-evidence/tests/P5-018/clean-machine-offline-smoke-readiness.json` | P5-018 本地 JSON checkpoint 证据；当前 source-development internal not public release | 已生成 |
| `.project-evidence/tests/P5-018/P5-018_CLEAN_MACHINE_OFFLINE_SMOKE_READINESS.md` | P5-018 本地 Markdown checkpoint 报告；当前 source-development internal not public release | 已生成 |
| `release/rc/phase5-rc-materials.p5-019.json` | P5-019 RC materials readiness manifest：记录 `RC-SBOM`、notices、compatibility/migration/support 材料 hash 和 MG-005 前置验证 | 已新增 |
| `release/rc/RC-SBOM.p5-019.json` | P5-019 RC SBOM material：聚合 P5-002 dependency components、P5-003 FFmpeg runtime inventory、P5-004 rights inventory 和 P5-018 readiness | 已新增 |
| `release/rc/THIRD_PARTY_NOTICES.p5-019.md` | P5-019 RC notice material：依赖 SBOM、FFmpeg notice/source boundary、rights closure 和 MG-005 提示 | 已新增 |
| `release/rc/COMPATIBILITY_MIGRATION_SUPPORT.p5-019.md` | P5-019 兼容/迁移/支持材料：Unity `2022.3.62f3c1`、`StandaloneWindows64`、安装/升级/回滚策略和 unsupported matrix | 已新增 |
| `tools/release/build-p5-019-rc-materials.mjs` | P5-019 生成器：离线读取 P5-002/P5-003/P5-004/P5-018 和支持材料，生成 hash-aligned RC materials package | 已新增 |
| `tests/js/rc-materials-p5-019.test.mjs` | P5-019 测试：材料 hash 对齐、依赖/FFmpeg/smoke regression 阻断、release boundary/offline source | 已新增 |
| `docs/phase5/P5-019_FINDINGS.md` | P5-019 当前结论：RC materials readiness 已完成，可进入 P5-020/MG-005 准备；不批准法律、签名或发布 | 已新增 |
| `.project-evidence/tests/P5-019/rc-materials.json` | P5-019 本地 JSON checkpoint 证据；当前 source-development internal not public release | 已生成 |
| `.project-evidence/tests/P5-019/P5-019_RC_MATERIALS.md` | P5-019 本地 Markdown checkpoint 报告；当前 source-development internal not public release | 已生成 |

## freshness 维护

参与哈希快照的关键文件在：

```text
knowledge/ai_memory/project_understanding/memory_config.json
```
