# Batch 62 — dry-tactile 双态开关物理事件研究与冻结边界

## 为什么允许重新开始

Batch 60 的停止规则禁止第四次立即生成，但允许先做参考与物理事件研究。Batch 61 又把两种已知失败前移成机器阻断，因此本批不会靠用户继续听相同错误来搜索参数。只有新的物理结构、事件谱和真实 PCM 同时通过机器门禁，才允许构造一条新试听候选。

## 一手资料结论

Omron 的 Basic Switch 技术说明把一次开关行程区分为 pretravel、operating position 和 operating position 之后的 overtravel；开关到达 operating position 时，接触件发生 snap，力会突然变化并产生 switching sound，之后 actuator 仍可继续移动至 total travel position。这个结构说明：

- 可听的前段来自到达 operating position 之前的受压与预行程；
- 主要卡点来自同一机构在 operating position 的突然力变化；
- 末端落位属于 snap 后的 overtravel/接触力建立，不能作为无来源的第二个撞击叠加。

来源：[Omron — Technical Explanation for Basic Switches](https://www.ia.omron.com/data_pdf/guide/29/microswitch_tg_e_3_2.pdf)。

物理声音合成研究进一步区分持续 contact 与瞬时 impact：contact 应随相对速度、法向力和表面状态连续更新；impact 是短时动量交换；接触还会提高物体的有效阻尼。接触速度驱动的细小表面结构可以形成微碰撞序列，但随机颗粒或长时间摩擦会产生错误材质联想。modal resonator 应由真实接触/加速度激励，而不是自行发声。

来源：[Physically Motivated Environmental Sound Synthesis for Virtual Worlds](https://link.springer.com/article/10.1155/2010/137878)。

## 新的冻结事件结构

事件仍保持两个可听动作，避免为了展示技术而扩成三段故事：

1. `control_press`：约 30–125 ms。手指驱动聚合物控件经过 pretravel，受力逐渐建立；只允许短促、低能量、与位移绑定的接触纹理和阻尼体响应，禁止平滑低频持续音、白噪声、木材摩擦或独立敲击。
2. `detent_engage`：约 125–245 ms。同一 bistable coordinate 越过不稳定中心并加速，激励一次主要卡点；随后 overtravel 使接触力快速建立并阻尼落位。落位必须由剩余速度/接触力产生，不能触发第二个独立 hit。

两阶段共享同一个 `over_center_switch_state`。transition 必须为 `continuous_transfer`。

## 新 renderer 机制

- 以一个用户驱动位移和一个带质量、弹簧、阻尼、过中心负刚度的内部坐标描述开关；
- pretravel 的可听能量来自压缩力变化与少量确定性表面起伏，不使用随机噪声；
- snap 的激励来自内部坐标加速度和弹簧力突然释放；
- overtravel seat 的激励来自同一坐标碰到软限位后的接触力；
- 所有激励进入短衰减、低金属感的 modal bodies；公共处理只做 DC、峰值和 WAV 安全，不制造材质身份。

## 机器边界

- 文件约 320–360 ms；有效机械动作 90–240 ms；
- `control_press` 与 `detent_engage` 都必须拥有可听能量、有效时长和相对峰值；
- 相邻 phase RMS contrast 必须落入 checked-in exact contract；
- 不能重现 Batch 59 的长平滑压力释放，也不能重现 Batch 60 的单 click phase collapse；
- 任一门禁失败时禁止生成 review page。

## 人工边界

机器通过只证明两段设计确实进入了声音，并且来自连续状态。用户最终只需判断一次：是否听成短促干爽的开关预行程与卡点落位、是否属于 dry-tactile 家族、是否舒适且可用于产品。该判断不能由指标代办。
