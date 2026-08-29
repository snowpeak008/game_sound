# Phase 4：GameSynth 本地适配器（可选轨）

## 1. 前置授权

本阶段只有在用户自行合法安装、接受条款并完成许可后才能进行真实运行。Codex 不购买、不输入许可密钥、不替用户接受 EULA、不绕过联网验证。

本阶段是可选轨，不阻塞核心 MVP。没有购买/安装时只保留 `not_selected | missing | available_manual`，不预先实现复杂 Windows runtime observer，也不要求用户为了完成核心平台购买软件。

由于根网络政策当前只允许 Prompt Writer 联网，用户一次运行授权不足以改变架构。真实自动适配前必须先批准独立 ADR/基线修订：联网者只能是用户手动启动的 vendor process，Timbre 只连 loopback；portable runtime 与无人值守 MCP 永久阻断；进程、域名、时段与日志范围有明确边界。没有该 ADR 时只允许 manual intake。

## 2. 接入模式

优先使用官方 localhost TCP API；只有 exact 版本官方提供且许可允许时才使用命令行版本。适配器不进行 UI 自动点击，不读取在线 patch repository 作为隐式依赖。

按三步升级，不能跨级：

1. **协议层**：fake server 完成命令/超时/编码测试，不接真实软件；
2. **交互式本机层**：用户启动已授权软件，Timbre 只做握手与一个预登记 render；
3. **产品集成层**：只有第二步输出在 exact 人审中证明有独立价值，才接 Desktop 与长期状态恢复。

## 3. 预检

1. exact executable/version/SHA/签名，以及 vendor/user-controlled DLL/plugin/config/patch 的静态 closure；OS 组件另绑定 `windows-os-module-trust-policy.v1` 的 exact ID/version/SHA；
2. `get_version`、`get_commands`、`get_models` 握手；
3. 地址必须是 `127.0.0.1`，端口来自用户设置且在受控范围；监听 socket 必须证明属于受检实例：listener PID/start-time → canonical image path → bytes/hash/signature，并在 render 前后防 port reuse；
4. patch 为用户自有或有明确项目使用权；
5. rendering folder 在本次 staging 根；
6. 采样率、variation、meta parameter、automation curve 支持被显式探测；
7. 禁止的命令不进入 allowlist；
8. 网络/许可证状态以真实探测记录，不自动修复。

## 4. Adapter 合同

`GameSynthExecutionRequestV1` 保存：

- vendor/user-controlled static closure、OS trust-policy SHA 与 preflight observation receipt；
- patch bytes/SHA 与来源类别；
- model name；
- meta parameters、automation curves、variation；
- sample rate、duration/output policy；
- source intent/score hashes；
- rights decision。

唯一 `GameSynthRuntimeClosureObserverV1` 写 observation receipt。终态只能是 `not_observed_phase0 | observation_unavailable | observed_pass | observed_unknown_non_os_module | observed_drift`。`not_observed_phase0` 条件分支固定 `observedAtStage=null` 且没有模块清单；其他分支必须另存 `observedAtStage=preflight | post_execution`、枚举 API/进程位数、access result、policy ID/SHA 和被观察模块清单。cross-bitness、access denied 或枚举不完整都只能写 `observation_unavailable`，不能降级为 pass。

执行 receipt 保存全部回显、命令序列摘要、输出 WAV hash、运行前后 observation receipt hashes 和失败位置。模块快照只是 bounded observation，不能证明 Windows 进程从未动态加载其他模块。日志不得包含 license key 或用户隐私路径。

## 5. 离线与产品边界

官方说明 GameSynth 需要联网做许可验证，因此默认状态是 `source_development_network_validation_required`。只有网络 ADR 已批准且用户另行授权后，才可做一次断网实机试验：先由用户合法启动并验证，再断网重启/渲染，记录结果。即使短期可离线，也不能自行推断长期、换机或生产环境行为。

未取得明确产品离线授权前，Desktop 只能在开发工具区显示它；portable runtime 和无人值守 MCP route 保持阻断。

## 6. 权利门禁

- CLI/TCP 只供本机个人使用，不开放公共生成服务；
- 不把 GameSynth binary、官方 preset 或 repository patch 随项目分发；
- 官方 preset 生成物与用户自制 patch 生成物分开标记；
- sound-library 权利保存 source class、required credit/notification 和证据条款；用户自制 patch 的条件性允许不能压成裸 `allowed`；
- 未经 Tsugi 书面授权，patch 和生成音频 `modelTraining=denied`；
- 声音库/asset store 的条件不等于当前项目使用条件。

## 7. 测试

- fake TCP server 做协议、超时、长响应、错误编码、未知命令测试；
- production 只连 loopback；
- 假进程占用端口、PID/image 漂移、render 中 port reuse 均阻断；
- 版本/命令集漂移阻断；
- executable 与每个已声明 vendor/user-controlled DLL/plugin/config/patch member 的漂移都阻断；
- execution 前出现 `observation_unavailable | observed_unknown_non_os_module | observed_drift` 时写 `preflight_blocked`，不得启动 attempt；只有在 durable `execution_started` 之后首次发现未知/漂移，才写 `failed_after_start_non_retryable` 并阻断后续；
- OS 模块只有 canonical path 位于 policy allow roots、无 reparse/redirect、文件 identity 重验一致且 Microsoft embedded/catalog signature 在 offline/cache-only 模式通过时才被当作 OS trusted；验证不得为取证而联网；
- patch/输出 hash 漂移阻断；
- server 在 render 后断开时标记 `failed_after_start_non_retryable`；
- license/network 状态不能降级为“模型 fallback”；
- 真实 smoke 只生成一个预登记 job，不补抽 variation。

## 8. 完成标准

适配器可以诚实结束为 `not_selected`、`missing`、`blocked`、`available_manual` 或 `available_automated`。只有 static closure、OS trust-policy、`observed_pass` 与一个真实 render receipt 全部闭合才可称本次运行可用；这仍不等于音质合格，也不等于穷举证明所有未来动态模块。未出现人耳价值信号时不进入第三步产品集成。
