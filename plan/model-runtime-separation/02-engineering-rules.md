# Portable Runtime + External ModelPack 工程规范

> 本规范对本轮所有子 Agent 强制生效；与用户明确要求冲突时以用户要求为准。

## 1. 职责和协作

1. 主 Agent 只编写计划、规范、任务书，派发任务，读取/审查 diff，运行验收并下发返修；不直接实现源码。
2. 子 Agent 只实现任务书授权范围，不自行扩展产品范围，不替主 Agent宣布整轮完成。
3. 每批只允许修改任务书列出的区域。发现必须跨区时先报告，不抢改其他批次文件。
4. 工作区已有大量未提交内容，全部视为用户资产。禁止 reset、checkout、clean、批量恢复或删除不明文件。
5. 完成报告必须列出修改文件、关键决策、执行命令、结果、剩余风险和未触碰范围。

## 2. 不可触碰内容

- `offline-cache/**`：只读，不复制、不改名、不删除、不哈希全量扫描真实大模型，除非测试明确只读且必要。
- `BBBBILD_SOUND/**`：本轮零写入。
- 真实模型权重、用户音频、法务证据和历史 `.project-evidence`。
- RAR、MSI、Setup、签名、发布和在线下载。
- Prompt Provider API Key 明文、Credential Manager secret。

## 3. 架构边界

1. application 只定义模型能力、状态、错误和 port，不依赖 `std::fs`、Tauri、Python 或仓库路径。
2. infrastructure 负责路径解析、manifest/binding/文件验证和具体 engine runtime resolution。
3. IPC/MCP 只做 DTO 与错误映射，不复制 admission 业务规则。
4. React 只展示状态和做提前禁用；后端 admission 始终是权威安全边界。
5. `ProjectDocument` 继续是任务/资产事实源；模型库存是运行环境投影，不写入 ProjectDocument。
6. 生产启动不得因模型缺失 panic。配置错误可返回明确启动错误；模型缺失属于可运行状态。

## 4. 路径安全

1. 所有外部 root 必须是绝对目录并 canonicalize；拒绝相对路径和文件路径。
2. ModelPack 内路径只允许普通相对组件；拒绝盘符、UNC、绝对路径、空组件、`.`、`..`、控制字符和 Windows 设备名。
3. 逐级处理目录，禁止先通过 symlink/junction 创建到根外再检查。
4. 对现有目录和文件使用 canonical containment；Windows reparse/symlink、Unix symlink 都不得逃出 pack root。
5. worker、python、model、source 路径必须来自已验证 binding，不能接受 GUI/MCP 参数。
6. 不通过 shell 拼接或执行用户路径；进程继续使用 argv。

## 5. ModelPack 完整性

1. `installed` 必须同时满足 manifest、signature/catalog pin、binding、声明文件、bytes、SHA-256、协议、许可和兼容性检查。
2. 目录存在不等于安装成功；缺 control file 是 invalid，不是 installed。
3. 扫描必须有数量/单文件/总字节预算，避免无界内存和目录炸弹。
4. 拒绝未声明的 payload、符号链接、junction/reparse escape 和重复规范化路径。
5. 版本选择必须确定性；相同输入每次选择同一最高兼容版本。
6. 检查失败不得删除、修复或改写用户模型目录。
7. 运行前重新验证关键 binding/control 文件或其不可变指纹，避免 TOCTOU 后启动错误文件。

## 6. Admission 与网络红线

1. 音乐、SFX 分别门禁，不得一个模型缺失阻断另一个已就绪能力。
2. admission 失败不创建 Job，不写 ledger，不启动进程，不占 GPU。
3. 专家模式必须在 Prompt Writer 请求前检查音乐模型；远端仍只允许 `prompt`/`lyrics`。
4. Provider 测试仅测试 Prompt Writer，可在模型缺失时使用。
5. 禁止自动下载模型、运行时或依赖；禁止网络 fallback 和远程生成音频。

## 7. 合同与兼容

1. Rust/IPC/MCP/TypeScript 使用明确 DTO；公开 JSON 使用既有 camelCase，ModelPack 文件沿用 schema 的 snake_case。
2. serde 输入结构使用 `deny_unknown_fields`；新增可选持久化字段必须有安全默认值。
3. 既有 11 个 MCP 工具保持兼容；新增工具只能增加，不能重命名或改变旧请求含义。
4. 错误必须有稳定 code；UI 不靠解析英文 message 决策。
5. 不把本机真实绝对模型路径写进 ProjectDocument、Job 输入或远端 Prompt。

## 8. 测试规范

每批至少覆盖：

- 正常路径。
- 缺失、损坏、不兼容路径。
- 恶意/越界路径。
- 无副作用断言。
- 旧合同回归。

只使用临时小型 fixture，不复制真实模型。测试必须清理自己创建的临时目录；不得清理仓库或用户目录。

最终要求：

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test --workspace --locked --offline
npm.cmd run check:workspace
npm.cmd test
npm.cmd run build --workspace apps/desktop
python -m compileall -q tools
```

本机 clippy 若仍不可用，记录工具链事实，不联网安装。

## 9. 禁止伪完成

- 只有 UI 提示但后端仍可入队，不算完成。
- 只有目录存在检测但未做 hash/manifest/binding，不算完成。
- 通过 legacy `offline-cache` 静默兜底掩盖 portable 缺模型，不算完成。
- 单元测试通过但无模型启动仍 panic，不算完成。
- 子 Agent 声称通过但未提供命令输出或主 Agent未复核，不算完成。
