# SFX Production Platform Batch 10 — MOSS v2 动物叫声验证报告

- 状态：Complete — 自动资格 FAIL；`do_not_advance`
- 日期：2026-08-16
- Provider：MOSS-SoundEffect v2.0
- 资格：未授予
- 用户试听：0

## 1. 固定执行

- 三个场景：公鸡单次打鸣、狗单次吠叫、牛单次鸣叫；
- 每场景三个共享 seed，总分母 9；
- 100 steps、CFG 4.0、sigma shift 5.0；
- 没有追加 seed、删除失败项、修改 Prompt 或调整阈值；
- GPU 空闲门禁满足后自动生成并评分。

## 2. 结果

| 指标 | 结果 |
|---|---:|
| runtime success | 9/9 |
| runtime failure | 0 |
| signal QA | 9/9 |
| CLAP semantic margin | 0/9 |
| Audiobox PQ/CU | 5/9 |
| animal structural gate | 1/9 |
| 自动组合门禁 | 0/9 |

| 场景 | 自动接受 |
|---|---:|
| 公鸡单次打鸣 | 0/3 |
| 狗单次吠叫 | 0/3 |
| 牛单次鸣叫 | 0/3 |

- 公鸡三条和狗三条的 CLAP strongest confuser 均为 `Harsh electronic noise.`；
- 牛叫更接近 `A low mechanical horn.` 或 `A sheep or goat bleating.`；
- 九条 CLAP semantic margin 全部低于冻结阈值，实际范围约 `-0.744` 至 `-0.199`；
- 8/9 不满足对应单次动物叫声的结构峰数约束。

## 3. 证据

- generation manifest SHA-256：`8da109dc48a9fe9803269ad60a8543a78b414b39ea41e3e7986f83ece23ec4d2`
- qualification score report SHA-256：`e56e635570c6700a9ed47bf06d2739bacbb6c69556548d80ec3b1e0ca91ceb62`
- score canonical payload SHA-256：`7585f24bb888e552ea45dd525b42a91fa9df6b821defff30b22fb08399e94846`

## 4. 结论

当前 MOSS v2 runtime 稳定，但没有生成可被自动门禁识别为正确公鸡、狗或牛单次叫声的结果。失败同时发生在物种语义与事件结构，不是下载、CUDA、WAV 或 signal QA 问题。

按冻结停止条件，本轮不触发人工试听，不追加 seed，也不继续围绕同一模型改写 Prompt。动物叫声进入下一供给路线：先筛选物种专用模型或权利明确的真实录音/素材检索方案，再复用同一 3×3 固定门禁验证。

