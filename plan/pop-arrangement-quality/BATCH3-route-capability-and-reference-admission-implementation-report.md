# Batch 3：Route Capability 与 Reference Admission 实施报告

> 状态：**已实施，等待不同 Terra/max reviewer 独立复验；本报告不构成自判 PASS。**
>
> 范围：仅 Batch 3 授权的 request-level route resolver、private execution admission、reference admission、pre-spawn revalidation、IPC/MCP/Desktop 只读投影及相应测试。共享 worktree 在开始时已有 Batch 0/1/2、Desktop 和 Batch 4A 的未提交改动；未清理、回滚、覆盖或归属这些改动。

## 1. 已落地的能力合同

- 新增 versioned application route contract、有限 route ID、request-scoped assessment、typed blocker/limitation 和 dependency fingerprint。所有执行准入都从验证后的内部 execution projection 形成 route request；公开 DTO/wire 不能传入 ready、component evidence、fingerprint、authority、path 或 private snapshot。
- ModelPack 证据按 Amendment-01 收窄为 `AceSingleMixRuntime`。完整、固定的组件 evidence 轴为：`ace_single_mix_runtime`、`ace_turbo`、`ace_lm_1_7b`、`ace_base`、`stem_separation`、`support_layer_v1`。
  - 现有 runtime binding 只可证明 generic single-mix closure；不会从目录、文件名、历史运行或 source-development 路径反推 Turbo、LM、Base、Stem 或 support layer。
  - `ace_turbo` 是显式的未验证轴，不是 generic closure 的别名。旧 five-axis snapshot/overview 均 strict fail-closed。
  - 只有纯 resolver 的 `lm_thinking=false + AceSingleMixRuntime + full_song + candidate_only + reference=none` 未来/internal 分支可为 ready；其 limitation 明确不证明 Turbo/Base/LM/Stem/section/layer/support，也只产出 single-mix candidate。
- 生产当前 truthful matrix：七个公开 Expert profile 保持既有 `lm_thinking=true`，而 LM 没有可信 component metadata，所以全部 blocked，并返回安全的 LM component guidance。guarded full-song、section、layer、base/stem/support 相关能力均不能借用 generic runtime，继续 blocked。没有修改 Batch 2 的公开 DTO、默认值或 fingerprint，也没有扩张 ModelPack v1 来伪造 metadata。

## 2. Durable admission 与两阶段复验

- `InternalMusicSubmissionV1` 的 private、versioned `execution_admission` 保存 initial route assessment、完整 dependency fingerprint/evidence axis，以及 path-free reference snapshot（`none` 也有 canonical snapshot）。它不是持久化的 `ready=true` 授权；绝对路径、worker 命令、token、provider response 和音频内容不进入该对象或公开投影。
- raw rehydrate 对缺少、未知或不完整的 `execution_admission` fail-closed；旧 five-axis component evidence 也会在 strict private load boundary 失败。该 admission 参与 internal/submission/persistent fingerprint closure。
- pre-submit 的合同顺序为：strict reference shape → authoritative ProjectDocument asset → trusted rights/review → same live route resolver → safe path/file identity/streaming hash。前四步失败都不会打开/读取 reference media；route-blocked 测试使用会在 media phase panic 的 policy，确认没有进入 path/hash。
- pre-spawn 只用 submission ID 从 authoritative ProjectDocument 读取并严格验证 private record，再复用同一个 live resolver/policy 重新检查 ModelPack fingerprint、route、rights/review、asset mapping、safe path identity 和 hash，并与 stored closure 比较。旧 initial snapshot 不能放行。
- GenerationService 在 engine 调用前执行该复验；失败时 worker/engine 调用为 0、job 进入 typed stable failed，不伪造 artifact/quality/receipt。恢复可信证据后沿既有 durable retry 恢复相同 logical job，不新建 job。

## 3. ReferenceUsePolicy

- `FilesystemReferenceUsePolicy` 只接受 ProjectDocument 资产事实和 trusted rights/review；生产 Desktop/MCP 都固定 `UnavailableReferenceRightsResolver`，所以所有 non-`none` reference 在当前生产状态 fail-closed。
- 路径解析限制为 bounded ASCII project-relative path，并拒绝 absolute/traversal/device/ADS/case alias/NFC/危险尾随字符、symlink/reparse/special file 和 root escape；错误不回显绝对路径。
- hash 为有大小与时间预算的 streaming SHA-256，不解码音频也不运行外部工具。打开后、hash 后均复查 file identity：Windows 使用 volume serial + file index，Unix 使用 dev + inode；无法取得稳定 identity 的平台 fail-closed。
- 覆盖了 exact hash、+1 byte/hash mutation、path spelling/identity replacement、none snapshot 零 policy touch、route-blocked 零 media access，以及 authoritative ProjectDocument mapping mutation 的 pre-spawn block。

## 4. Production composition 与只读投影

- Desktop 与 MCP production composition 固定 `ModelPackArrangementRouteResolver + FilesystemReferenceUsePolicy`，没有 `bypass=true`、`skip_admission`、environment/global switch 或 caller-selectable route authority。
- 被保留的 accepted-path 覆盖通过 normal trusted-port test composition 提供 complete validated assessment（必要时显式 test-only LM evidence）；test resolver 不进入 production constructor、release configuration、wire 或 current capability default。
- IPC 新增 camelCase、strict、read-only route overview；MCP `get_capabilities` 投影同一 current matrix；Desktop parser/panel 只显示后端结果并在 loading/error/refresh 时 fail-closed。三层都拒绝 caller 注入 `executionAdmission`、assessment、ready、dependency fingerprint、reference snapshot、model root 或 authority。
- production-current 覆盖断言七 public Expert routes 全 blocked，generic internal substrate 与 public callable readiness 分开显示，且 `musicReady` 从未作为 route admission authority。

## 5. RED-first 与新增负例

- 先建立纯 route contract/evidence 测试，再接入 infrastructure、generation、wire 与 Desktop。开发中 stale evidence-axis cardinality、直接使用不稳定 Windows file-index API、缺失 private projection 字段和 IPC import 都在 compile/RED 阶段被捕获；最终使用完整 six-axis validation、稳定的 `winapi-util` file identity 及完整 private projection。
- `AceTurbo` 被加入固定 evidence axis 后，persisted five-axis JSON 和 Desktop five-axis overview parser 均有 fail-closed 负例。
- mutable live LM、mutable ProjectDocument reference mapping、pre-spawn failure/retry、reference `none`、route-blocked media access、IPC/MCP private/authority injection、production seven-profile blocked matrix 与 test-only accepted-path 均有覆盖。

## 6. 最终验证（离线）

以下命令在最终代码上执行并通过：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p timbre-domain --locked --offline
cargo test -p timbre-application --locked --offline
cargo test -p timbre-infrastructure --locked --offline
cargo test -p timbre-ipc --locked --offline
cargo test -p timbre-mcp-server --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
git diff --check -- crates/application crates/domain crates/infrastructure crates/ipc crates/mcp-server apps/desktop schemas tests plan/pop-arrangement-quality
```

结果摘要：

- Domain：13 passed；Application：104 unit + 4 route-contract integration passed；Infrastructure：104 unit、4 process-concurrency、4 restart integration passed；IPC：11 passed；MCP：3 unit + 15 stdio passed；workspace Rust 总测通过。
- Rust 唯一 ignored：`generate_sfx_can_be_polled_to_a_real_wav`，合同明确要求 idle NVIDIA GPU 与只读 SA3 runtime；本批没有运行它。
- JavaScript workspace check 通过；`npm.cmd test` 为 308 passed、1 skipped、0 failed。唯一 skip 是环境不允许创建 symlink（EPERM）。Desktop `tsc -b && vite build` 通过。
- scoped `git diff --check` 通过。source audit 未发现 production `bypass=true`/`skip_admission`/route bypass 或 `AceSingleMixTurbo` alias；production constructors 只出现真实 resolver/policy composition。

## 7. 安全与范围审计

- 未联网；未启动 ACE、sfizz、FFmpeg、GPU、worker 或真实音频处理命令；未改变模型、素材、ModelPack payload 或 ModelPack v1 schema。
- 未直接读取或写入 `outputs/**`、`evidence/**`、`offline-cache/**`、`workers/**` 的内容；全局规定测试命令按任务书执行，Batch 3 自身没有针对这些目录的操作。
- 临时目录只用于 Rust/JS tests 的受控 fixture；没有生成可交付音频、artifact receipt 或质量通过声明。

## 8. 交接

本 Agent 在写入本报告后停止写入。请由不同的 Terra/max reviewer 对实现、测试、dirty-tree 边界和上述 fail-closed 结论进行只读独立复验，并自行给出 P0/P1/P2 与 PASS/FAIL 裁决。
