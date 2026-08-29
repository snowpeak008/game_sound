# SFX Production Platform Batch 10 — MOSS v2 动物叫声有界验证计划

- 状态：Approved for real execution
- 日期：2026-08-16
- Provider：MOSS-SoundEffect v2.0（既有冻结 revision）
- 范围：公鸡、狗、牛的单次叫声
- 资格：未授予；本轮不能改变 MOSS `do_not_advance`

## 冻结矩阵

| scenario | 目标 | 时长 | seed 数 |
|---|---|---:|---:|
| `animal-rooster-single-crow` | 一只成年公鸡完整打鸣一次后停止 | 3.5 s | 3 |
| `animal-dog-single-bark` | 一只中型成年狗短促吠叫一次后停止 | 1.6 s | 3 |
| `animal-cow-single-moo` | 一只成年牛低沉鸣叫一次后停止 | 3.0 s | 3 |

共享 seed 固定为 `104729`、`130363`、`155921`，总分母 9；100 steps、CFG 4.0、sigma shift 5.0；不追加 seed。

## 自动门禁

1. runtime/PCM24/mastering/signal；
2. 冻结 CLAP semantic margin，并显式加入其它物种、重复叫声、人声、音乐和机械声 confuser；
3. 冻结 Audiobox PQ/CU；
4. 场景结构峰数：公鸡 2–8、狗 1–2、牛 1–3；
5. 三个场景各 3/3，即总计 9/9，才算 pilot 自动通过。

## 人工边界与停止条件

- 自动未达 9/9：用户试听为 0，直接记录当前模型不具备稳定动物叫声能力；
- 自动达 9/9：固定中间 seed，每个物种最多听 1 条，共最多 3 条；
- 不因结果修改本轮 Prompt、时长、seed 或阈值；
- 本轮是能力诊断，不会自动授予 route qualification。

