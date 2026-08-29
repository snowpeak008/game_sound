# Batch 49 — 开源资料验证后的独立声音主题架构重设计计划

## 1. 目标

把“风格”从单一合成器的参数皮肤，重构成独立声音主题（sound theme）。系统音效的功能语义由统一 ontology 管理；每个主题自行决定使用何种引擎、材质、事件动作和空间语言来表达，并明确声明支持哪些功能。

本批不立即生成另一个大矩阵。先证明四套引擎在代码、信号图和听觉因果上真正独立，再进行一轮最多 12 条的最小人工验收。

## 2. 两层模型

### 2.1 功能语义层

统一、与风格无关的事件 ID，参考 [freedesktop Sound Naming Specification](https://specifications.freedesktop.org/sound-naming/0.2/) 扩展：

- `device_added`：新设备已接入；
- `screen_locked`：屏幕/工作区已锁定；
- `power_connected`：电源已连接；
- `sync_complete`：同步完成；
- `search_results_empty`：搜索完成但没有结果；
- `service_login`：已登录服务；
- `suspend_entered`：设备进入挂起；
- `message_sent`：消息已发出；
- `partial_completion`：阶段完成但任务尚未结束。

每个事件冻结因果目标、禁止误读、允许持续时间范围和严重性。功能层不规定具体音符、脉冲数或声源。

### 2.2 声音主题层

每个主题必须自有：

1. `engine_id` 与独立 Rust renderer/module；
2. signal graph fingerprint；
3. instrument/material palette；
4. 每个支持事件的 event score；
5. mastering / spatial profile；
6. supported event inventory；
7. provenance/license metadata；
8. theme-local pollution policy。

共享范围仅限：事件 ID、PCM24/48 kHz 交付合同、响度/削波/DC 等安全边界和资产存储接口。禁止共享完整 carrier、source generator、事件时间骨架或隐藏式 fallback。

## 3. 第一组四套独立引擎

### 3.1 `soft_modal`

- 原理：带限柔和激励驱动 modal resonator bank；
- 材质：软木、陶瓷、柔性膜的抽象共振，不使用持续全局 tonal carrier；
- 语言：缓攻击、受控释放、低瞬态密度、无嘶声；
- 适合：`message_sent`、`partial_completion` 和克制通知。

### 3.2 `crystal_fm`

- 原理：多算子 FM + 非整数比 inharmonic resonator；
- 材质：清晰数字玻璃、短促晶体衰减；
- 语言：高频必须短而可控，禁止尖锐持续线和简单升降调；
- 适合：`sync_complete`、`search_results_empty`、数字连接状态。

### 3.3 `mechanical_physical`

- 原理：确定性接触激励 + mass/spring/latch/slide 物理启发模型；
- 材质：轻型闩锁、滑块、触点、阻尼金属，不使用随机杂物层；
- 语言：每次撞击必须有可解释物理来源，禁止为了“机械感”堆噪声；
- 适合：`screen_locked`、`power_connected`、设备接入。

### 3.4 `warm_subtractive`

- 原理：带限 triangle/saw voice → state-variable low-pass → envelope → 轻度确定性饱和；
- 材质：温暖模拟脉冲与稳定低中频；
- 语言：禁止 hum、DC、过长尾音和只靠降低 cutoff 伪装风格；
- 适合：`service_login`、`suspend_entered`、阶段性完成。

四个 renderer 必须位于独立模块，不能再次落入一个 `source_sample(engine_enum, ...)` 函数。可复用数值工具（WAV 编码、限幅、meter），不可复用决定声音身份的 carrier/voice/event renderer。

## 4. 主题事件映射与缺失行为

遵循 [freedesktop Sound Theme Specification](https://specifications.freedesktop.org/sound-theme/latest-single/) 的映射思想：

- 主题显式列出 supported event IDs；
- 未实现事件返回 typed `unsupported_event_for_theme`；
- UI 必须显示“不支持”，不能自动使用 Neutral、父主题或另一个主题的声音；
- 只有未来经人工批准的显式 inheritance 才允许回退，并必须向用户显示真实来源主题；
- 同一功能跨主题只共享语义验收条款，不要求相同脉冲数、时长、音高轮廓或动作数量。

## 5. 架构身份门禁

在人听前必须自动证明：

- 四个 engine IDs 对应四个独立实现模块；
- 四个 signal graph fingerprints 唯一；
- 不存在共享的完整 carrier/source function；
- 同一标准激励下，四个 engine probe 的谱质心轨迹、瞬态密度、衰减形态与 modulation signature 不同时落入同一聚类；
- event score fingerprint 由主题自己拥有；
- 任一未支持 event 必须 fail closed；
- 机器仍不得授予“风格好听”“功能准确”或生产资格。

`WAV SHA !=`、低相关度和频谱差异只作为附加证据，不再单独构成风格独立性证明。

## 6. 主题局部污染门禁

- `soft_modal`：限制攻击尖峰、持续高频噪声和过长释放；
- `crystal_fm`：限制刺耳频带驻留、非预期侧带和高频能量持续时间；
- `mechanical_physical`：限制无因果接触次数、重复弹跳、随机碎屑声和未收束振铃；
- `warm_subtractive`：限制 DC、hum、aliasing proxy、低频拖尾和饱和失真；
- 全主题：PCM24/48 kHz、无 clipping/non-finite、响度一致且符合操作频率下的舒适度。

## 7. 最小人工验收，不再使用同质大矩阵

架构门禁通过后，仅生成 12 条：

- 一个共同锚点 `device_added`：四个主题各一条，用于直接判断主题是否真正独立；
- 每个主题再生成两个 theme-native 功能，共八条：
  - soft modal：`message_sent`、`partial_completion`；
  - crystal FM：`sync_complete`、`search_results_empty`；
  - mechanical physical：`screen_locked`、`power_connected`；
  - warm subtractive：`service_login`、`suspend_entered`。

每条页面必须先写清功能目的、因果动作、预期风格身份、明确禁止内容；人工判断功能、内容逻辑、独立风格、污染、舒适度和可用性。

停止规则：任意两套主题仍被听成“同一声音稍改音色”，立即停止整轮并退回 engine architecture，不继续微调音高/响度/滤波，也不让人工听完剩余项目。

## 8. 退出条件

- Batch 48 已被正式标记退役；
- 四套独立 renderer、theme registry 与 unsupported 行为实现并通过测试；
- 架构身份审计通过；
- 12 条固定样本的人工验收完成；
- 只有整套主题通过，才可进入标准模板选择；单条通过不能推导整套主题通过；
- 未批准主题继续保持开发态，生产路径不可达。
