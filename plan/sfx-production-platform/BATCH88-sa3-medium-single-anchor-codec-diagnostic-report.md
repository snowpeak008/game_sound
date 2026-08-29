# Batch 88：SA3 Medium 单锚点 Codec 诊断报告

## 结论

Batch 86/87 已证明继续改 Prompt 不能可靠修复 UI 质感或魔法多阶段逻辑，但现行计划也明确禁止把 Round B `0/3` 的 SA3 Medium 直接晋级为 base 下载或 LoRA 训练。本批因此只执行一个更窄的技术问题：SA3 Medium 自身的 autoencoder 是否会先损坏一条已经通过人工验收的亚秒 UI 瞬态。

这不是 Batch 82 定义的正式 codec gate。正式 gate 需要每个 scope 4 tasks × 2 独立 family = 8 pair，并要求人工 8/8 通过；当前验证数据集不存在。本批只有一条 `dry_tactile / item_docked` 正锚点，最多形成单锚点诊断证据，不能授权训练、资格或生产。魔法域没有合格正样本，本批没有生成或伪造魔法 codec ceiling。

人工 response 已真实保存且精确绑定；其初始字段内部冲突，因此原始 response 与第一次 adjudication 均保持不可变。用户随后用原话澄清：“三条几乎没有差别 ，没有新增污染，但是材料是否保留我无法判断，我不知道更改了什么”。本批据此追加独立 clarification：重采样透明=true、无新增 artifact=true、材料保留=`uncertain`。最终不再把该锚点记为 codec 负证据，但冻结谓词要求材料保留明确为 true，因此它仍不是正式 codec pass，也不产生训练标签。终态为 `inconclusive_material_preservation`。

## 输入证据

- 锚点：`dry_tactile--item_docked`，`solid / high confidence`。
- Batch 52 manifest raw SHA-256：`405384d9b68c9e69b26844c57eaf216ede72ac93c97ee2f012b7c23deb46527a`。
- Batch 52 human response raw SHA-256：`0d25aec7b8044530631f0d4e9f88cf29dd4a1181de71eacf4a687a0ee111fd96`。
- 原始 WAV SHA-256：`cf780365b3b37917165556fb9eb75367b261a0202fcf609de053e3917cada44b`；48 kHz、stereo、PCM24、22,080 frames、460 ms。
- 当前 C 工作树未保存 ignored 历史 WAV；D 盘 Batch52 原始输出和 Batch65 复用副本均存在，且 SHA 完全相同。本批复制的是 D 盘 Batch52 原始输出，不把 C 缺副本误判为证据缺失。

## Codec 执行

- 模型：`stabilityai/stable-audio-3-medium` post-trained，revision `27b5a21b791b1b033d193a9e1e3ce78493f102f9`。
- model SHA-256：`48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5`；9,222,116,660 bytes，本批执行前重新计算并匹配。
- 官方 runtime commit：`9ae61a0ae72fb22c80caf00378c61882fff25921`；离线执行。
- API：只从完整 Medium checkpoint 读取 pretransform/autoencoder 权重，执行 `preprocess_audio_for_encoder -> encode_audio -> decode_audio`；未加载文本条件、未执行扩散采样、没有 Prompt、seed、候选挑选或 retry。
- 48 kHz 原声被官方 preprocessing 重采样为 44.1 kHz；20,286 有效 frames 按 4,096 downsampling ratio 补 194 个静音 frames 至 20,480；latent shape `[1,256,5]`。重建裁回 20,286 frames，再确定性重采样至原 48 kHz / 22,080 frames。
- 没有响度归一化、增益提升、EQ、压缩或母带。控制组只做相同 48→44.1→48 kHz 重采样。
- runtime 缺 `flash-attn`/`triton`，控制台记录 PyTorch flex-attention 编译警告并由运行时 fallback；进程最终 exit 0，所有输出与 tensor identity 均已冻结。本批不把 fallback 描述成性能或质量优势。

## 冻结输出

- diagnostic manifest raw SHA-256：`6ecbffb541909f733dfb5db0bd509b5c04527324fb1659bce162c58ae09e3538`。
- diagnostic package：`sa3_codec_diagnostic_5f1a36d111e778fc`，canonical SHA-256 `5f1a36d111e778fce3c226cb8f70ba141ec2bac27ed94c9a3887165e7d4fb539`。
- 原声 authority WAV：`cf780365...a44b`。
- 仅重采样 authority WAV：`fda6e909...5ff8`。
- codec 重建 authority WAV：`b7e4ae93...3a0a`。
- browser PCM16 衍生采用逐样本 `signed_pcm24le_arithmetic_shift_right_8_to_pcm16le_v1`，不作 dither 或增益：原声 `d01e5bcd...7def`；重采样 `32ab37bd...310b`；codec `4335a008...7f83`。
- review package：`sa3_codec_review_7db7aacb6537df12`，canonical SHA-256 `7db7aacb6537df1246cc17207a3fca6cccfd136ea5642253c400c20bb06d525b`；manifest raw SHA-256 `8f0cb8ae1b969e1ceb41d5a8a0e33d84f4f79feb207ad7fd416791c421287d09`。

## 机器观察（不等于人耳通过）

- 单纯重采样：direct cosine `0.9999609`，normalized error RMS `0.00889`，best lag `0 ms`。
- codec 重建：direct cosine `0.9944862`，normalized error RMS `0.10872`，best lag `0 ms`。
- source 5–95% energy span `87.56 ms`；codec reconstruction `81.73 ms`。
- source / codec peak 分别 `-5.89 / -5.16 dBFS`；两者 0 clip。
- 机器只说明“没有明显时移、静音或削波，且波形整体高度相关”；无法判断干爽触感、材料身份、细小涂抹、舒适度或商业质量，因此 `machinePassNotDefined=true`。

## 人工试听

- 地址：`http://127.0.0.1:8814/`。
- 顺序固定：人工正锚点原声 → 仅重采样控制 → codec 重建。
- 每条只要求完整播放一次；结束后可任意手动重播，没有固定连续播放次数。
- 页面先用 WebCrypto 验证三条试听 WAV SHA，服务器启动时缓存可信 page/manifest/audio，POST 持久化前重新校验磁盘 authority；未知 WAV 404，response write-once、唯一临时文件、flush/fsync/replace。
- 人工字段：重采样透明度、声音身份、时间包络、材料质感、新增 artifact、舒适度、tier、confidence、原始 notes。
- human response raw SHA-256：`dd909f8103a8eb383b7a6923504a386404830e49898461c782c262966b6bf738`，strict UTF-8/JSON/schema 与 package/WAV 精确绑定全部通过。
- 人工原始字段：重采样透明=false、声音身份保留=true、时间包络保留=true、材料保留=false、无新增 artifact=false、舒适=true、`exceptional / high`、备注 `几乎与原声无变化`。
- post-review adjudication raw SHA-256：`3dbf69ab2463b1ac90824a618ded92c97a794f08273fe27aee5a000bd3d08c65`；`singleAnchorCodecHumanHighQualityPredicateSatisfied=false`、`clarificationRequired=true`、`trainingLabelAuthorized=false`。
- 追加人工澄清原文：`三条几乎没有差别 ，没有新增污染，但是材料是否保留我无法判断，我不知道更改了什么`；clarification raw SHA-256：`d7715b59da7a548c9f5814eccafccdc021512b5dc4d19fb3d73b6816e8068712`。原始 response 与第一次 adjudication 未修改。
- 澄清后的有效语义：重采样透明=true、声音身份保留=true、时间包络保留=true、材料保留=`uncertain`、无新增 artifact=true、舒适=true；`exceptional / high` 与原 notes 仅作为未被重新回答的原始字段保留。
- post-clarification adjudication raw SHA-256：`b5926ca4dbb13f3d0b8711f0d7eadc450770e8311d00c8b41a12ab82cc217d56`；`negativeCodecEvidence=false`、`singleAnchorCodecHumanHighQualityPredicateSatisfied=false`、`trainingLabelAuthorized=false`、`clarificationRequired=false`。
- 当前状态：`inconclusive_material_preservation`；8814 保持关闭。

## 权限与下一步

- `codecGateAuthorized=false`
- `baseCheckpointDownloadAuthorized=false`
- `trainingAuthorized=false`
- `qualificationGranted=false`
- `productionReachable=false`
- `productionReady=false`

当前单锚点没有出现可辨新增污染或明显退化，因此不能作为“codec 损坏该声音”的负证据；但用户无法判断材料是否保留，也不能作为材料保持的正证据。继续执行正式 gate 前，仍必须获得合法的 8-pair UI 正向验证集；魔法域还必须另有人工正样本。未满足前不下载 base、不训练 adapter。

## 实现与验证

- runner SHA-256：`1bfa2fb2d4acc80a942d58e2340c80be59794ecf3b9c2088616bcb704cfa63b0`。
- builder SHA-256：`27fa3daf9a8c9bf78bce729460449a819c058dc301433b72d0e46292b6ae2230`。
- server SHA-256：`3af4c02f6a7d82223a2f069f47b92772e3ca3ba2a88cb557024efd187c5804b3`。
- adjudicator SHA-256：`fd8112cdbe7e0a049e51b5e64b2a87aa0f003627b42c7c6e350019e2c31102bb`。
- page SHA-256：`5f80f938629039c14f44f7880cf259a37a9c8c27f1012f06df7abcc115817b09`。
- focused Python：8 passed。
- focused Node：2 passed；页面 module 语法与 canonical/audio closure 通过。
- `py_compile`：通过。
- HTTP health、review manifest、三条缓存试听 WAV：200，served bytes SHA 与 review package 一致。
- `git diff --check`：通过。
