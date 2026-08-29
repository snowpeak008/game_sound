# Batch 22 — 系统交互语义材质与质量修复实施报告

## 0. 当前结论

- 实施状态：`ready_for_single_terminal_human_review`；
- 自动矩阵：PASS；
- 人工资格：尚未完成；
- `event_grammar_expansion_granted=false`；
- `system_interaction_stable_quality_granted=false`。

本批没有因为自动指标通过而授予生产资格。公开 v1 四事件入口保持原样；v2 仍是 application 内部、未公开、未资格化的 renderer。

## 1. 已实施内容

### 1.1 权威注册表

- 新增 14 事件的 `system-interaction-event-registry.v2.json`；
- 新增 16 个 balanced style、9 个完整运行时控制的 `system-interaction-style-runtime.v2.json`；
- 两份注册表由 Rust 以 `deny_unknown_fields` 严格解码，并验证事件/风格数量、顺序、ID、数值范围与未资格状态；
- 当前绑定：
  - event registry SHA-256：`5bb03f323297ff941a2af97006faa63b20ca9c87b944bf073488fdd606802b66`；
  - style runtime SHA-256：`b40c0e43e5c7459e112d177ccee322c36ad1235b6af583879bb0615375a7e35f`。

### 1.2 内部 Rust renderer v2

- 新增确定性 `system-interaction-renderer-v2`；
- 实现 `TonalGesture`、`AirEdgeTouch`、`TactilePress`、`SwitchLatch`、`PanelMotion`、`ProgressStep`、`DestructiveDissolve`、`BlockedReturn`、`RewardBloom` 九类语义材质；
- 完整消费 brightness、transient hardness、attack、decay、modulation depth、stereo width、tail、saturation、texture 九个 style controls；
- 使用 2× oversampling、确定性噪声、频谱整形、事件级峰值与 click-free envelope；
- 输出固定 48 kHz、stereo、PCM24 WAV；同一事件/风格只产生一个权威结果，不开放 seed 或候选筛选。

### 1.3 224 条自动矩阵

Rust exporter 对 `14 events × 16 styles` 生成两次完整矩阵。最终自动分析结果：

- technical：224/224；
- byte-stable：224/224；
- unique SHA-256：224/224；
- onset grammar：224/224；
- direction grammar：224/224；
- alias budget：224/224；
- 同事件跨风格最大绝对相关度：`0.9593922828801585 < 0.97`；
- 关键事件对最大绝对相关度：`0.13311928045122506 < 0.97`；
- `automatic_gate_passed=true`；
- 自动报告仍固定 `human_review_complete=false`、`qualification_granted=false`。

权威证据位于：

- `outputs/sfx-batch22/system-interaction-v2-matrix-run-a/`；
- `outputs/sfx-batch22/system-interaction-v2-matrix-run-b/`；
- `outputs/sfx-batch22/system-interaction-v2-automatic-analysis.json`。

开发中曾有一版跨风格相关度未过门槛，已移入带 `discarded-pre-style-separability` 后缀的非权威目录；它不参与最终证据和人工页。

### 1.4 唯一一次终局人工包

自动门槛通过后才生成固定 8 条终审包：

1. hover × neutral_clear；
2. select × neutral_clear；
3. progress_tick × neutral_clear；
4. delete_commit × neutral_clear；
5. toggle_on × neutral_clear；
6. panel_close × neutral_clear；
7. notification × luxury_glass；
8. achievement × cyber_glitch。

人工包位于 `outputs/sfx-batch22/system-interaction-v2-final-review-v1/`。页面只收集语义、结构、舒适度、可用性和成对偏好；页面与保存服务器均无资格授予逻辑。

## 2. 验证结果

最终回归已通过：

- focused Batch 14–16、21–22 Python：38 passed；
- Batch 22 Python evidence tests（包含于上一项）：2 passed；
- focused Rust v2 tests：3 passed；
- 224 × 2 authoritative render 与自动分析：PASS；
- Rust workspace：360 passed、1 个需要空闲 NVIDIA GPU 的 Stable Audio 3 E2E ignored；
- `cargo check --workspace --locked --offline`：PASS；
- `npm run check:workspace`：PASS；
- Desktop production build：55 modules；
- `cargo fmt --all -- --check`：PASS；
- scoped `git diff --check`：PASS。

## 3. 最终人工结果

固定 8 条已经完整提交并分析：

- semantic identity：5/8；
- event structure：8/8；
- production usable：6/8；
- comfort >= 3：5/8；
- 平均 comfort：3.125；
- 最终结论：`terminal_fail_no_third_human_package`；
- `event_grammar_expansion_granted=false`；
- `system_interaction_stable_quality_granted=false`；
- `qualification_granted=false`。

详细结果见 `BATCH22-system-interaction-semantic-material-repair-human-analysis-report.md`。

## 4. 最终资格规则

只有固定 8 条全部满足以下条件，才允许另行生成 non-circular qualification overlay 并公开提升 v2：

- semantic identity：8/8 pass；
- event structure：8/8 pass；
- production usable：8/8 true；
- 每条 comfort >= 3；
- 全包平均 comfort >= 3.5；
- response 与 package/hash/order 完整绑定。

任一条件失败，本批结论为 FAIL，不追加第三个人工包、不靠重复试听寻找偶然结果；公开产品继续保持现有 v1 四事件。
