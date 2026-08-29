# Batch 84：模型生成 SFX Round A1 执行与匿名试听报告

日期：2026-08-25

## 当前结论

用户已授权开始执行“先比较现成模型、暂不训练”的路线。本批只运行本地既有的两个 post-trained checkpoint：

- `sa3_medium_post_trained`；
- `sa3_small_sfx_post_trained`。

Round A1 的冻结分母为两个独立 scope、每个 scope 4 个任务、每个模型每任务 1 个预登记 seed，共 16 个槽。实际结果为：

- technical complete：16/16；
- failed non-retryable：0/16；
- hidden retry：0；
- 新 seed、补抽候选、听后改 Prompt：0；
- base checkpoint 下载：0；
- LoRA/full fine-tune：0；
- qualification / production authority：均为 false。

机器只证明生成与文件闭包完整，没有判断语义、听感或商用品质。随后两份 V3 人工响应已真实保存并严格解码：UI raw SHA 为 `0e5a2648871d641d46a322f538a12551e32ce76ee096c4c2c7857c87768a6a2f`，magic raw SHA 为 `f51394cc60ff11928e76c175e292885ec28938eadf2428d5f2e5dc3e408c5c7b`。A1 判定不使用旧稿误写的 `3/4 humanHighQualityPass` 晋级线，而按权威计划的 `3/4 unresolvedRuntimeOrNoSignal` 或 `3/4 systematicWrongClass` 停止线：Small-SFX 在 UI 为 4/4 systematic wrong class、magic 为 3/4，两个 scope 均停止；Medium 在 UI/magic 均为 2/4，未达到停止线，进入对称 A2。该结论不表示 Medium 已通过质量资格。

## 授权边界与模型范围

本轮授权解释为执行开发计划中的现成模型 Round A1，而不是训练自己的模型。相同 bytes 的历史 Woosh Flow v1.0.0、旧 MOSS closure、DFlow 和 TangoFlux 均未重新下载或生成；其既有停止/负证据不因换 Prompt 被覆盖。

两个实际 checkpoint 的独立预检结果：

| provider | model SHA-256 | runtime closure SHA-256 |
| --- | --- | --- |
| SA3 Medium post-trained | `48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5` | `a7d5637bd074f0651e435de6d497ce96263a74e6530aa7092f7a3c6a437bf084` |
| SA3 Small-SFX post-trained | `ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515` | `e2dfeffd4c35ea336a5c6b72e2ddcd90bace6b231847e099335baf6205ff4669` |

两者共用的 T5Gemma SHA-256 为 `9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3`。推理在本地 CUDA 上离线执行；Medium/Small 各自在同一进程内只加载一次。

## 固定分母

UI scope：

1. `select`；
2. `dismiss`（关闭临时层，不是 application exit/logout）；
3. `confirm`；
4. `error`。

魔法 scope：

1. `charge_release_impact`；
2. `launch_travel_impact`；
3. `activation_sustain_collapse`；
4. `summon_materialize_decay`。

每个任务分别由 Medium 和 Small-SFX 生成一条 A1 trial-1。Prompt、duration、seed、8 steps、CFG 1.0 与 provider identity 均来自 Batch 82 的冻结 projection；本批没有临场改写。

## 一次性执行与三阶段身份

每槽在首次 inference 调用前依次写入 `request.json`、`attempt.prepared.json`、durable `inference-start-record.json` 和 `attempt.inference-started.json`。推理开始后无论成功或失败都不得 retry。16 条均成功并写入 `attempt.succeeded.json`；没有 `error.json` 或第二 attempt。

每条结果分别冻结：

- `model-native-44100.wav`：官方 wrapper 的 44.1 kHz stereo 输出，在 worker 首次 44.1→48 kHz resample 输入处捕获；
- `delivery-final.raw.wav`：确定性重采样后的 48 kHz stereo PCM24 mastering 输入；
- `delivery-final.wav`：透明 `general_transparent` profile 后的 48 kHz stereo PCM24 人工试听对象。

原有冻结 worker bytes 未改写；native capture 由 Batch 84 runner 的外围拦截完成。mastering 只允许既有透明过滤、边界 fade 与 attenuation-only peak cap，不得制造事件结构。

## 匿名试听闭包

试听包分成 UI 与 magic 两个独立 8-item session：

- 每个 task 的两个模型候选由 session nonce 确定性排序；
- public envelope 不包含 provider/model/prompt/seed/slot/runtime identity；
- sealed control 保存 blind item 到 exact result/model/seed/WAV 的映射；
- outer package 同时绑定 public canonical SHA、sealed canonical/raw SHA 与 session nonce SHA；
- 页面先用 WebCrypto 复核 public/outer/audio raw SHA，再允许播放；
- UI 每条要求一次单播 + 8 次定时重复，magic 每条要求一次单播 + 3 次定时重复；
- 人工响应保存六个通用字段、四个 scope 字段、quality tier、confidence 和不 trim 的原始 notes；
- 保存端 strict UTF-8/duplicate-key/schema/denominator/hash/playback interval 校验，write-once 原子落盘；
- 服务启动后缓存已验页面、public/outer 和 16 条 WAV；磁盘 authority 漂移时 POST fail closed，control 目录从不通过 HTTP 暴露。

用户先取消连续播放次数限制，随后进一步澄清：播放按钮每次只播放一遍，但可以在播放结束后由人工任意重复点击；不是“必须播放 N 次”，也不是“只能播放恰好一次”。V1 和 V2 的 UI/magic 均无 `human-response.json` 或临时文件，因此两次替换都发生在零人工响应状态，没有答案丢失或迁移。最终 V3 replacement 保留 16 条 exact WAV、blind ID 和匿名顺序，不重新生成音频，只把 playback protocol 冻结为 `manual_single_play_replay_unbounded_v1`：至少完整播放 1 次即可提交，允许任意手动重听，不存在定时/连续重复要求，实际完成次数只作审计且不参与质量通过判定。历史 A1 服务曾为 `127.0.0.1:8810`、PID `31892`；两份 V3 response 保存后已关闭，端口不再监听。

单播替换闭包：

- V2 public schema：`eb4bba05c233371f8b45aaf0796a89a04910bfa17ef695f2b760e99bc9f1b96f`；
- V2 human schema：`51e9a8db4240605178434bb89a306dfdb85a6939ac62a9ca22e7235c4c8db548`；
- replacement delivery manifest：`84f3f59aa38c67df558f8a2ba58cee57fb0133680374b589fe486db67dc53bf9`；
- supersession receipt：`9020bb03b2ae514a80762b340fa6bcd06c1c1cd8007e36e684c3928f85b4ea20`；
- single-play builder：`87c7524c1574fa35c2a70d7b08334c5b4524cd6f820deef7f0241a24be0c8891`；
- single-play server：`4f0e6820a82deda0acbb1b2ce0413814f964e26f920bb325901d50d7489aeb2c`；
- single-play page：`f6fd0eeae2fa4239cde78c68eb6eaa8f903c2a40cb1114c0926916d84e5826ce`。

V2 被零响应作废后的最终手动重听闭包：

- V3 public schema：`9a8890e093f19db08f310bf51d5bc6b9d369ceaee264906e7135771cb50ade96`；
- V3 human schema：`71212c4f24b98650ef0eae1f1a60c81918b3f60bbec8b59d6f72a0154a4bd56f`；
- V3 delivery manifest：`0c93b540edae463a7f789fe0815880c486a88bbb12c510293b4c22ae28d5992b`；
- V3 supersession receipt：`babc8334fd2e70fa871d8608df7650f0cdc13db70d796ec8e1753fff01445f5b`；
- manual-replay builder：`83345238533751a0c6ce157a80a991cd7c5a38374f07a4a5cbfe4f095a494faf`；
- manual-replay server：`8537fde8679834239c5ed9d9d4605dac86fb3339233fdbcb42daf98162785e8d`；
- manual-replay page：`75acd479823a359ee05426a35f3350e39c72d6cf36a42124f920be087770102e`。

## 关键产物

- run plan：`outputs/sfx-batch84/round-a1-sa3-existing-v1/run-plan.json`，raw SHA `274234e967c7798e299abc77ce80e0006737c5c2003afa1ba24afb8f838d12fc`；
- execution manifest：`outputs/sfx-batch84/round-a1-sa3-existing-v1/execution-manifest.json`，raw SHA `9d5a4a7647e2644626bbbbc88f850121a1e69a830c5b80967b91135de839e606`；
- blind delivery manifest：`outputs/sfx-batch84/round-a1-blind-review-v1/control/delivery-manifest.json`，raw SHA `295f7dc247507595de252ea827dcd623708724bc0302df0288cd5271a63099c7`；
- one-shot runner：`tools/sfx/run_model_generated_sfx_round_a1.py`，raw SHA `99f4a17854ba329fa3c007c3525a4e6d1eab27290b601e09509fc5a9af8f2d58`；
- review builder：`tools/sfx/build_model_generated_sfx_round_a1_review.py`，raw SHA `de5edde3da9ca61d203e022d902a565c0ed1f5588e76864682e8fed98b1f9daf`；
- review server：`tools/sfx/serve_model_generated_sfx_round_a1_review.py`，raw SHA `0da36652a145006a309859460b61c0c99d4999c8a4dd4fa7751f22487a70d521`；
- review page：`tools/sfx/model_generated_sfx_round_a1_review.html`，raw SHA `0247c0600a89731461f5912576709bab7010ddc0b906068e44fa1919aff0c3e0`。

## 验证

- A1 execution + Phase B/C + V1/V2/V3 review focused Python：59/59；
- V3 合同正例同时覆盖完成 1 次和远大于常规使用次数的重听；0 次被拒绝，重听次数没有上限，也不影响质量字段或通过谓词；
- Python compile：通过；
- review page module JavaScript syntax：通过；
- HTTP `/health`：ready；
- HTTP UI public envelope raw SHA：与 context 精确一致；
- HTTP 首条 blind UI WAV raw SHA：与 public envelope 精确一致；
- `git diff --check`（Batch 84 文件）：通过。

## 下一步

1. A1 已完成；post-review adjudication raw SHA 为 `601814f0fd9750890b8c759174f44226e4d7e0574e977d9bbd842f9c18398d27`；
2. Small-SFX 两个 scope 均停止，不进入 A2，也不得补 seed；
3. Medium 的 A2 8 条已按预登记 trial-2 seed 一次性生成，转入 Batch 85 匿名人工评审；
4. A2 人工响应完成前不计算 per-task cross-seed conflict 或 Round B 入围；
5. A1/A2/Round B 都完成且 codec gate 通过前，不下载 base checkpoint、不训练 adapter。
