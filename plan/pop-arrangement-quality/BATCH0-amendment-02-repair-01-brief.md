# Batch 0 Amendment 02 返修 01：MusicalForm 单一事实投影

> 独立审查：P0=0 / P1=1 / P2=0 / FAIL。  
> 只修本 P1，不扩大字段或触碰生产代码。

## 问题

Advanced request 允许 denominator=16，但 `MusicDesignPlan v2.musical_form.time_signature` 不能表示；同时 ADR 未冻结 request vocal/advanced controls 到 aggregate musical form 的确定性映射，允许合法 schema 组合出现 instrumental/BPM/key/time 的双事实冲突。

## 必修

1. `music-design-plan.v2.schema.json` 的 time signature pattern 改为与 amendment-02 对齐：numerator 1..16，denominator `2|4|8|16`。新 v2 尚未发布，不保留 denominator=1 的旧误范围：

```regex
^(?:[1-9]|1[0-6])/(?:2|4|8|16)$
```

2. ADR 冻结 Batch 1 deterministic projection：

- `musical_form.instrumental == (request.vocal_performance.presence == instrumental)`；
- request 与 intent vocal performance 逐字段相等；
- advanced `bpm != null` => `bpm_start == bpm_end == bpm`；
- advanced `key_signature != null` => `key_center` 使用 canonical `<tonic> <mode>`；
- advanced time signature => canonical `<numerator>/<denominator>`；
- advanced null BPM/key 与 simple/expert defaults 由版本化 compiler 解析后写入 musical form；resolved defaults 纳入 fingerprint；
- steps/guidance/LM 不重复进 musical form，但保留在 request/内部 projection 并进入 fingerprint；
- 任一 aggregate mismatch 由 Batch 1 semantic validator 拒绝，不能以 musical form 覆盖 request 或静默修正调用方 payload。

3. Batch 0 tests：

- standalone DesignPlan musical form 接受 4/16，拒绝 denominator 1/3/32、numerator 0/17；
- 构造小型 advanced aggregate（可 clone canonical fixture）使用 vocal、BPM=200、D# major、7/16，并让 request/intent/form 对齐，Ajv valid；
- 测试内显式 projection assertion；另构造 instrumental/form false 与 BPM/key/time mismatch，确认 schema 可能 valid但 contract semantic helper/assertion 判 mismatch，并醒目标注由 Batch 1 validator负责；不要虚假断言 Ajv 会拒绝动态不等；
- 原 17 项和所有 P1/P2回归继续通过。

## 范围

- ADR-011
- `schemas/music/music-design-plan.v2.schema.json`
- Batch 0 fixture（如无必要不改）
- Batch 0 Ajv test

不得改 request/intent 既有已通过条件，除非修复直接需要；不得改 Rust/UI/MCP/worker。

## 验证

重复专项、独立 inline Ajv、workspace check、全量 npm test、schema verifier、scoped diff check。完成后交同一独立审查 Agent复验至 P0/P1/P2=0。
