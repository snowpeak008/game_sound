# Batch 46 — 系统互动音效可感知节奏校准人工分析报告

状态：`partial_class_pass__global_rule_rejected`。

人工响应 SHA-256：`535015a96fdf89683e73b0cb91233ca4139db7527f6ce835189e277444acaea8`。

## 三个代表锚点

- toggle on：速度合适、语义通过、结构通过、舒适度 4/5、正式可用，反馈“变好了”；
- hover：速度合适、语义通过、结构通过、舒适度 4/5、正式可用，反馈“变好了”；
- workflow：语义通过、结构通过、舒适度 4/5、正式可用，但速度判定为“太慢”。

## 结论

“有效发声占比至少 55%”不能成为跨角色的单一全局规则。它对 binary toggle（55.9%）与 micro hover（55.5%）成立，对 multi-stage workflow（59.7%）过慢。

这同时证明 Batch 45 的共性反馈不能用同一个数字机械修复。系统时间语言必须按角色分级：

- micro：已建立 55.5% 人工锚点；
- binary：已建立 55.9% 人工锚点，toggle off 只允许使用完全相同时间结构的方向镜像；
- discrete progress：尚无直接速度锚点；
- multi-stage workflow：34.0% 被判太快，59.7% 被判太慢，只建立开区间边界，未确定合格值。

## 停止与后续

Batch 46 的全局 pacing standard 不获批准，不自动生成第二档 workflow。下一阶段先实现 role-class pacing authority；micro/binary 的已通过证据可以保留，progress/workflow 继续保持未校准。若之后做最终中间值验证，只允许一个由上下边界预先确定的 workflow 锚点，不能继续无限搜索。
