# Batch 85：模型生成 SFX Round A2 执行与匿名试听报告

日期：2026-08-25

## 当前结论

Batch 84 的两份真实人工响应已经严格绑定、解码并按预登记 A1 停止规则判定：

- SA3 Small-SFX post-trained：UI `systematicWrongClass=4/4`，magic `3/4`，两个 scope 均 `stop_after_a1`；
- SA3 Medium post-trained：UI 与 magic 均为 `systematicWrongClass=2/4`，未达到 3/4 停止线，进入对称 A2；
- Medium 在 A1 只有 UI `select` 一条满足当前 high-quality 谓词，magic 为 0/4；进入 A2 不是质量通过，只是避免用单 seed 偶然性提前淘汰。

A2 只使用 Medium 的每任务预登记 trial-2 seed，共 UI 4 条、magic 4 条。实际 8/8 technical complete、0 failed、0 retry、0 补抽、0 Prompt 改写。Small-SFX 未进入 A2，没有生成任何 Small-SFX A2 音频。

匿名人工页曾在 `http://127.0.0.1:8811/` 提供：

- UI：`http://127.0.0.1:8811/ui/`；
- magic：`http://127.0.0.1:8811/magic/`。

每个 scope 恰好 4 条，每条只要求完整播放至少一次；每次点击只播放一遍，之后可手动任意重听，没有 N 次连续播放门槛。两份 response 已真实保存并严格解码，8811 已关闭。

## A2 人工结论

- UI response raw SHA：`37001a3e31b448cda48c18e14d7e07506f15de2f38effc4d703a9024788f80a8`；
- magic response raw SHA：`9ca26f04f7bfc8e8a56f8789566c5804d703a031d2126e95a5c7b7fd2a316d1c`；
- post-review adjudication raw SHA：`fcf8cb5cf3c582768047978a9e7d5f7e5fd747953596dc4c579bcffa52b864b7`；
- A2 唯一人工高质量谓词：UI `0/4`，magic `0/4`；Round A 合并后 UI `1/8`，magic `0/8`；没有任何质量资格。

UI 原始结论依次为：

1. `select`：`solid/high`，事件/因果/主题为 true，但舒适、生产可用、单一连续对象为 false，原文“音量太小”；
2. `dismiss`：`marginal/high`，舒适/重复适用/生产可用为 false，原文“有大量的杂音掺杂在其中”；
3. `confirm`：`marginal/high`，主题/舒适/重复适用/生产可用为 false，原文“有尖锐的杂音在其中”；
4. `error`：`marginal/high`，主题/舒适/重复适用/生产可用为 false，原文“被大量杂音干扰了结果”。

magic 原始结论依次为：

1. `charge_release_impact`：`solid/high`，六维除生产可用外为 true，但阶段顺序与终态转换为 false，原文“缺少了命中阶段的声音”；
2. `launch_travel_impact`：`reject/high`，六维与四个 magic 字段全部 false，原文“只有发射，没有飞行，命中 的声音”；
3. `activation_sustain_collapse`：`reject/high`，六维与四个 magic 字段全部 false，原文“一串尖锐的噪声”；
4. `summon_materialize_decay`：`reject/high`，六维与四个 magic 字段全部 false，原文“有尖锐的噪声，像是两块瓷片在刮碰，没有符文召唤的感觉，没有实体化的感觉，也没有消散的声音，这些内容太抽象了，很难实际听出来”。

Round A 只有 UI `select` 出现 A1=true/A2=false 的跨 seed 冲突。按预登记动态 cutoff，两个 scope 都只有 Medium 一个 A1 survivor，因此它在 UI 因冲突且分数达到 cutoff、在 magic 因分数达到零 cutoff 进入 Round B。该动作只用于继续测稳定性，不是人耳通过。

## A1 证据与授权边界

- UI response raw SHA：`0e5a2648871d641d46a322f538a12551e32ce76ee096c4c2c7857c87768a6a2f`；
- magic response raw SHA：`f51394cc60ff11928e76c175e292885ec28938eadf2428d5f2e5dc3e408c5c7b`；
- post-review adjudication raw SHA：`601814f0fd9750890b8c759174f44226e4d7e0574e977d9bbd842f9c18398d27`；
- authority 仅允许列出的 Medium/provider-scope 进入 A2；training、qualification、production 均为 false。

A1 的主要人工事实没有被平均化：Small-SFX 多数被明确评价为“全是电子杂音”；Medium 也大多不合格，具体包括音量过小、强杂音、尖锐电子音、缺少命中或技能材质不清。A2 的目的只是测试这些结果是否是 seed 偶然性，不能把技术成功当成听感改善。

## A2 一次性执行

- run plan raw SHA：`410378a131347e19b7b954ef87150f40c4cec240b1bc6e13657822acbbaa28a0`；
- execution manifest raw SHA：`bde9fd8159759eaba961e6ca127df3f2968794d823909bbc6f66352e8c52c6c1`；
- runner raw SHA：`9824fcba0bd49dd333df0ab68c5c4212eb4774e8a55d619051a7f69c80e3c004`；
- frozen model SHA：`48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5`；
- frozen T5 SHA：`9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3`；
- A2 runtime closure SHA：`8bf4df8effe20d7ef13bfd3b7e1f0f579b907549b9ff0d0110b17f3846fe9fb0`。

8 条 delivery-final WAV SHA 依次为：

1. select：`103fac261236fa931aacec870e1d0c1538c94f1c01af0da20a7c5239894d937c`；
2. dismiss：`f0f37a166a01de9ffdf79cb6d5f8d7e748b85aef8d2a235382393457928c5ea1`；
3. confirm：`f1680a44cc1858ef4df4ebda8eb5c772fc14235d4326ed2b012c6c067a217a5a`；
4. error：`198afae71451e0c9b74ee36aa87454e79ad3089df683e101d99248c9b00f3ca3`；
5. charge-release-impact：`063f60e650614cff2f20c2abce116572a360d95503f9beb70ef940546cc2f869`；
6. launch-travel-impact：`0fa8e172915ef7ce2e91ec0acd935739f503c80c91c2742ca714d10fd2d4e803`；
7. activation-sustain-collapse：`763c4357141d6709000cb4c8caff393840e2e86499627783fe1e10d951e4e262`；
8. summon-materialize-decay：`ae9cb9af5f723f7a151d070317175cee3c65c8eaec19d5503cb3e05d252f8f6d`。

## 匿名交付闭包

- delivery manifest raw SHA：`1cc0438eee1f99507259843279eb50b4ea6f79ea3cf7684aeed4c5471bd3aeb6`；
- UI public raw/canonical SHA：`9c0d236842b47fdd7eba9dbcb122295d13b37da25d1343400fcf8d3e7d507ac5` / `8242bf272f88bde9ad1fb3a982ab9150bf4089d99c27e6ed4f4475a0ac02b3a7`；
- magic public raw/canonical SHA：`6281d3dfd0f91a0c1b9d80641b31574a336f17c4e892f8489d1a51e7c2c4a2bb` / `b2b761db41892ea1307955fa5fe495f8e504f153140f4d14c06fa688a79dbc17`；
- builder raw SHA：`86b37fa2812e1ab9a824a9041f26afa966a099e20e15c5698cc72285430c1479`；
- server raw SHA：`7466609f161305bc1dd28c7e60018c305f9336f276bbbe37ed86dcdd024633d0`；
- page raw SHA：`9895bbcea544c852a9cf92f5e49e3ca4c7d15d49f30a4e5fd44f2a79803bb417`。

public 只显示 task、成功标准和 blind item，不包含 provider/model/prompt/seed。sealed control 绑定 exact slot/result/model/runtime/prompt/seed/native/final WAV；outer package 绑定 public、sealed 与 nonce。服务启动时加载并验证 4+4 固定分母，GET 只返回内存中的已验证页面/manifest/WAV，POST 前复查磁盘 authority，响应 strict decode、schema、顺序、hash、scope、playback、原始 notes 并 write-once 持久化。

## 验证

- focused Python（A1 adjudication、A1 manual replay regression、A2 runner、A2 review）：11/11；
- focused Node（Batch 80 benchmark + Batch 81 formulas/contracts）：19/19；
- review page module JavaScript syntax：通过；
- 保存后 strict UTF-8、duplicate-key、schema、authority、顺序、WAV SHA、播放证据与原文 roundtrip：通过；
- HTTP UI public raw SHA 与 context：一致；
- HTTP 首条 UI WAV SHA 与 public envelope：一致；
- 8811 listener 已在两组提交完成后关闭并确认无监听；
- 临时 `node_modules` junction 已删除，D 盘依赖目标未改动。

## 下一步

1. 已按 post-review adjudication 仅让 Medium 的 UI/magic 两个 scope 进入 Round B；
2. Round B 固定每任务 trial 3/4/5，不补 seed、不换 Prompt、不新增模型；
3. Round B 人耳结论完成前不下载 base、不训练 adapter；
4. qualification 与 production 继续为 false。
