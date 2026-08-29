# 第四批 · 采样合唱(B方案:试 KBH 分声部)

> 用户实听:AceStep 合唱电子感严重、分离度低=模型天花板。改走真人采样合唱。SSO 只有 Mixed Chorus 不拆声部。本批试 **KBH Real & Swelling Choirs(CC-BY 4.0)** 看能否给分声部;不行则清理回退 A(SSO Mixed Chorus)。**纯 sfizz/CPU,不碰 AceStep/GPU。**

## B 步骤(按序)

### 1. 取包 + 许可证逐字捞回(最关键)
- 下 **KBH Real and Swelling Choirs** 到 `workers/instrument-render/vendor/KBH-Choir/`。来源:`https://musical-artifacts.com/artifacts/387`(CC-BY 4.0)。
- **把该库自带的 LICENSE / README / 许可说明全文逐字复制**到 `workers/instrument-render/vendor/KBH-Choir/LICENSE-VERBATIM.txt`,并在报告里**原文引用**任何关于**分发/嵌入/embedding/redistribution/commercial** 的条款。
- ⚠️ **不要自己判断许可能不能用于商用产品**——CC-BY 4.0 据说有"embedding 例外"注意事项,这个**由 leader(Claude)判**。你只负责如实把原文捞回来 + 高亮相关条款。

### 2. 拆结构:到底分不分声部
- 枚举 KBH 里所有 .sfz,判断:**有没有独立的 女高(Soprano)/女低(Alto)/男高(Tenor)/男低(Bass) 声部**(或至少男/女分开)?还是又是一坨 mixed?
- 在报告里列清:每个 .sfz 文件名 → 对应什么声部/音色。

### 3. 若有分声部 → 渲 demo(供抽听)
- 用**已有的 `sfizz_render.py`** 渲每个声部一小段**群奏/合唱语境**(持续和声/元音铺底,非独唱),外加**一条把多声部叠起来的合唱合奏 demo**。
- **加混响/空间**:干采样合唱很假,渲完做一步混响(优先 `sox reverb`;没有 sox 就用 python `pedalboard` 的 Reverb;都没有就找个 hall IR 卷积)。混响只作用在 demo 输出,不碰产品 infra。
- 落 `workers/choir-sampled-demos/generated/*.wav` + manifest(声部→文件→来源/许可/混响参数)。
- 登记到 `license-inventory.csv`(family=choir_satb, library=KBH..., license=CC-BY 4.0 + embedding注意, source=...)。

### 4. 若不分声部 / 库损坏 / 拿不到
- **停下,别硬做**。报告"KBH 不分声部/不可用",**清理掉 KBH 下载**(vendor/KBH-Choir 删除,别留半成品污染),等 leader 决定回退 A。

## A 回退(仅当 leader 指示才做,本批先不做)
- 用已有 SSO Mixed Chorus 渲一条真人合唱铺底 + 混响,替 AceStep 电子合唱。

## 红线
- 只用可商用许可;**许可存疑一律捞原文交 leader 判,不自作主张**;许可不明/不可商用的库不进产品、不进 map。
- 不碰基础设施代码/DTO;不 commit。
- 合唱采样只做**群奏/铺底**,不做暴露独唱。

## 停止条件
- 下载失败/库损坏/不分声部 → 停,清理 KBH,报告等回退。

## 收尾(workerId 由 leader 发你)
1. `update_task_binding(id=<workerId>, status="completed", progress=100, completionSummary="KBH: 分声部Y/N, 许可捞回, demo N条 或 不可用已清理")`
2. `report_to_leader(workerId=<workerId>, status="completed", summary="采样合唱B方案结果,详见PTY")`
3. queued/leader busy → 不重试。

**报告务必答清 3 件事:①KBH 分不分声部 ②许可分发条款原文 ③渲了几条 demo(或为何没渲/已清理)。**
