# Batch 24 — 系统交互 hybrid / asset-backed 开发计划

## 0. 目标与资格边界

- 状态：`completed_failed_human_gate`；
- 目标：验证“抽象 tonal grammar + 许可素材支撑 micro-foley + 事件专用 DSP”能否解决 hover/select，并把 progress 拆成可理解的具体语境；
- 固定人工上限：4–6 组，本批仅允许一次；
- 当前 `qualification_granted=false`；
- 本批不直接扩张公开事件 enum，不修改现有 v1 资格。

## 1. 来源闭包

首个权威素材源冻结为 Kenney `Interface Sounds 1.0`：

- 官方页面：`https://kenney.nl/assets/interface-sounds`；
- 官方下载：`https://kenney.nl/media/pages/assets/interface-sounds/fa43c1dd4d-1677589452/kenney_interface-sounds.zip`；
- 页面文件数：100；
- 页面许可证：Creative Commons CC0；
- archive SHA-256：`f2193d072726d6758a5f7871b2dcc54dcce0d5c35c6f0a62f92549b327c81232`；
- archive 内 `License.txt` SHA-256：`f7966c773bbed0eca6a9c75081c44a178b38eae112724dbb5fdfbd4192d118a9`；
- 原始包版本：1.0，创建日期 2020-02-11。

素材只进入 source staging 和 hash-bound registry。生产候选使用固定 FFmpeg 构建转为 48 kHz、stereo、PCM24 后再由 Rust 读取；不在运行时联网，也不依赖原始 OGG decoder。

## 2. Hybrid 路由

### 2.1 保留 tonal DSP

- toggle_on/off、confirm、error、warning：状态方向是主要语义，保留已验证的 tonal grammar；
- notification：采用 Batch 23 验证有效的低音区、强阻尼、低高次泛音配方；
- 这些事件不因 hybrid 架构而强制加入拟物素材。

### 2.2 Asset-backed micro-foley

- hover：极短、低强度界面触点素材，DSP 只做响度、频谱软化和极轻空气层；
- select：短接触/选择素材提供真实瞬态，DSP 只做实体感、阻尼和响度；
- 禁止再用阻尼正弦或带限噪声自行冒充薄片、鼓膜或按钮材质。

### 2.3 Progress 语境拆分

`progress_tick` 不再作为单一事件继续开发，拆成四种产品语境：

1. `progress_increment`：确定进度条增加一个可见增量；短促、可重复，不表示完成；
2. `workflow_step_advanced`：向导/安装流程进入下一步骤；含移动和落位，比 increment 更长；
3. `background_working_loop`：持续处理中；属于 loop/ambience 路径，不进入本批 one-shot 测试；
4. `progress_complete`：复用 confirm/achievement 语法，不新造 progress 音效。

本批只实现前两种 one-shot 诊断，后两种保持现有路由或 blocked。

## 3. 固定开发候选

进入 source characterization 的文件固定为：

- `click_001.ogg`、`click_002.ogg`；
- `select_001.ogg`、`select_002.ogg`、`select_003.ogg`、`select_004.ogg`；
- `tick_001.ogg`、`tick_002.ogg`、`tick_004.ogg`；
- `scroll_001.ogg`、`scroll_002.ogg`、`scroll_003.ogg`。

自动特征只用于排除超长、静音、削波、过亮或重复源。最终候选选择规则在生成试听页前冻结，不允许人工试听后换文件。

## 4. 开发与自动门槛

1. canonical source registry：URL、版本、许可证、archive/license/source hashes；
2. pinned FFmpeg canonicalization：48 kHz、stereo、PCM24；
3. Rust hybrid renderer：source hash/path identity、trim、fade、EQ、响度和轻量事件层；
4. 两次完整生成 byte-stable；
5. WAV 合同、clip/DC/peak、非静音、source lineage 全部通过；
6. hover/select 必须与 Batch 22 失败锚点波形不同；
7. progress 两种语境必须在 ID、目标描述、时长和结构上明确分离；
8. 自动门槛失败时不生成用户页面。

## 5. 有限人工包

若自动门槛通过，只生成一次固定小包：

- hover：Batch 22 失败锚点 vs hybrid candidate；
- select：Batch 22 失败锚点 vs hybrid candidate；
- progress_increment：两个预冻结 source-backed 方案或一个方案与明确基线；
- workflow_step_advanced：两个预冻结 source-backed 方案；
- 可选 1–2 个已通过锚点用于听觉校准，总组数不得超过 6。

用户只评价语义、结构、舒适度、可用性和成对偏好。页面不授予资格；失败后不在本批追加第二个人工包。

## 6. 退出条件

- 若 hover/select 至少一个 hybrid 方案稳定语义通过，且两个 progress 语境中至少一个成立，则 hybrid 架构可进入后续正式开发计划；
- 若 hover/select 仍同时失败，说明通用 UI 素材包仍不足，下一步需专门录制/采购对应 micro-foley，不再继续合成或换通用包；
- 无论结果如何，toggle/notification 的既有结论保持独立，不做全局架构迁移。

## 7. 最终状态

- 2026-08-22 固定人工包已完成 4/4 组、8/8 条；
- hybrid 仅 hover 语义通过，select 失败，两个 progress 语境均失败；
- `hybrid_route_granted=false`、`qualification_granted=false`；
- Batch 24 内禁止追加第二轮人工包；
- 通用 UI 素材包按文件名和机器特征映射事件的方法已被证伪，后续必须先建立事件专用、经过感知筛选的来源，不得继续让用户承担素材搜索门禁。
