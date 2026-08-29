# Batch 46 — 系统互动音效可感知节奏校准准备报告

状态：`ready_for_three_anchor_human_calibration`。

## 固定产物

- 五条 pacing candidate 已全部生成；
- 人工只试听 toggle on、hover、workflow 三个代表锚点；
- toggle off 与 progress 只进入自动镜像/同类门禁，不增加人工分母；
- automatic analysis SHA-256：`9eec42097afeba37840e58edd4adff612091bee4958510374185def906ad19ed`；
- review manifest SHA-256：`7e98e47bae9f416a7f89ec2ced01738f15c032d34b637530a7407c08bb3479a0`。

## 自动门禁

- technical：5/5；
- byte-stable：5/5；
- unique audio SHA：5/5；
- Batch 45 source SHA 绑定：5/5；
- 文件总时长保持：5/5；
- 动作/起音数量保持：5/5；
- 有效发声占比至少 55%：5/5；
- finished WAV time-stretch：未使用；
- pitch-only speed change：未使用；
- 机器语义批准：false；
- pacing standard：false，等待三个代表锚点人工判断。

## 可感知占比变化

- toggle：29.7% → 55.9%；
- hover：16.6% → 55.5%；
- progress：30.5% → 58.3%；
- workflow：34.0% → 59.7%。

这次增加的是动作本体和衰减的可听时间，不是增加文件等待时间。失败后不追加第二档速度。
