# Batch 86：模型生成 SFX Round B 执行与匿名试听报告

日期：2026-08-26

## 结论

Batch 85 的 A2 人工高质量谓词为 UI `0/4`、magic `0/4`；合并 A1/A2 后 Medium 为 UI `1/8`、magic `0/8`。它没有获得质量资格。按预登记 Round B 动态 cutoff，两个 scope 各只有 Medium 一个 survivor，UI 另有 `select` 跨 seed 冲突，因此只授权 Medium 的 UI/magic 固定 trial 3/4/5 进入 Round B。

Round B 固定分母为 `4 tasks × 3 trials × 2 scopes = 24 slots`。实际结果为：

- `23` 条 `technical_complete`；
- `1` 条 `failed_non_retryable`；
- 失败槽为 `slot_round_b_medium_dismiss_t4`；
- 失败发生在 durable inference-start 之后，根因是 C 盘耗尽导致 libsndfile 无法写 WAV，故按 write-ahead 合同永久禁止 retry、补 seed或替代音频；
- 失败槽固定 `humanHighQualityPass=false`，但不在试听页放静音占位；完整执行分母仍保持 24。

combined execution manifest raw SHA 为 `eb496c31dffcb290b1e6803eb990abb2306bc825bf1c930a37384103152b6ffb`。机器只证明 23 条文件闭包完整，不判断语义、舒适、技能逻辑或质量。

## 基础设施事件与恢复边界

失败时 C 盘可用空间为 0。检查发现工作区所属 Codex session 数据约 49 GiB，但该目录不在本任务删除授权内，因此没有删除或清理任何用户 session。为保留字节并恢复任务内写入能力，执行了物理迁移：

- `outputs/sfx-batch84` → `D:\WorkWork\Assist\music_and_sound\.codex-offload\ca07\outputs\sfx-batch84`；
- `outputs/sfx-batch85` → `D:\WorkWork\Assist\music_and_sound\.codex-offload\ca07\outputs\sfx-batch85`；
- `outputs/sfx-batch86` → `D:\WorkWork\Assist\music_and_sound\.codex-offload\ca07\outputs\sfx-batch86`；
- `target` → `D:\WorkWork\Assist\music_and_sound\.codex-offload\ca07\build-target`。

四个原逻辑路径均用 Windows junction 保持可访问；迁移前后文件数/bytes 已核对，没有删除 Batch 84–86 证据，也没有重置或清理无关工作树。迁移后 C 盘恢复约 2.6 GiB 可用。原失败槽仍不可重试；只有尚未 durable inference-start 的 slot 6 获得一次显式 pre-inference continuation，随后固定 slots 6–24 完成 19/19。

## 一次性执行闭包

- Round B runner raw SHA：`b0e7c8dfae26b1563f751ce4163d71f5b70f7f09e2087fa4b1c49943a8426448`；
- continuation runner raw SHA：`6fdfd0c10c244afeb9478b807e94adc314e510589ab9aa0889060a4e0a85ffda`；
- finalizer raw SHA：`61a30d26199501e9e203f1a3ee50b5fb1e208431109c47d748124b38a3acf64f`；
- failed ledger raw SHA：`965ddfd7b9b4f54ce4215d1d15f9f11440af3aa71a686ec7a2b003bd89933809`；
- pre-inference continuation receipt raw SHA：`3bb22914345524f34f33d0dbf5e7c3769aad3d535bfce4863b418be0a358bc1d`；
- continuation execution manifest raw SHA：`609ccada5f41cc0103e2178abebd39bb4d17e1b444d03aeaaf86372a3f6e5f73`；
- combined execution manifest raw SHA：`eb496c31dffcb290b1e6803eb990abb2306bc825bf1c930a37384103152b6ffb`。

每个成功槽继续冻结 request/result、44.1 kHz model-native、48 kHz delivery input 与 transparent delivery-final。没有生成后改 Prompt、试听选 seed、隐藏 retry、增益放大或机器听感晋级。

## Round B 匿名交付

试听服务曾位于 `http://127.0.0.1:8812/`：

- UI：`http://127.0.0.1:8812/ui/`，11 条真实音频；
- magic：`http://127.0.0.1:8812/magic/`，12 条真实音频。

每条只要求至少完整播放 1 次；每次点击只播一遍，播放结束后可手动重听任意次数。没有自动连播、连续播放 N 次或重听次数质量门槛。

匿名 public 页不含 provider/model/prompt/seed。sealed control 对每个 scope 仍绑定完整 12-slot fixed denominator；UI public/sealed item 只有 11 条真实成功音频，同时 delivery manifest 显式绑定失败槽。没有静音占位、复制别的 WAV 或重新生成失败项。

- delivery manifest raw SHA：`de6cad29677f50b56d76dbbbdc3e3e47e1e1e70fd854723d8f01d5882c3f3f08`；
- UI public raw/canonical SHA：`edff264517d3e962d30eb59262a47ffdecca959b16ef5c9bbe89f0022ec12413` / `f26f54eb59c0c34e3fa7902aacc224947c60c48742ef6bd445aad4eb9c21384e`；
- magic public raw/canonical SHA：`488762f45d2e4e5014b031525a27506c712451b209f3dfe4b760dc597ad0a402` / `35835aa87d9237ce034a2cc09443a3d66b298bfa84c991c5346979a6d10811a6`；
- builder raw SHA：`03aefddf3cb60b4103954ff9ec2119147c8b55ac21403e5fd080106542276b23`；
- Round B server raw SHA：`48afe64b83e38b1a4e09decff95ea4efc0c1ee31bf83be3aee1a5397d0aaaec0`。

提交前 HTTP 复核为 health ready、context 分母 11/12，首条 UI 与 magic 的 served bytes SHA 均与 public envelope 完全一致。两份 response 随后已真实保存并严格解码，8812 已关闭。

## Round B 人工结论

- UI response raw SHA：`ef09eb4697705f6392390b0369ac3c80eece23e0a9ddd11c94d81f4923b30156`；
- magic response raw SHA：`12bea6a1f7d94abc1c1b96d23a9c93b45b0bee47de69ea2bba4f54ad0a066f6b`；
- UI post-review reveal raw SHA：`3c37a48c30e407111756fcc8bc707b237d329e51aa5d0c43d7d1ee831ee8bd6c`；
- magic post-review reveal raw SHA：`84438beff50ac986f938aea32190d863d89c254de0a38bb5afd50e56341ae32d`；
- post-review adjudication raw SHA：`b28c82733db1c2d1d13429bd01f3bc40004c301ef2af91603d67a6de65167989`。

UI 的 11 条可试听音频全部为 `reject/high`，六维与 UI 四个领域字段全部 false。`select`、`confirm`、`error` 的 9 条原文均为“声音小，短，听不到”；`dismiss_t3` 为“像是机械运行的声音截取了一段”，`dismiss_t5` 为“杂音重”，`dismiss_t4` 是固定的基础设施失败。四个 UI task 均为 `0/3 humanHighQualityPass`。

magic 的 12 条同样为 `0/12 humanHighQualityPass`：

- `charge_release_impact`：两条 `solid/high` 均“缺少了命中阶段”，另一条为“有释放，无蓄力，无命中”；
- `launch_travel_impact`：一条 `marginal/high` 仍缺火焰弹飞行和材料身份，另两条分别只有疑似发射声、或“逻辑混乱，内容不清晰”；
- `activation_sustain_collapse`：3/3 均为 `reject/high`，原文“杂音，尖锐噪声”；
- `summon_materialize_decay`：3/3 均为 `reject/medium`，原文“杂音，尖锐噪声”。

因此 UI 与 magic 的四个 task 全部触发预登记 `0/3` 停止线，两个 scope 均为 `do_not_advance_round_b_zero_of_three`。没有 provisional adapter candidate，不执行 codec gate，不下载 base checkpoint，不训练 adapter，也不追加 seed。

## 验证

- focused Python（Round B runner、continuation、finalizer、review/adjudication、A2 adjudication 与 A1/A2 review regression）：19/19；
- Python compile：通过；
- `cargo fmt --all -- --check`：通过；
- `git diff --check` 与本批目标文件 trailing-whitespace 检查：通过；
- 提交前 8812 listener PID `44096` 精确绑定本工作树 Batch 86 review root，stderr 为空；两组提交并判定后已关闭且确认无监听。

## 当前授权边界

- Round B 已结束，现有 SA3 Medium post-trained 在 UI 与 magic 两个 scope 都停止；
- `additionalRoundBGenerationAuthorized=false`、`codecGateAuthorized=false`、`baseCheckpointDownloadAuthorized=false`、`trainingAuthorized=false`；
- `qualificationGranted=false`、`productionReachable=false`；
- 后续若比较新模型，必须是新的 exact model/runtime closure 和新的预登记分母授权；不得给本轮 Medium 补 seed、换 Prompt 或把这些失败片段直接标成训练正例。
