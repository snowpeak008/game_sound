# 横向验证矩阵与验收标准

## 1. 验收层级

| 层级 | 证明内容 | 不证明内容 |
|---|---|---|
| Contract | JSON/Rust/TS/Python 对同一事实解释一致 | 引擎可运行 |
| Technical | 运行、格式、hash、phase、边界正确 | 声音好听 |
| Rights | 当前用途有证据允许 | 永久或所有用途允许 |
| Human | exact candidate 的语义/质量结论 | 整个引擎/主题合格 |
| Product | Desktop/IPC/重启/离线闭环 | 已签名发布 |

## 2. 功能矩阵

| 能力 | 第一方 CLI | Manual/self-owned | GameSynth | Tsugi/Krotos | UI SFX | SA3 |
|---|---:|---:|---:|---:|---:|---:|
| 本地生成/来源 | core 必须 | core mechanics 必须 | 选择该轨时 | 用户持有时 | 选择且有 target 时 | 现有独立 provider |
| 自动化 | core 必须 | file-picker intake | 有条件 | 当前否 | 必要时构建 | 现有 worker |
| 确定性 seed | 必须 | 不适用/用户声明 | 能力探测 | 用户负责 | 冻结 artifact/recipe | 冻结 request |
| engine-native 原件 | 必须 | 自有/导出原件 | 选择该轨时必须 | 导出原件 | exact covered upstream MP3/OGG | model-native |
| 权利记录 | 自有 | 必须 | 必须 | 必须 | MIT code / exact covered sounds CC0 | 模型许可 |
| 可进训练集 | 自有数据另审 | 默认关闭 | 默认否 | 默认否 | exact sounds 仍另审 | 不适用输出 |
| exact 人工结论 | Q1 必须 | 作为 source/final target 时 | 进入产品前 | 作为 target 时 | benchmark verdict | 已有独立 authority |

表中 core 与 optional profile 分开计算；未选择 GameSynth/UI SFX/Krotos 不算失败。“可进训练集”只表示未来权利审查方向，本计划内统一 `trainingIntakeAuthority=false`，没有任何训练入口。

## 3. 安全矩阵

- 路径：absolute、`..`、junction/symlink escape、device path、UNC、ADS；
- 进程：shell injection、child escape、timeout、cancel、crash；
- TCP：非 loopback、未知命令、版本漂移、编码、超长返回；
- Windows runtime closure：trust-policy ID/SHA rebind、OS servicing drift、reparse/redirect、catalog/embedded signature 离线验证、cross-bitness/access-denied/枚举不完整；
- 文件：duplicate key、invalid UTF-8、NaN/Infinity、trailing data、served artifact MIME/container/decode 失败；WAV 时另测 malformed RIFF；
- TOCTOU：preflight 后 executable/patch/served artifact/page/manifest 漂移；
- 权利：unknown 升级、training flag 提升、preset ownership 混淆；
- review：rebind package/served artifact/spec/core identity/presentation identity、重复 reviewId、覆盖 response、双 POST；
- persistence：CAS conflict、重启、历史 extension 共存、event chain 断裂。

GameSynth 必须分别覆盖：execution 前 observation unavailable/未知模块为 `preflight_blocked`；`execution_started` 后首次出现未知模块为 `failed_after_start_non_retryable`；两者不得互换或自动重试。

## 4. 音频矩阵

- 所有 served artifact：strict decode、MIME/container/hash、时长、非静音与声道存在性；
- WAV conditional：RIFF、PCM24/48 kHz mono/stereo、frames、peak、clip、DC 与首尾边界；
- encoded upstream 与 PCM derivative 分别保存 identity/recipe/hash closure，互不冒充；
- observable onset/timing（所有 source）；
- declared phase/radiation（仅 exact renderer/system policy；manual/GameSynth/UI SFX 不伪造内部 receipt）；
- composition-effect closure 与 delivery-safety action list 分账；convolution/delay/creative filter 不得进入 delivery allowlist；
- final audible artifact hash 重新人审；
- audition derivative 与 production master 的转换闭包；
- byte-stable rerender 只在预登记确定性测试中执行，不破坏一次性人审候选。

## 5. 人工矩阵

每个 benchmark 预登记：task、spec SHA、engine set、seed/variation policy、候选数量、blind order、试听设备、提交字段和停止规则。没有预登记分母就不能根据结果选最好样本。

人工播放合同固定为 `manual_single_play_replay_unbounded_v1`：每次点击一次播放，可无限重听，不要求 N 连播。

## 6. 阶段命令模板

实际文件名随实现确定。普通 Batch 先运行 affected-language focused checks；以下 full 命令只在 milestone、公共 schema/IPC 变更或最终交付时全部运行：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
npm run check:workspace
npm test
python -m pytest -q -p no:cacheprovider <focused-tests>
git diff --check
```

涉及真实工具时另记录 exact invocation、工作目录、环境、端口、退出码、stdout/stderr receipt 和产物 hash。不得把人工 GUI 操作伪造成可复现命令。

## 7. 最终验收清单

- [ ] 00 设计与 01 计划没有被实施临时决策绕开；
- [ ] 所有已执行的核心 Phase 都有实施报告；已选择的可选 Phase 有独立 profile 报告，未选择者只保存 `not_selected` disposition，不伪造实施报告；
- [ ] 第一方单机制 CLI 断网、确定性、安全，并完成 Q1；
- [ ] 可选第三方 profile 分别为 not_selected/可用/诚实阻断，不影响 core；
- [ ] 每个可执行工具的 static closure、runtime observation 枚举、OS trust-policy revision 与 pre/post-start failure 分账闭合；
- [ ] 完成档位写清：core MVP、general compositor mechanics、core single-source integration、multi-source/optional profiles；fixture 不计真实来源；
- [ ] 原件/派生/rights/provenance 全闭合；
- [ ] ProjectDocument 为唯一事实源；
- [ ] 人工 reject 能阻止晋级；
- [ ] 没有未授权训练数据；
- [ ] 没有远程音频 fallback；
- [ ] P0/P1=0；
- [ ] 用户明确授权后才进入发布阶段。
