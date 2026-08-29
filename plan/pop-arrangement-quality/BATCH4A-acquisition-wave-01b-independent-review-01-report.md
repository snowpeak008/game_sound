# Batch 4A 获取 Wave 01B：第一次独立复验报告

> 日期：2026-08-10  
> Reviewer：不同于实现者的 Codex 5.6 Terra（max）子 Agent  
> 性质：只读复验；0 网络、0 素材准入、0 仓库写入  
> 最终裁决：**FAIL（P0=0，P1=1，P2=1）**

## 1. 裁决边界

本轮独立复验重新读取了根规则、Batch 4A/Wave 01A 合同、Wave 01B 任务书、三份 amendment、实现报告、当前 inspector/schema/tests 与六份 proposal。Reviewer 没有修改仓库，没有打开 retained partial 内容，没有运行模型、GPU、音频、worker 或 sfizz。

六个 frozen ZIP 的路径身份、bytes 和 SHA-256 均匹配；六份 proposal 仍全部 `blocked_*`、`canonical_runtime_subset=null`，registry 仍为 18 sources 且 enabled/acquired/ready/pins 均为 0。因此本报告不认定存在素材准入绕过，但证据闭包与 central-directory 审计统计尚不可信，不能 PASS。

## 2. P1：Virtuosity 的 FLAC 引用关系被遗漏

Virtuosity proposal 列出 3,390 个 `unsupported_runtime_dependency` FLAC，但每一项的 `referenced_by` 都是空数组。独立只读 lexical replay 从实际 ZIP 复现了 3,462 个静态 `.flac` sample token，唯一映射到全部 3,390 个实际 FLAC entry，未匹配为 0。

最短真实链为：

```text
Programs/01-basic-kit.sfz:44
  #include "mappings/kickmic_basic.sfz"
Programs/mappings/kickmic_basic.sfz:11
  #include "mappings/kickmic/kick_snoff_map.sfz"
Programs/mappings/kickmic/kick_snoff_map.sfz:3
  sample=../Samples/kickmic/kick/kickmic_kick_snoff_vl1_rr1.flac
```

目标 `Samples/kickmic/kick/kickmic_kick_snoff_vl1_rr1.flac` 确在 central directory 中，bytes 为 86,292；proposal 的 path/hash/bytes 正确，但关系为空。

根因不是受限 SFZ parser 应继续执行未知语法。parser 在 `label_cc1`、`<master>` 等未支持语义处立即 fail-closed 是正确行为。问题在于 `archive_subset_wave01b.py` 的 unsupported dependency 关系只来源于已经成功进入 `sfz_closure.references` 的 parser 结果；前序语法阻断后，后面的真实 non-WAV 静态关系完全消失。

这违反 Wave 01B 任务书 §7.1 的 sample closure 和 §7.3 的 `path/hash/bytes/reference relation/stable blocker`。当前 schema 允许空 `referenced_by`，semantic validator 也没有从 archive 文本反向证明关系闭合。独立 tiny fixture 将真实 FLAC relation 清空、重算 proposal identity 后仍被 validator 接受。

### 2.1 不属于本 finding 的边界

- 不得放宽受限 SFZ runtime parser，也不得把 raw token 伪装成 parser verified；
- Virtuosity 另有 540 个 `sample.header` blocker，顶层保持 `blocked_archive` 是正确的；
- `blocked_archive` 的优先级不会消除 FLAC 关系证据必须完整的要求。

## 3. P2：raw central-directory 统计被 accepted 统计偷换

case/NFC/exact duplicate/path-kind collision，以及 invalid directory metadata 分支，会记录 blocker 后在建立 `records/directories` 前 `continue`。proposal 随后以 `len(records)` 和 `len(directories)` 填写 `non_directory_entry_count`、`directory_entry_count`，因此被拒绝的 raw central member 从计数、compressed/unpacked/max-depth 累积与 accepted 分类中同时消失。

独立 tiny matrix 均能通过当前 schema/semantic，但报告不闭合：

- duplicate/case/NFC regular：raw 5，reported non-dir/classified 4；
- file-vs-directory normalized collision：raw 5，reported non-dir 4；
- duplicate/case directory：raw 5，reported dir 1、non-dir 3；
- nonzero-body、CRC、symlink/special directory：raw 4，reported dir 0、non-dir 3；
- 对照的 regular symlink entry 则 raw/non-dir/classified 都为 4，证明缺口限定在 pre-record rejection。

hard-reject 且不产 proposal 的 NUL/unsafe path/超预算不属于“错误 proposal 假闭合”；regular entry 在建 record 后被判 forbidden 也会保留分类。缺陷范围是“会产 blocked proposal、但在 acceptance 前丢弃的 central member”。所有复现仍为 `blocked_archive`、subset 为 null，故定为 P2 而非准入绕过。

## 4. 已独立确认通过的边界

- 六 ZIP 合计 2,776,496,115 bytes，逐项 SHA-256 与 frozen manifest 匹配；
- retained partial 只做 `lstat` 元数据检查，未打开；
- root layout、license entry hash、ancillary 分类、Swirly 58 个 sidecar/0 unpaired、WAV/FLAC/forbidden 分布与 proposal 相符；
- 六份 proposal 当前字节、hash 与重复运行保持幂等；
- 50 并发 tiny fixture 为 1 次首写、49 次 idempotent，无 partial 变化；
- registry 18/0/0/0/pins0，vendor 883 files/100 directories；
- Batch4A Python、Wave01/Wave01B Python、Node 定向、workspace check、全量 npm 与 scoped diff 均通过；仅保留既有 Windows symlink privilege skips。

## 5. 裁决与后续

Wave 01B 当前为 **FAIL**。原实现 Agent 必须按独立 Repair-01 任务书完成：

1. 增加 bounded、evidence-only 的 raw/unverified non-WAV 静态引用闭包，同时保留 runtime parser fail-closed；
2. 分离 raw、accepted、rejected central-directory 统计并补反向 semantic closure；
3. 重新生成恰好六份 blocked proposal，保持 subset null、registry/vendor/ZIP/partial 零改动；
4. 交回同一 Reviewer 第二次只读复验。任何 P0/P1/P2 仍存在均不得进入后续准入。

