# 决策门与用户授权清单

## 1. 本计划当前授予的内容

当前只授予“保存设计与开发计划文件”。以下所有门均保持关闭。

## 2. 必须停下等待用户的门

### G0 外部代码/工具获取

只有用户选择对应可选轨后，才在 clone UI SFX、下载 ChipTone 或任何安装包前提交 exact URL、revision/version、服务器可见 payload 清单/元数据、已知总 bytes、许可证和目标目录。核心 MVP 不触发 G0。商业 installer 在未下载前无法知道的 archive 内部清单不得伪造。

### G1 商业软件购买

GameSynth、Tsugi DSP、Krotos 的购买/教育申请由用户决定和操作。Agent 不下单、不提交学生证明、不接受续费。

### G2 EULA 与许可激活

用户亲自阅读、接受、输入 license key、登录，或操作该 exact 产品适用的 iLok/自有授权工具。Timbre 与 Agent 不保存明文密钥。

### G3 网络验证

对需要联网激活/验证的工具，先提交独立网络 ADR/基线修订，列出 vendor process、域名/行为、时段和测试目的。Timbre 只连 loopback；portable 与无人值守 MCP 保持阻断。用户单次授权不能自行改写根网络政策。

### G4 第三方真实渲染

首次真实 render 前冻结一个 job、参数/patch、attempt=1、输出目录和停止规则。失败后不自动补抽。

### G5 人工试听

试听包准备完毕后只启动本地服务并等待用户。Agent 不代填人耳答案，不用对话评论推断未提交字段。

### G6 训练数据与模型适配

当前固定 `trainingIntakeAuthority=false`，没有训练 route，也不扫描项目资产。本地工具生成音频不会自动进入 LoRA。任何训练意图先创建新的训练 intake 计划，再需要：

- 每条资产 `modelTraining=allowed`；
- 音频内容、时间段、事件逻辑与质量标注；
- family/task 级 train/validation/sealed holdout；
- exact parent/host/adapter 计划；
- 用户再次明确授权下载 base 和开始训练。

GameSynth 与 Tsugi DSP 输出在没有书面授权时不得训练。

### G7 发布

安装器、签名、RAR、外部 ModelPack、`BBBBILD_SOUND`、第三方 binary bundling 和公开 MCP 服务均不属于本计划自动后续。

## 3. 预先冻结的选择规则

- 有多个质量候选并列时保留所有 nondominated 候选，不由 Agent按价格单选；
- 闭源工具缺失时不补一个“相似免费工具”改变范围；
- 自动化证据不足时降为 manual intake；
- 网络/权利未知时阻断；
- 一个 provider 失败时不 fallback；
- 一个候选 reject 后不自动生成下一条；
- 同字节或 `candidateCoreIdentity` 相同不重开资格；只改变播放编码、audition transform 或 attenuation derivative 不产生新 core。相同 engine/mechanism 的真实不同 causal cell 不自动阻断；
- 机器通过只允许送人耳。

## 4. 实施时的第一次授权请求

下一步如果用户要求真正开始开发，应只执行 Phase 0A：

1. 只读枚举仓库现有 authority、可复用代码和本机基础工具链；
2. 写第一方/核心 inventory 与 contract-gap 报告；
3. 第三方对象只写 `not_selected | missing | requires_jit_intake`，不扫描安装目录；
4. 不下载、不启动、不联网验证。

Phase 0A 报告通过独立审查后，再请求 Phase 1A 最薄合同授权。选择可选轨时另做对应 0B/G0–G4，不把商业软件事实冻结放在第一条可听纵切之前。

## 5. 当前明确排除

- VberAI；
- Krotos 破解或任何非官方许可绕过；
- ChipTone 逆向 CLI；
- GameSynth 公网生成服务；
- 未授权第三方输出训练；
- 把 UI SFX 直接作为产品音效库；
- 恢复 SA3 Prompt 文字迭代；
- 自动继续下一条声音。
