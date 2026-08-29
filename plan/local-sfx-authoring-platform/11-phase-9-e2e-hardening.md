# Phase 9：端到端加固与开发交付

## 1. 目标

分 profile 证明平台在真实 Windows 本机环境中保持正确。先验收 core MVP，再验收用户实际选择的 adapter；未选择轨不生成假 E2E，也不阻塞 core。

## 2. 端到端场景

### E1 第一方断网纵切

断网启动 Desktop → 创建 system event score → 第一方 CLI/内部 causal graph renderer → 现有 system candidate pipeline → exact blind review → ProjectDocument 重启恢复。若另测 general/game postproduction，则必须先完成 source/layer eligibility gate，再进入正式 layer graph 和 final composition review。

### E2 GameSynth 可用或诚实阻断

只有 G1 购买/安装、G2 EULA/许可激活、G3 网络 ADR/验证边界与 G4 本次真实 render 授权全部满足时，才完成一次预登记 render；任一门未满足就验证 `missing/blocked/skipped_by_authority` 的完整 UI 与 IPC 行为。两种结果均不可 fallback。

E2 属于 `gamesynth_adapter_profile`，不属于 `core_mvp_profile`。

### E3 人工工具导入

若用户已有合法 Tsugi/Krotos 工具、可导出资产、当前用途 rights 与本次 G4 授权，真实 E2E 导入一个 WAV，关闭源工具，重启 Timbre 后重验 managed copy、权利与谱系。否则 E3 记 `skipped_by_authority`，只用 fixture 验证 `manual_intake_mechanics_complete`；fixture 不能满足真实 E3 或多来源完成条件。

自有录音/自有本地渲染可满足 core 的 real-source E3，不要求购买 Tsugi/Krotos。

### E4 多来源组合

在 `multi_source_integration_complete` 档，至少两个真实 source kind 进入 causal graph，生成新 master；替换任一 source 或 processor 后 package hash 必须变化。只有一个合格真实来源时停在 `core_single_source_integration_complete`；一个也没有时只允许 `general_compositor_mechanics_complete`，本场景标 `skipped_by_authority`。

### E5 人工 reject

使用 single-item pack 提交一条 reject，确认 supported inventory 不增长、write-once 完成后服务关闭、同字节换名/重打包无法重送为新候选。若测试 multi-item pack，只有触发明确 terminal stop 才可在余项未提交时关闭。

## 3. 故障注入

- 写 `execution_started` 后杀进程；
- adapter 返回半个 WAV；
- TCP 超时/断开/超长响应；
- executable/patch/source 在 preflight 后漂移；
- output 目录 symlink/parent traversal；
- 磁盘满、权限拒绝、atomic replace 失败；
- ProjectDocument CAS conflict；
- review 启动后 page/manifest/served artifact 被替换；
- license 过期/工具弹窗/网络中断；
- 同一 request 并发双提交。

所有故障必须保留旧事实、不覆盖原件，并返回稳定错误码。

## 4. 离线验证

第一方引擎、composition、review 和产品资产在断网下全部工作。第三方 license validation 需要网络时，状态必须在调用前可见；不得静默联网下载 patch、依赖或声音。

## 5. 性能验证

记录：

- CLI cold/warm render 时间；
- core：4 层 3 秒 composition 峰值 RAM/CPU；扩展 profile 才测 16 层 10 秒；
- Desktop 空闲/作业时响应；
- ProjectDocument 加载与 CAS；
- artifact store 重验吞吐；
- GameSynth 单实例排队与超时。

性能不以降低音质门禁或跳过 hash 为代价。

## 6. 回归范围

- focused Rust domain/application/infrastructure；
- Node schema/contract/browser；
- Python server/WAV/adapter helper；
- `cargo fmt --all -- --check`；
- `cargo check --workspace --locked --offline`；
- `npm run check:workspace`；
- `npm test`；
- Desktop build；
- `git diff --check`。

历史工作树缺失的大 WAV/外部依赖应单独分类，不能把环境缺口写成新功能通过，也不能为让测试绿而伪造文件。

## 7. 独立审查

每个 milestone 至少一次独立审查；可选 adapter 只审自己的 profile。覆盖：

- P0 安全/权利/数据丢失；
- P1 authority/TOCTOU/重试/哈希/资格；
- P2 文档与维护性；
- 真实命令可复现性；
- dirty worktree 未被清理或覆盖。

P0/P1 必须归零。P2 要么修复，要么进入有 owner/优先级/条件的 later-fix。

## 8. 完成标准

`core_mvp_profile` 交付包括源码、必要 schema、focused/full-milestone 测试、实施报告、独立审查、用户操作文档和当前状态。GameSynth/UI SFX/16-layer profiles 分别记录 `not_selected | blocked | complete`，不混入 core 成败。此阶段不制作安装器、不签名、不写 release 目录、不接受第三方条款。
