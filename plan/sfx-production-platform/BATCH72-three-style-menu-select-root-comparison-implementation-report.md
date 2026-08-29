# Batch 72：菜单选择三种独立根音效比较实施报告

日期：2026-08-23

## 当前结论

用户明确要求生成几个风格并亲自验收，以验证 Batch 71 之后是否真的形成音效设计增强。本轮对同一
`menu_item_selected / select` 事件制作三条根候选；它们不是同一载波的音高、EQ、cutoff、响度或
包络变体，而是三套独立因果架构：

1. `polymer_dimple`：双稳态聚合物薄膜越过微型势垒并在同一机械状态中阻尼落稳；
2. `porcelain_point`：带限触点把能量连续传入同一高阻尼瓷片，再由非整数板模态短促衰减；
3. `raster_logic`：Gray-code 地址边沿驱动开关电容状态，连续转入同一单元的锁存耗散。

三条都通过 Rust machine preflight、causal phase legibility 与 causal radiation，现只获得一次严格
人工比较的资格。没有任何候选获得锚点、支持事件、生产 cell 或商业资格。

## 为什么这不是 Batch 71 的参数重试

Batch 71 的 `chip_retro` 普通电子脉冲已经被人工高置信度否决。本轮没有读取或切片该 WAV，也没有
继续使用它的有限谐波脉冲通道、四位量化包络或单相普通电子哔声架构。三条 renderer 位于独立
Rust 模块，具有不同的 source SHA、score SHA、WAV SHA、相位 helper、状态模型和 causal registry
identity。`raster_logic` 新增 `switched_circuit_state` score source kind，明确禁止伪装成旧的
`band_limited_harmonic`。

机器层的 source-hash 唯一性只证明执行与登记的具体源码闭合；声音是否真的独立、是否好听，仍由
本次人工六维判断和三组 `independent / same_family_minor_variant / uncertain` 关系判断决定。

## 根流程修复

- 将 score architecture audit 抽成 root 与 expansion 共用门禁，连续 transfer 必须保持同一
  `state_model_id`；
- 冻结 Batch 71 使用的历史 causal registry 原始 bytes，Batch 72 使用独立 supplement，SHA 为
  `7940bcb33ff58fa3aa9079ab25d6e3ecc42f689722ded1085476b09d851cd134`；
- root target 从 Batch 71 单例泛化为四个显式 registration tuple，仍保留旧 `registered()` 兼容；
- 三条分别由既有单根 Rust pack 构建，再由 comparison envelope 只读聚合；外包不能接收裸 WAV；
- 新页面逐条保存六维、quality tier、confidence 与原始 notes，并保存三组同族关系；
- 人工响应逐条绑定 package、score、WAV、preflight 与 root target，外层再绑定固定顺序的 comparison
  package；始终 `productionQualificationGranted=false`；
- 保存端拒绝重复 JSON key、重复提交、非法 token/time、部分提交与 notes 归一化，使用唯一同目录
  临时文件、flush/fsync/replace；启动时复核顶层/子包 manifest、score、receipt 与 WAV 磁盘哈希。

## 身份闭包

外层 comparison：

- package ID：`system_root_comparison_2ef5e9ab902af0a6`；
- package SHA-256：`2ef5e9ab902af0a668852af9e8ae90612ba593869ae766f8741c9430d3ebdbde`；
- Rust manifest raw SHA-256：`d76ce245231c36089249b392e2828988c935ed2103bc310784060b1175406bae`；
- public manifest raw SHA-256：`7b377f55eb59933e117cddb30b1f5f2ab649d144b4467a0faa82146294c69cd1`；
- reference audio included：false；rejected reference used：false；production reachable：false。

| 候选 | root package SHA | score SHA | WAV SHA | preflight SHA | engine source SHA |
|---|---|---|---|---|---|
| 柔毡陷扣 | `5a495163360f6dee87eab5d4cdbe35af2c238a6381970adb0092b1478172b16e` | `205f54f0c1207b81928867386a7df6dddaf54e8049551e1636139e2ae956ae0d` | `8e8ab1e1d30be958f9ff14e506985246009f5a18773b144b90d1aacf92b7c5ec` | `1d914ad15d391a03903e9f37fd5319ad6b5a81a49f9bf9c9ba20406144e2abfa` | `a1206b9535e4a377c1be7b84dce5fe9121ea6faf38943e8c7e6040886bd57bcd` |
| 瓷点轻触 | `476022b2e3456f6c3b2f9276069bbd9405fee773c48d0ee6ce49bfc766a9d9f4` | `c4dd8c2cbcfe823b7f3b94877d21f9a93d858e5163e8a4654639dd46ee6d9e8e` | `86ab13e433ff14e48e6e1312ce9f2361feec344af928bf9a9d8890a9e87ddbff` | `e083a99389bfdf795a9e0a6f5fa91bb8535a68f9309be854253921915bf538a0` | `efc4e41dc36eabf46e540fc62672d6f09e5a05847a2443e15f43aa22bdf5a7dd` |
| 栅格逻辑 | `5cf1d27962153f8c101eef1342adc0889491665c8ba683fbccb52746c623c932` | `c10e0a2a8def6a9c9c249f500a5b384491b990c2145f67d26b55f90d0e3b316d` | `4bb041aa48d292d043a0eba8afefa53d2b9909d743df3adc2c7d6b4b4a9b735f` | `5d8cc57d725ef709b07a0c8c6f66613220ac8a6abd625c78a6f6c777bdefbe2a` | `57f748346f2219c23feaf2e88bf6f1983850bae4ae7799bc6e50131ca4639e71` |

## 机器余量

- 聚合物：active 60 ms；phase energy 1000‰；HP300 energy 322‰；crest 14.223 dB；
- 瓷点：active 80 ms；contact/settle energy 303‰/697‰；settle active 70 ms；HP300 894‰；
  crest 11.565 dB；
- 栅格：active 45 ms；address/latch energy 115‰/885‰；HP300 867‰；crest 14.825 dB。

瓷点最初 settle energy 只有 651‰、几乎贴着 650‰ 门槛；最终没有降低门槛、延长尾音或降低阻尼，
而是收紧接触期间的板面直达辐射，使同一状态释放后的 settle 达到 697‰。

## 当前人工边界

试听服务使用 `http://127.0.0.1:8805/`。提交前 `human_review_required_now=true`，三个主题的
supported inventory 均为空。提交后必须严格解码并按每条六维、tier、confidence、原始文字及三组
同族关系判定；任何机器 PASS 都不能覆盖人工 reject/marginal，也不能把“同一家族小变体”解释成
独立设计。完成验收后关闭 8805，不自动生成下一轮。

## 验证

- focused Rust Batch 72：5 passed；Batch 71 compatibility：4 passed；
- focused Python comparison + Batch 71：12 passed；完整相关保存服务回归：30 passed；
- focused Node Batch 72、Batch 71、event-score 与 causal registry：16 passed；历史 Node 另有
  13 passed、4 项因当前工作树缺 Batch 52/65/66/69 ignored WAV 无法完成文件校验，未出现断言失败；
- example build/run、JSON schemas、PCM24/WAV raw hash、canonical package hash：PASS；
- `cargo fmt --all -- --check`、application/workspace check、workspace manifest check、diff check：PASS。

全量 lib-test 在当前委派工作树会因 12 个历史 ignored WAV fixture 缺失而无法编译；这些文件属于
Batch 21/22/25/31/37/39 历史输出，不是 Batch 72 产物，未为追求绿灯而伪造或覆盖。
