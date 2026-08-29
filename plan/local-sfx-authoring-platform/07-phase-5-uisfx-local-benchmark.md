# Phase 5：UI SFX 本地开放基线

## 1. 目标

在不混淆历史项目的前提下，把外部 `romainsimon/uisfx` 作为可选、本地、可复现的 UI challenger。只有已有 exact target candidate、且用户希望知道差距时才进入；它不阻塞核心 MVP。

## 2. Intake

1. 没有 target candidate 时立即停止，不查询或获取外部仓库；
2. 有 target 后先向用户提交 metadata-only intake 清单；获 G0 授权后只读取 exact commit tree 与许可证，冻结本次要比较的 2–4 个 exact cue 路径；
3. cue 清单冻结后才获取所需 blobs；不为本轮复制整个 sounds 矩阵；
4. 只有 covered upstream artifact 不足、且本轮确实需要构建时，才冻结 Node、Chrome/Chromium、ffmpeg、依赖 lock 与离线 cache closure；source-development 可在 `offline-cache/staging/` 构建，portable 永不读取该目录；
5. 禁止运行时网络依赖；
6. 将 `covered_upstream_file`（`packages/uisfx/sounds` 下 exact MP3/OGG）与 `local_web_audio_render` 分成不同 source class；前者按 exact path/license hash 判断，后者默认 rights `unknown_fail_closed`，除非另有 exact 授权证据；再冻结 recipe hash 与 Timbre PCM24 转换 receipt；
7. 记录代码 MIT，以及仅 `packages/uisfx/sounds` 被 `LICENSE-AUDIO` 置于 CC0、`.generated` 被排除的证据；
8. 不把 12 packs × 78 cues 的整个 sounds 矩阵直接复制进产品资产；编码文件数量按 exact commit 和原生格式实算，不写死为 936 个文件。

## 3. Benchmark 设计

每次只选择一个已有 target 的 UI spec；不得为凑齐矩阵同时测试 `select`、`dismiss`、`confirm_light` 和纯 `error`。本轮总候选固定 2–4；对方 taxonomy 与 Timbre Catalog 不同处写明确映射或 `no_exact_mapping`。

对比对象至少包括：

- UI SFX 的 exact covered upstream MP3/OGG，以及明确标记的 Timbre PCM24 derivative；local WebAudio render 只有在独立权利门通过时才能加入；
- 第一方程序化 CLI 的 exact event 候选；
- 如果合法可用，一个第三方人工工具候选。

所有候选使用相同事件 brief，不把不同语义的 cue 硬凑在一起，也不根据首轮听感追加 cue。

## 4. 盲听规则

- 匿名 provider；
- 每次点击播放一次，可无限手动重听；
- upstream/source artifact、Timbre PCM24 derivative 和 attenuation-only comparison derivative 分开冻结；
- 机器只验证格式、非静音和 package closure；
- 用户填写六维、tier、confidence 和原始 notes，答卷绑定实际评分的 `{servedArtifactSha256,mediaType,codecOrContainer,artifactRole}`；只有 WAV 才额外绑定 `servedWavSha256`；
- 不用外部项目自己的分数替代 Timbre 人审。

Pair preference 只回答相对偏好，不能授予原件或转换版单体资格。若资格目标是 Timbre PCM24 derivative，就必须对该 exact bytes 单独完成逐维评审。

## 5. 结果使用

可能结果：

- `benchmark_outperforms_current_exact_event`：作为设计/声学参考，不自动成训练语料；
- `comparable`：保留 control；
- `same_family_or_low_quality`：冻结负证据，不扩入 runtime；
- `semantic_mismatch`：只说明映射失败，不否定整个外部库。

即使某个 artifact 通过，也只形成 exact benchmark verdict。它默认不进入 system supported inventory；只有未来已批准的 existing-system-authority route 能承载并完整重跑该 external/imported artifact 时，才可能生成 `qualifiedExactCell`。不授权全部 pack、全部 cue 或主题身份。

## 6. 完成标准

- 若本轮需要构建，外部 repo 可在断网条件下按冻结 commit 构建；否则直接冻结 covered upstream artifact，不把未运行构建写成失败；
- benchmark package 与 upstream artifact/PCM24 derivative/recipe/commit/license 精确绑定；
- 人工结果 write-once；
- 任何 benchmark artifact 都不因本阶段结果自动进入 system supported inventory；
- 没有把 UI SFX 与过去本仓库的失败生成链混为同一系统。
