# 架构决策记录

### 2026-07-11：产品边界与首发矩阵

**状态**：Accepted

**背景**：
- 项目服务游戏音频资产生产，不做视频或通用 DAW。

**决策**：
- 首发为 Windows 本地桌面，Unity `2022.3.62f3c1 (1623fc0bbb97)` / `StandaloneWindows64`。
- 工作流覆盖 SFX、BGM、`zh-CN`/`en-US` NPC 对话和音频编辑。
- 产品代码和 Unity UPM 包按专有软件管理。

**影响**：
- 其他平台、视频、声线克隆、云 provider 和自动发布不进入 v1。

### 2026-07-11：离线和许可优先

**状态**：Accepted

**背景**：
- 生成结果计划用于商业游戏发行，模型/声线/依赖权利必须闭合。

**决策**：
- v1 绝对离线，不包含生产云 endpoint、API key、遥测或在线下载。
- 非商用、未知、GPL/AGPL、未审批声线或 gated 未授权资源不得进入公开 profile。
- 人工门禁由用户完成，AI 只能准备证据和恢复点。

**影响**：
- 任何模型能跑起来都不等于 green；必须有许可、离线、质量、性能和稳定性证据。

### 2026-07-11：编辑事实源与渲染合同

**状态**：Accepted

**背景**：
- 音频编辑需要可恢复、可测试、可导出到 Unity。

**决策**：
- `ProjectDocument` 是唯一编辑事实源。
- 内部时间位置使用 48 kHz integer sample frame。
- FFmpeg 负责最终确定性离线渲染，渲染后必须重新解码 QA。

**影响**：
- UI preview、SQLite、worker 和 Unity 都不能成为第二事实源。

### 2026-07-12：英文 TTS fallback-free 路线

**状态**：Accepted for spike

**背景**：
- 英文 Kokoro v1.0 默认生态可能引入 eSpeak/GPL fallback 或下载行为。

**决策**：
- 英文 worker 使用 `misaki.en.G2P(fallback=None)`。
- spaCy 模型缺失时返回本地错误，不触发下载。
- OOV 返回 `TTS_OOV_BLOCKED`，包含零基字符位置、长度和 token。

**影响**：
- P0-018 通过技术 spike，但声线 preset 仍需 MG-003 和 rights approval。

### 2026-07-12：P0-019 procedural DSP 作为 SFX fallback

**状态**：Accepted for spike

**背景**：
- Stable Audio small-sfx gated 条款未由用户完成 MG-002，不能自动下载。

**决策**：
- P0-019 使用内部 procedural DSP + LGPL FFmpeg 生成 10 条可编辑候选。
- 不把该结果声明为生成式 SFX provider green。

**影响**：
- 可支持“不含生成式 SFX 的编辑/交付 alpha”证据；完整三工作流 MVP 仍依赖后续 provider gate 或范围调整。

### 2026-07-12：迁移到 D 盘主路径

**状态**：Accepted

**背景**：
- E 盘剩余空间不足，用户需要迁移项目。

**决策**：
- 新主路径为 `D:\WorkWork\Assist\music_and_sound`。
- 使用 `robocopy` 非删除式补齐并双向干运行校验；E 盘源目录暂不删除。

**影响**：
- 后续开发和记忆系统以 D 盘路径为准；删除 E 盘前先完成关键验证。

### 2026-07-15：Unity production target retargeted to current editor

**状态**：Accepted

**背景**：
- 原计划 Unity `6000.3.xf1` family 阻断了 P4-001。
- 用户明确选择当前安装并已验证的 Unity `2022.3.62f3c1` 作为固定版本，不再改动。

**决策**：
- 正式 Unity target 锁定为 `2022.3.62f3c1 (1623fc0bbb97)`。
- MG-001 改为验证该 exact editor、合法许可、Windows Build Support 和现有项目 `StandaloneWindows64` build report。
- 后续 Unity 版本变化必须新增 ADR 并跑完整 Unity 回归。

**影响**：
- `ADR-003` 成为未来 Unity 版本事实源。
- MG-001 现有项目 `StandaloneWindows64` build evidence 已满足；P4-001 Unity target lock report 状态为 `implemented`，`can_continue_to_p4_002=true`，不再等待 Unity 6000.3。

### 2026-07-16：源码开发阶段网络范围

**状态**：Accepted for source-development scope

**背景**：
- 当前项目处于源码开发阶段，不是公开发布、签名安装包或商店分发阶段。
- 用户明确确认源码阶段不要求 Windows Firewall/AppContainer deny，也不需要防火墙阻断。

**决策**：
- `ADR-004` 记录源码开发阶段 OS firewall non-loopback deny deferred。
- 应用运行时仍必须离线、不主动联网、不加入云 endpoint、遥测或网络 fallback。
- 开发期如需下载工具、依赖、代码或软件，属于显式开发操作，不代表应用运行时联网。
- MG-004 只在未来公开发布、签名、商店分发、外部分发或正式 absolute-offline release claim 前重新启用。

**影响**：
- P5-009 当前状态为 `p5_009_os_firewall_deferred_source_development_internal_not_public_release`，`user_firewall_action_required_now=false`，`can_continue_to_p5_010=true`。
- AI 仍不可替用户应用或批准防火墙规则；公开发布仍不得宣称 OS 级离线证明。

### 2026-07-16：源码开发阶段性能与 soak 范围

**状态**：Accepted for source-development scope

**背景**：
- 当前目标是继续完成源码开发，不是 RC、签名包、商店分发或公开发布。
- 发布级 TTS/SFX 性能实测、推荐硬件直接实测和 72 小时 soak 都需要更接近 RC 的产物和耗时人工/机器窗口。

**决策**：
- `ADR-005` 记录 P5-010 源码阶段不要求发布级 TTS/SFX 性能实测或推荐硬件直接实测；继续保留启动、10k/30min、BGM yellow 和 Unity runtime 工程预算。
- `ADR-006` 记录 P5-011 源码阶段不要求 72 小时 soak；以现有任务恢复、缓存和 Unity runtime engineering soak readiness 作为继续 P5-012 的依据。
- 这些 ADR 不批准公开发布；切换到 RC/公开发布范围时必须补 release-grade evidence。

**影响**：
- P5-010 当前状态为 `p5_010_release_performance_deferred_source_development_internal_not_public_release`，`user_performance_action_required_now=false`，`can_continue_to_p5_011=true`。
- P5-011 当前状态为 `p5_011_72h_soak_deferred_source_development_internal_not_public_release`，`user_72h_soak_action_required_now=false`，`can_continue_to_p5_012=true`。
- P5-012 已生成源码阶段离线 runtime 与空 ModelPack 分发 profile，`can_continue_to_p5_013=true`，但 installer/public release 仍未 ready。

### 2026-07-16：源码开发阶段 installer 与 install/uninstall 范围

**状态**：Accepted for source-development scope

**背景**：
- P5-013/P5-014 的发布级目标包含实际 installer、clean VM install/uninstall evidence 和 VM snapshot rollback evidence。
- 当前仍是源码开发阶段，用户不要求发布/签名/商店/外部分发。

**决策**：
- `ADR-007` 记录 actual staging installer build 和 clean VM install evidence 在源码开发阶段 deferred。
- P5-013 当前只要求 machine-readable installer/data-isolation profile：程序文件、设置、日志、缓存、ModelPack、用户项目目录的所有权和卸载策略必须分离。
- P5-014 当前只要求 machine-readable install/uninstall policy profile：默认仅删除应用文件，项目永远保留，用户/共享 ModelPack 默认保留，缓存删除必须由用户显式选择。
- P5-015 当前只要求 machine-readable offline upgrade readiness profile：无在线自更新，升级以签名离线包为 release 形态，写入前计算峰值空间和 20% 安全余量，配置/derived DB/ProjectDocument 先备份，ProjectDocument 只在打开时预览迁移且不由安装器批量扫描。
- 未签名包只能标记 internal staging，不能冒充正式发行物。

**影响**：
- P5-013 当前状态为 `p5_013_installer_data_isolation_source_development_internal_not_public_release`，`actual_staging_installer_built=false`，`clean_vm_install_evidence_present=false`，`user_installer_action_required_now=false`，`can_continue_to_p5_014=true`。
- P5-014 当前状态为 `p5_014_install_uninstall_policy_source_development_internal_not_public_release`，`actual_install_uninstall_executed=false`，`clean_vm_snapshot_rollback_evidence_present=false`，`user_install_uninstall_action_required_now=false`，`can_continue_to_p5_015=true`。
- P5-015 当前状态为 `p5_015_offline_upgrade_readiness_source_development_internal_not_public_release`，`actual_offline_upgrade_executed=false`，`release_evidence_present=false`，`clean_vm_upgrade_evidence_present=false`，`user_upgrade_action_required_now=false`，`can_continue_to_p5_016=true`。
- 公开发布/RC 前仍需实际 unsigned staging installer、干净机 install/uninstall/upgrade evidence、VM rollback evidence、签名和后续人工门禁。

### 2026-07-16：源码开发阶段 rollback 范围

**状态**：Accepted for source-development scope

**背景**：
- P5-016 原发布级目标包含应用、ModelPack、Unity UPM 三类真实回滚演练，并要求 release-evidence 记录成功回滚。
- 当前仍是源码开发阶段，没有签名安装包、release package、公开 RC 或干净机 release-evidence 回滚窗口。

**决策**：
- `ADR-008` 记录 actual release package rollback 与 clean-machine release-evidence rollback 在源码开发阶段 deferred。
- P5-016 当前只要求 machine-readable rollback readiness profile，证明 application、ModelPack、UPM 三类回滚策略与证据输入已闭合。
- application rollback 必须恢复前一应用/配置基线，配置/derived DB/ProjectDocument 有备份或可重建策略，且不可逆迁移必须开新门禁。
- ModelPack rollback 必须保留新旧包隔离直到验证、阻断 active lease removal、不复用不兼容 cache，并使用可恢复 trash。
- UPM rollback 必须恢复 manifest/package/project evidence，并在接受前重跑锁定 Unity `2022.3.62f3c1` 的 gates。

**影响**：
- P5-016 当前状态为 `p5_016_rollback_readiness_source_development_internal_not_public_release`，`actual_release_package_rollback_executed=false`，`release_evidence_successful_rollback_present=false`，`clean_vm_rollback_evidence_present=false`，`user_rollback_action_required_now=false`，`can_continue_to_p5_017=true`。
- 公开发布/RC 前仍需真实 application、ModelPack、UPM rollback receipts 写入 release-evidence。

### 2026-07-16：源码开发阶段可复现构建范围

**状态**：Accepted for source-development scope

**背景**：
- P5-017 原发布级目标包含签名前可复现构建比较和差异归因。
- 当前仍是源码开发阶段，Tauri bundle 未启用，没有 unsigned RC installer、签名包或公开发布候选。

**决策**：
- `ADR-009` 记录 actual unsigned RC two-build comparison 和 signing 在源码开发阶段 deferred。
- P5-017 当前只要求 machine-readable reproducible build readiness profile：固定 source/lock/toolchain/Tauri/UPM/release profile 输入，生成两轮 canonical build-input manifest 并比较 SHA-256。
- 两轮 manifest hash 必须一致；若不一致，所有差异必须由明确的 diagnostic-only 规则归因，否则阻断。
- `node_modules`、`target`、Unity `Library`、本地 toolchain/cache 和 `.project-evidence` 不属于 pre-sign payload manifest；缓存污染必须清理后重建，不能作为 unexplained difference 接受。

**影响**：
- P5-017 当前状态为 `p5_017_reproducible_build_readiness_source_development_internal_not_public_release`，21 个 pinned build inputs 两轮 manifest hash 一致，`difference_count=0`，`unexplained_difference_count=0`，`actual_unsigned_rc_build_executed=false`，`actual_two_clean_builds_executed=false`，`actual_signing_executed=false`，`user_build_action_required_now=false`，`can_continue_to_p5_018=true`。
- 公开发布/RC 前仍需真实 clean unsigned RC 双构建、pre-sign payload hash 比较、release-evidence receipts 和签名门禁。

### 2026-07-16：源码开发阶段 clean-machine smoke 范围

**状态**：Accepted for source-development scope

**背景**：
- P5-018 原发布级目标包含干净 Windows 机桌面+Unity 全离线 smoke，并引用 MG-001/MG-004。
- MG-001 已对 Unity `2022.3.62f3c1` 和 `StandaloneWindows64` 满足；MG-004 已按 `ADR-004` 在源码阶段 deferred。
- 当前仍没有 signed/unsigned RC installer 或 clean-machine release package。

**决策**：
- `ADR-010` 记录 actual clean Windows machine release smoke 和 MG-004 firewall evidence 在源码开发阶段 deferred。
- P5-018 当前只要求 machine-readable clean-machine offline smoke readiness profile，聚合桌面 import/edit/save/restore/export、SFX/BGM、DialogueBank、Unity Player smoke/soak、MG-001 和 P5-009/P5-012 离线边界。
- 源码阶段不得声称 clean-machine release smoke、MG-004、installer readiness 或 public release 已完成。

**影响**：
- P5-018 当前状态为 `p5_018_clean_machine_offline_smoke_readiness_source_development_internal_not_public_release`；desktop save/restore、SFX、BGM、Dialogue、Unity Player smoke、Unity runtime soak readiness 均通过，`mg001_satisfied=true`，`mg004_firewall_evidence_present=false`，`actual_clean_windows_machine_smoke_executed=false`，`actual_release_package_installed_on_clean_machine=false`，`user_clean_machine_action_required_now=false`，`can_continue_to_p5_019=true`。
- 公开发布/RC 前仍需真实 clean Windows install/smoke、MG-004 firewall/appcontainer evidence 和 release-evidence receipts。

### 2026-07-16：源码开发阶段 RC materials 范围

**状态**：Accepted for source-development readiness

**背景**：
- P5-019 原目标是生成 RC notices、SBOM、兼容/迁移/支持材料，为 P5-020/MG-005 法律/商业审批做输入。
- 当前仍没有法律批准、签名、公开 RC、正式安装包或发布渠道批准。

**决策**：
- P5-019 只生成 hash-aligned RC material readiness package：`RC-SBOM.p5-019.json`、`THIRD_PARTY_NOTICES.p5-019.md`、`COMPATIBILITY_MIGRATION_SUPPORT.p5-019.md` 和 `phase5-rc-materials.p5-019.json` manifest。
- 材料必须逐 hash 对齐 P5-002 dependency SBOM、P5-003 FFmpeg notice/source material、P5-004 rights closure 和 P5-018 smoke readiness。
- P5-019 只表示未来发布阶段的 MG-005 输入材料准备好；当前源码开发阶段不进入 P5-020/MG-005 审批、不执行签名、不发布、不声明 public release ready。

**影响**：
- P5-019 当前状态为 `p5_019_rc_materials_ready_for_mg005_review_source_development_internal_not_public_release`；dependency components=541，unknown/unapproved/GPL blockers=0，FFmpeg runtime binaries=9，release ModelPack/voice/user audio/Unity bundle assets=0，generated material count=3，material hashes aligned，`can_continue_to_p5_020=true`。
- MG-005 法律/商业审批、MG-006 签名和 MG-007 发布批准仍是未来发布阶段人工门禁；当前无需用户操作。

### 2026-07-17：源码开发阶段不推进发布/签名门禁

**状态**：Accepted for source-development scope

**背景**：
- 用户再次明确当前处于源码开发阶段，不需要签名，不需要发布，也不需要现在执行法务/商业审批。
- P5-019 的 `can_continue_to_p5_020=true` 容易被误读成当前要立刻推进 P5-020。

**决策**：
- P5-020..P5-027 仅作为未来发布阶段任务保留，不作为当前开发阻塞或待用户操作。
- 当前继续以完成源码开发为目标；不要求用户做 MG-005、MG-006、MG-007、签名、商店发布、公开分发或发布后验证。
- 若未来用户明确切换到发布/签名/分发阶段，再恢复 P5-020..P5-027 的执行顺序和人工门禁。

**影响**：
- 当前没有用户发布动作要求；AI 不应再把 P5-020/MG-005、P5-021/MG-006 或 P5-025..P5-027/MG-007 当成现在要用户处理的事项。
- P5-019 材料仍保留为未来发布输入证据，不改变 `public_release_ready=false`。

### 2026-08-09：软件便携运行包与大模型独立分发

**状态**：Accepted as future output definition；implementation deferred

**背景**：
- Timbre 同时依赖多个大型本地模型，不适合把全部权重塞入软件交付包。
- 用户需要独立下载软件和所需模型，并在缺少模型时仍能启动软件、但不能误进入生成。

**决策**：
- 软件作为一个不含大模型权重的 portable RAR 交付，解压后直接运行 `Timbre.exe`，不制作 MSI/Setup。
- 每个大模型按独立 ModelPack 和版本分别生成一个 RAR，不制作总模型合包。
- 用户把模型 RAR 解压到指定 `modelpacks` 目录；软件通过 manifest、版本、bytes、SHA-256、运行时、许可和硬件合同建立关联。
- 缺少、损坏或不兼容的必需 ModelPack 必须在创建任务、启动 worker 和专家 Prompt Writer 联网之前阻断，并向 GUI/MCP 返回明确缺失项。
- 未来输出暂存根定义为 `D:\WorkWork\Assist\music_and_sound\BBBBILD_SOUND`。
- 本次仅记录定义，不向该目录放置文件，不压缩、不移动模型、不修改生成代码。

**影响**：
- 当前依赖仓库 `offline-cache` 和编译期仓库根的实现仍需一次独立的 portable runtime/external ModelPack 重构，不能直接机械压缩作为最终分离版本。
- RAR 当前只作为人工解压的分发容器；现有应用内 archive installer 是 ZIP 路线，若未来要求应用直接读取 RAR，必须另行实现和审计。
- 详细输出定义见 `plan/model-runtime-separation/00-output-definition.md`。
