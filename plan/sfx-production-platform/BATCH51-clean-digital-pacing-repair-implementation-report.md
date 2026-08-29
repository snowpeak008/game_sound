# Batch 51 — 清晰数字单条节奏修复实施报告

状态：`single_targeted_repair_ready_pending_human`。

## 1. 输入证据

Batch 50 人工已经明确通过 `clean_digital` 的功能清晰、因果顺畅、主题独立和舒适度，仅在重复适用和产品可用上选择 uncertain，原因为：`声音太短，太快`。

因此本批不得重做声音身份，也不得要求用户重验另外三条已通过锚点。

## 2. 修复范围

严格保留：

- 单次低调制双算子 FM；
- carrier `684 Hz`；
- modulator ratio `1.503`；
- modulation index 起点 `0.72`；
- 一个主要 onset；
- 原有轻微双声道 detune；
- 无扫描、无旋律、无第二个装饰动作。

只修改：

- 合成主体从 `285 ms` 延长到 `430 ms`；
- 总文件从 `400 ms` 延长到 `560 ms`；
- 有效发声从 `200 ms` 提升到 `370 ms`；
- amplitude decay 放慢，使确认主体能够被完整感知。

该有效发声接近 Batch 50 开源参考的 `394.1 ms` 中位数，但参考范围不自动批准听感。

## 3. 自动门禁

- 候选：`1/1`；
- 48 kHz stereo PCM24；
- byte-stable；
- sample peak `-7.72 dBFS`；
- DC offset `-0.0000673`；
- onset count `1`；
- technical gate `PASS`；
- automatic qualification `false`；
- 本批之后 retry budget `0`。

## 4. 人工边界

本次只需听一条并回答：

1. 速度是否合适；
2. 是否适合重复；
3. 是否可以用于产品。

不重问功能、逻辑、独立性和舒适度，因为这些维度没有被修复改动推翻。三项全通过时备注可空；存在负面或 uncertain 时必须说明原因。

## 5. 验收入口

目录：`outputs/sfx-batch51/clean-digital-pacing-repair-v1/`。

页面：`http://127.0.0.1:8792/review.html`。

