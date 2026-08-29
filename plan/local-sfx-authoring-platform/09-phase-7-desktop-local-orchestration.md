# Phase 7：Desktop、IPC/MCP 与本地编排

## 1. 目标

把已证明的服务接入 Timbre 最小正式入口，同时保持本地、安全、可恢复和 fail-closed。Desktop 不先于 CLI/domain service，也不为未选择的 adapter 预建复杂页面。

## 2. Desktop 工作区

### 2.1 任务与引擎

编辑/选择 intent、event score、theme/material/profile，并显示匹配引擎的 operational state、exact qualified cells 与阻断原因。MVP 合并事件设计和引擎中心，避免两套导航；不得把一个 cell 的质量结论涂成整个引擎绿色“已合格”。

### 2.2 Source 与 composition

合并 authoring job、manual intake 和 1–4 层图：页面显示 attempt、原件、normalization、source eligibility、graph revision 和技术结果；失败不自动切换 provider。

### 2.3 试听与结果

只展示服务器返回的受信 managed artifact；正式 blind review 使用独立 hash-bound package，并明确 pass/reject/blocked 与下一授权动作。

## 3. IPC/MCP 边界

MVP 只扩展 Desktop 私有 IPC，不新增公开 MCP surface：

- `get_local_sfx_engine_overview`
- `submit_local_sfx_authoring_job`
- `get_local_sfx_authoring_job`
- `import_local_sfx_artifact`（Desktop capability token only，不作为通用 MCP 路径入口）
- `prepare_general_game_source_layer_review`（只调用 Phase 6A 的唯一 package builder）
- `create_sfx_causal_composition`
- `prepare_sfx_final_review`：domain-routed；system interaction 只调用现有 constructor，其他领域使用自己的 versioned final-review service

只有 Desktop 纵切稳定、外部总控确有同一用例且完成独立安全审查后，才考虑把其中的有限命令加入 MCP；file picker/intake token 永不作为通用 MCP 本机路径入口。

命令名称以实施时现有公开 surface 审查为准。若扩展既有命令能保持语义，优先扩展；不能为了减少命令数量混淆不同 authority。

所有新公开命令继承 external orchestration V1 的 requestId 幂等冲突、workflowId、registered delivery root、安全相对路径、single-writer 和 structured-content parity；不能另造较弱语义。

## 4. 安全输入

外部调用只能使用：

- requestId；
- ProjectDocument 内的 intent/score/engine token；
- managed relative output ref；
- 有限枚举和 schema 化参数。

禁止传入 executable path、license key、任意 patch path、shell command、TCP host、公网 URL 或无界 processor graph。

## 5. 本地服务

- TCP adapter 只连接 loopback；
- review server 只绑定 `127.0.0.1`；
- 端口动态登记并显示；
- package write-once 全部提交完成，或触发 terminal stop 后关闭服务；单 item 部分状态不得误关；
- 不提供公共生成与下载 endpoint；
- 页面/manifest/audio 启动时验证并缓存，服务期防 TOCTOU。

## 6. ProjectDocument

所有 IPC command 先读取当前 revision，应用 domain service，再 CAS 写回。Desktop 只是投影，关闭/重启后必须从 ProjectDocument + managed artifacts 恢复。generation、review、postproduction、local provenance 各写自己的唯一 owner；跨 owner 只保存 hash 引用，不双写对象。不得以 React state、浏览器 localStorage 或工具临时目录作为事实源。

## 7. 权限与用户动作

应用不能自动：

- 接受第三方 EULA；
- 输入/读取明文 license key；
- 开启公网或改变防火墙；
- 下载软件/patch；
- 把 evaluation-only 资产晋级；
- 提交人工评分；
- 将项目音频加入训练集。

## 8. 完成标准

三个最小工作区可完成 Q1/Q2 纵切并从 ProjectDocument 恢复；无第三方工具、许可证过期、工具未启动、网络验证失败、served artifact 被篡改等状态都能结构化呈现。高级 engine center、16 层 UI 与公开 MCP 不属于 MVP。
