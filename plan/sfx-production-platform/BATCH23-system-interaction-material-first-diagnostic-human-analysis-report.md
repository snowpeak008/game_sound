# Batch 23 — 系统交互 material-first 诊断人工分析

## 0. 结论

- 人工响应：完整 5/5 组、10/10 条；
- 自动门槛：PASS；
- material-first 架构诊断：FAIL；
- `material_first_route_granted=false`；
- `qualification_granted=false`；
- Batch 23 内追加人工包：禁止；
- 处置：停止纯合成 material-first 路线，评估混合/素材支撑架构。

## 1. 证据绑定

- reviewed at：`2026-08-21T15:44:55.592Z`；
- automatic analysis SHA-256：`de8919a392be974ca8f76d5c973379edb4e0c04d646ec80430db254054963a3b`；
- review manifest SHA-256：`79df989be4784a0f353095d496deb4ee25b72e7611339d01d1d48ee13e650c4b`；
- private answer key SHA-256：`49876240f34f9de3e19d07f4d8cba84f5abd24919e3158d75a63a433f7263b19`；
- human response SHA-256：`d4da24856b7b289f2a6b6f1d559af73cc0138e320c09f7b8ca40bfba7a452d08`；
- human analysis SHA-256：`5ddff96f9617c0eb25af325426dec64519043c2ab40d7cee42b6d05ab67f452e`。

## 2. 冻结成功条件

| 条件 | 要求 | 实际 | 结论 |
|---|---:|---:|---|
| 只选择新方案 B | >= 4/5 | 0/5 | FAIL |
| B 或两者均可接受 | 参考 | 1/5 | — |
| hover/select/progress 的 B 语义通过 | >= 2/3 | 0/3 | FAIL |
| B 平均舒适度高于 A | B > A | 2.6 < 2.8 | FAIL |
| B 不引入新结构错误 | 0 | toggle_on 1 项 | FAIL |

新架构没有达到任何一项核心成功条件。

## 3. 解盲后的逐项结果

### 3.1 hover

- A：Batch 22 tone-first；语义失败、舒适度 2、不可用；用户认为音调很高；
- B：material-first；语义失败、舒适度 2、不可用；用户认为存在明显声音错误，像弹了一下薄片；
- 结论：移除主音调后，合成的带限噪声 + 520 Hz 共振形成了新的薄片声源身份，仍不是悬停。

### 3.2 select

- A：语义失败，用户认为像否定提示；
- B：语义失败，用户认为像敲鼓；
- 结论：178/296 Hz 实体模态过强，把按钮实体回馈变成鼓膜/鼓腔感。仅依靠阻尼正弦模拟物体共振，不能稳定产生按钮材质。

### 3.3 progress_tick

- A/B 均为语义和结构失败；
- B 舒适度从 2 降至 1；
- 用户结论为“内容逻辑错误”；
- 结论：把时长从 400 ms 增加到 720 ms、加入移动和落位，并没有解决“进度步进”的产品定义。该事件名称可能同时指列表步进、任务进度更新、等待循环或阶段完成，必须先拆清交互语境，不能继续按单一拟物动作合成。

### 3.4 toggle_on

- A：语义/结构通过、舒适度 4、可用；
- B：语义/结构失败、舒适度 2、不可用；
- 结论：物理触点/摩擦/锁止破坏了已成立的抽象 UI 开启语法。此事件应保留 tone-first 基线，而不是统一迁移 material-first。

### 3.5 notification

- A/B 均语义、结构、可用；
- B 舒适度 5，高于 A 的 3；
- 结论：降低音区、增强阻尼、限制高次泛音对通知类 tonal event 有效。这是局部 DSP 配方改进，不足以支持整条 material-first 架构。

## 4. 根因修正

Batch 22 后提出的“tone-first 是共同根因”只对 notification 的舒适度部分成立，并不适用于所有事件。新的证据表明系统交互音效至少需要三种声源策略：

1. 抽象 tonal grammar：toggle、confirm、error、warning 等状态表达；
2. 素材或实录支撑的 micro-foley：hover、press/select 等对具体触感敏感的事件；
3. 先定义产品语境再设计：progress 等含义过宽的事件。

纯 tone-first 与纯 material-first 都不能作为统一渲染架构。

### 4.1 同一基线的人工评分波动

本轮 A 与 Batch 22 音频 SHA 完全相同，但部分主观评分发生变化：toggle_on 舒适度从 2 变为 4，notification 从 2 变为 3，progress 的结构从 pass 变为 fail，select 的可用性从 true 变为 false。说明舒适度和边缘可用判断会受成对参照与当次听觉上下文影响，不能把一次分数差异当作精确测量。

同时，hover、select、progress 的语义失败在两轮相同基线上重复出现，因此这三项语义问题属于稳健结论；新 B 也没有修复它们。后续应继续使用固定哈希锚点与成对比较，但不再依据单次 1 分波动反复调参。

## 5. 后续边界

1. 不继续修改本批 B 样本并要求用户复听；
2. notification 的 B 配方可保留为局部质量锚点；
3. toggle_on 保留 A 配方，不做 material-first 迁移；
4. progress 必须先拆分交互语境；
5. hover/select 的下一次测试必须使用真实或可追溯许可的 micro-foley 基础素材，或经单独验证的混合声源，不再用噪声 + 模态正弦冒充物体材质；
6. 下一批若继续，只能是新的 hybrid/asset-backed 计划，且必须预先冻结来源、许可、事件语境、数量和退出条件。
