# Batch 0 合同补充 02：显式演唱意图与高级模式受限控制

> 原因：在准备 Batch 2 接线时发现，当前 `MusicGenerationRequest v2` 没有显式演唱意图，也没有高级模式受限参数容器。直接进入 Batch 1 会迫使本地编译器从自然语言猜 vocal/instrumental/restrained，或丢弃现有高级界面的 BPM/key/steps/guidance，违反本地权威枚举和主计划。  
> 时点：新合同尚未进入生产代码/发布，允许在保持 `2.0.0/1.0.0` 的情况下修正，不建立兼容层。  
> 执行范围仍仅 ADR/schema/fixture/Ajv tests；不得改生产 Rust/TS/UI/MCP/worker/audio。

## 1. 显式 `vocal_performance`

### 1.1 Request

`MusicGenerationRequest v2` 新增必填 `vocal_performance`，调用方必须从受限本地选项传入，不能由 description、lyrics、mood 或 Prompt Writer 推断：

```json
{
  "presence": "lead_vocal",
  "delivery": "restrained",
  "foreground_priority": "high"
}
```

字段：

- `presence`: `instrumental | lead_vocal | lead_duet`；
- `delivery`: vocal 时为 `restrained | intimate | breathy | clear | powerful | belting`，instrumental 时必须 `null`；
- `foreground_priority`: vocal 时为 `low | medium | high`，instrumental 时必须 `none`；
- object `additionalProperties:false`；全部字段 required。

### 1.2 Intent

`ArrangementIntent v1.vocal_performance` 使用完全相同的 shape/conditional。normalized intent 必须逐字段复制已验证的本地选择；编译器不得从文本覆盖它。

`delivery=restrained/intimate/breathy` 与 `density_profile_id` 无推导关系。Batch 0 tests 至少证明：

- restrained + balanced 合法；
- powerful/belting + intentional minimal（expert + reason）合法；
- instrumental + delivery string 拒绝；
- vocal + delivery null/priority none 拒绝；
- 调整 delivery 不要求/触发 density 改变。

歌词仍是独立文本字段；instrumental flag/presence 决定是否发声，不能通过歌词内容推断。允许 instrumental 请求保留歌词文本作为创作资料，但 worker 必须以显式 presence/内部 instrumental 参数为准。

## 2. `advanced_controls`

`MusicGenerationRequest v2` 新增必填 `advanced_controls`：

- `product_mode=simple|expert`：必须 `null`；
- `product_mode=advanced`：必须为以下严格对象；
- 不能改变 `quality_policy=arrangement_guarded`、`render_scope=full_song`、`render_target=null`、`density_profile_id=balanced-v1`；
- 不包含 seed/attempt/candidate、instrument layer、model、worker、path、URL、command、SFZ 或任意 instrument ID。

对象字段全部 required、`additionalProperties:false`：

```json
{
  "steps": 64,
  "guidance_milli": 8000,
  "bpm": 112,
  "key_signature": { "tonic": "D", "mode": "minor" },
  "time_signature": { "numerator": 4, "denominator": 4 },
  "lm_thinking": true
}
```

约束：

- `steps`: integer 1..200；
- `guidance_milli`: integer 0..30000；这是 0.001 固定点，避免跨语言 float/canonical hash 歧义，内部映射为 `/1000.0`；
- `bpm`: integer 30..300 或 null（null=profile/compiler default）；
- `key_signature`: null 或严格对象：
  - `tonic`: `C | C# | Db | D | D# | Eb | E | F | F# | Gb | G | G# | Ab | A | A# | Bb | B`；
  - `mode`: `major | minor`；
- `time_signature`: strict object，`numerator` integer 1..16，`denominator` 只允许 2/4/8/16；
- `lm_thinking`: boolean；若 request 的 vocal presence 不是 instrumental，则必须 true；instrumental 可 true/false。

说明：

- seed 不再由高级用户控制；“再生成一个”由本地 application 生成新 seed/attempt，重试保持原值；
- 旧 `structure` 字符串不进入新外部合同，使用结构化 time signature；
- 旧 `instrumentLayer` toggle 不进入新权威合同，route resolver/arranger 决定可执行路线；
- advanced controls 影响内部 render params 和 fingerprint，但不能降低 arrangement quality contract；
- simple/expert 的 defaults 由本地、版本化 compiler/profile 产生；Prompt Writer 不决定它们。

## 3. Aggregate 与一致性

- `MusicDesignPlan v2` 通过嵌套 request 自动携带新字段；无需在 ArrangementIntent 重复 advanced controls；
- canonical fixture 的 request 与 aggregate request 完全一致；request 与 intent vocal_performance 完全一致；
- fixture 当前为 expert candidate-only，因此 `advanced_controls:null`；
- 新增至少一个 advanced request Ajv positive fixture/case；不必新增第二个大 aggregate fixture；
- ADR 冻结 Batch 1 semantic validator 必须核对 request/intent vocal 一致，并把 advanced controls/compiler defaults 纳入 stored canonical fingerprint。

## 4. Prompt Writer 与模式边界

ADR 明确专家流程顺序：

1. 用户在本地选择 style/profile、vocal performance、quality policy、render scope/target；
2. 本地 ModelPack admission；
3. Prompt Writer 联网仅接用户文本并返回 prompt/lyrics；
4. application 以步骤 1 的受限值 + 步骤 3 的文本构造 v2 request；
5. Prompt Writer 不能返回/覆盖 vocal performance、advanced controls、BPM/key/steps/guidance/LM、seed、route 或质量状态。

高级模式不调用 Prompt Writer；simple 也不联网。

## 5. 必须修改

- `docs/adr/ADR-011-music-arrangement-quality-v2-contract.md`
- `schemas/music/music-generation-request.v2.schema.json`
- `schemas/music/arrangement-intent.v1.schema.json`
- `tests/fixtures/music/pop-arrangement-contracts-v2.minimal.json`
- `tests/js/pop-arrangement-contracts-batch0.test.mjs`
- 仅核对 `music-design-plan.v2.schema.json` 的 nested refs；无必要不改。

不得修改 Batch 1 Rust；Batch 1 Agent在本补充独立复验通过前只做只读设计。

## 6. Ajv 测试

至少增加：

- request 缺 vocal、unknown vocal field、instrumental/vocal conditional 正反例；
- intent 相同正反例；
- simple/expert advanced_controls 非 null 拒绝；advanced null/缺失拒绝；
- advanced 合法对象，所有数值边界/非整数/unknown field；
- advanced candidate/minimal/section/layer 仍拒绝；
- advanced `lm_thinking=false` + vocal 拒绝，instrumental 可 false；
- seed、structure string、instrumentLayer、model/path/worker 等不能塞入 advanced controls；
- fixture request↔intent vocal equality、request↔aggregate equality；
- restrained+balanced 与 belting+minimal 两轴正交。

## 7. 验证

```powershell
node --test tests/js/pop-arrangement-contracts-batch0.test.mjs
npm.cmd run check:workspace
npm.cmd test
node tools/schema/verify-music-quality-schemas.mjs
git diff --check -- docs/adr schemas/music tests/js tests/fixtures
```

另以独立 inline Ajv2020 strict/allErrors 做组合矩阵。完成后由同一独立 Batch 0 审查 Agent复验，要求 P0/P1/P2=0。
