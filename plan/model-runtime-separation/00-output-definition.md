# Timbre 软件运行包与大模型分离输出定义

> 日期：2026-08-09  
> 状态：源码分离架构已实施；RAR、真实 ModelPack 归档与发布 trust pins 尚未实施  
> 未来输出暂存路径：`D:\WorkWork\Assist\music_and_sound\BBBBILD_SOUND`  
> 本次动作：只记录；不创建、不写入、不清理该目录，不移动模型，不生成 RAR。

## 结论

该思路可行，并且适合 Timbre 同时依赖多个大型本地模型的产品形态。软件界面、控制逻辑和通用运行支撑与大模型权重分开分发，可以让用户只下载自己需要的模型，也避免每次软件升级都重复下载大体积模型。

分离后仍通过版本化 `ModelPack` 合同保持关联，而不是依靠源码仓库中的固定绝对路径。软件必须能够在没有任何模型的情况下启动、配置和查看模型状态；只有进入具体生成动作时，才根据任务要求检查对应模型。

## 用户所定义的最终交付物

未来 `BBBBILD_SOUND` 中的交付定义为：

```text
BBBBILD_SOUND/
├─ Timbre-Software-Portable-<app-version>-win-x64.rar
├─ Timbre-Model-<model-pack-id>-<model-version>.rar
├─ Timbre-Model-<another-model-pack-id>-<model-version>.rar
├─ package-index.json
└─ SHA256SUMS.txt
```

固定规则：

1. 软件部分只有一个独立 RAR，不包含任何大模型权重。
2. 每个大模型独立为一个 RAR；不能把多个大模型合并成一个总模型包。
3. “不需要安装包”解释为便携式解压即用：用户解压软件 RAR 后直接运行 `Timbre.exe`，不使用 MSI、Setup、系统服务安装或注册表安装流程。
4. RAR 是下载/分发容器，不是当前应用内置安装格式。用户使用本机 RAR 工具解压，Timbre 读取并验证解压后的 ModelPack 目录。
5. `package-index.json` 与 `SHA256SUMS.txt` 用于描述软件/模型版本兼容关系和校验每个 RAR；它们不是额外的模型合包。

## 建议的解压后目录

软件 RAR 解压后形成完整的便携式运行目录：

```text
Timbre/
├─ Timbre.exe
├─ runtime/                 # 通用运行环境、worker supervisor、共用工具
├─ workers/                 # 软件版本锁定的 worker 协议与入口
├─ modelpacks/              # 初始可以为空
├─ app-data/                # 首次运行时创建
└─ README-模型安装说明.txt
```

每个模型 RAR 内部自带不会与其他模型冲突的顶层目录；用户把它解压到 `Timbre\modelpacks\`：

```text
<model-pack-id>/
└─ <model-version>/
   ├─ modelpack.json
   ├─ modelpack.sig.json
   ├─ weights-or-model-files/
   ├─ model-specific-runtime/   # 仅在该模型确有独立依赖时存在
   ├─ licenses/
   └─ notices/
```

通用可复用运行环境放在软件包；互相冲突或必须精确绑定的模型专用运行依赖可以随该模型 RAR 一起交付。无论放在哪一侧，可执行入口、协议版本、文件清单和兼容范围都必须由 manifest 明确声明，不能靠猜测目录。

## 软件与模型保持关联的方式

软件不得只用“目录存在”判断模型已经安装。每个 ModelPack 至少需要声明并验证：

- `pack_id`、模型版本和 manifest schema 版本。
- 支持的任务，例如 `music` 或 `sfx`。
- 兼容的 Timbre 应用版本范围与 worker 协议版本。
- 所需运行时类型和精确版本。
- 最低 RAM、VRAM 和其他硬件条件。
- 每个必需文件的相对路径、bytes、SHA-256 和角色。
- 模型、代码、依赖与输出的许可证结论及本地 evidence。
- `network=none`、禁止安装脚本和受限写入范围。

软件包和模型包可以独立升级，但任何不兼容组合必须在生成前阻断，不能尝试模糊兼容、自动下载或切换到其他模型。

## 缺少模型时的产品行为

软件没有模型时仍应正常启动，允许用户：

- 查看软件界面和版本。
- 配置 Prompt Provider。
- 查看每项能力需要哪些 ModelPack。
- 查看已安装、缺失、损坏、不兼容和硬件不足状态。
- 打开模型放置目录和本地安装说明。

用户点击生成前执行本地 admission preflight：

1. 根据请求确定必需模型和可选资源包。
2. 验证 ModelPack 身份、版本、文件大小、SHA-256、运行时、许可证和硬件要求。
3. 缺失时不创建 Job、不启动 worker、不占用 GPU。
4. 专家模式应在调用 Prompt Writer 之前完成该检查，避免已经联网写 Prompt 后才发现不能生成。
5. GUI 显示清晰提示，例如“音乐模型 ACE-Step 尚未安装，无法生成音乐”，并给出预期目录和对应模型包名称。
6. MCP 返回稳定的机器可读错误和缺失项列表；建议目标错误码为 `MODELPACK_NOT_INSTALLED`，损坏/不兼容继续使用分类错误。
7. 可选支撑层缺失只阻断请求该支撑层的任务，不能错误阻断不需要它的纯模型生成。

## 已解决的源码差距与仍未完成的交付差距

本轮已经完成：

- portable/sourceDevelopment 运行根合同；portable 不读取仓库 `offline-cache`，legacy 只在显式源码模式生效。
- desktop/MCP 生产组合共享同一只读 ModelPack inspector，无模型可构造并查询双 missing。
- ACE-Step 音乐与 Stable Audio 3 SFX 的独立状态、生成前 admission、专家联网前 admission 和 engine 每 Job 重验。
- 人工解压目录的 manifest、catalog pin、hash、binding、路径、版本和预算验证；GUI/MCP 状态与机器错误已接入。

当前仍不能直接宣称完成便携式发布，原因是：

- 尚未为真实 ACE-Step、Stable Audio 3 产物建立并批准发布用 manifest、许可证闭包、兼容矩阵和不可变 trust catalog pins；默认生产 catalog 仍为空。
- 尚未组装实际 portable 软件目录，也未在干净机器上执行真实模型/GPU/ProjectDocument 恢复验收。
- 当前应用内 archive installer 仍读取 ZIP；本输出定义要求用户先人工解压 RAR，再由现有目录 inspector 验证。若以后要求应用直接导入 RAR，需要单独实现和安全审计。
- 未生成任何软件 RAR、独立模型 RAR 或 `BBBBILD_SOUND` 输出。

## 后续输出顺序（本轮后仍不执行）

1. 为 ACE-Step、Stable Audio 3 的实际分发内容分别建立 manifest、许可证闭包、兼容矩阵和发布 trust pins。
2. 组装不含模型权重的 portable 软件目录，并注入真实不可变 catalog。
3. 分别组装每个模型的独立 ModelPack 目录，验证单能力解锁以及删除、损坏、替换后的重新阻断。
4. 在干净目录验证软件/模型版本兼容、完全离线运行、真实 GPU 生成和 ProjectDocument 恢复。
5. 最后才使用本机 RAR 工具为软件目录和每个 ModelPack 分别生成 RAR，并写入 `BBBBILD_SOUND`。

## 本轮始终未授权且未执行

- 不向 `BBBBILD_SOUND` 放置任何文件。
- 不创建或覆盖任何 RAR。
- 不移动、复制、删除或重排 `offline-cache` 中的模型和运行环境。
- 不进入 MSI、安装器、签名或公开发布工作。
