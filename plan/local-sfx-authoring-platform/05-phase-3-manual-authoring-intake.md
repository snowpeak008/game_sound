# Phase 3：本地人工创作与自有音频导入

## 1. 目标

用最低风险建立第一条 real non-system source：把用户自录、自制或从合法本地工具导出的音频纳入同一资产与审核系统，而不是先等待商业自动化。

## 2. 工具范围

- `user_owned_recording`：用户自己录制、权利清楚的 source；
- `user_authored_local_render`：用户自己编写/渲染且依赖可审计的 source；
- Tsugi DSP Fantasy/Sci-Fi/Motion/Action；
- Krotos 的用户实际持有产品。

自有来源不需要购买第三方软件，但仍要填写权利与内容来源。具体商业产品、版本和许可由 Phase 0B JIT inventory 决定；没有安装的工具不创建假产物。

## 3. 人工导入包

用户选择本地 WAV 后，在 Timbre 中创建 `ManualSfxIntakeV1`：

- source intent/score；
- `sourceClass` 与适用的 tool manifest/version；自有录音允许 tool 为空但必须有 capture/creation declaration；
- 用户确认的许可/来源；
- project/patch/preset 名称或经允许的 project file hash；
- 创作参数摘要与 phase 对应说明；
- 原始导出 WAV bytes/SHA/format；
- 是否使用 demo、factory preset、用户样本；
- rights decision；
- `evaluation_only | project_candidate | blocked`。

Phase 3 CLI-first 模式只接受进程预登记 intake root 下的安全相对路径：用户显式把 WAV 放入该一次性 staging root，服务 canonicalize/重验后立即复制为 managed provenance blob。它不接受任意绝对路径、UNC 或 MCP 路径。Phase 7 Desktop 再用 file picker + opaque token 自动完成同一复制动作；两者调用同一个 application service。

原始导出不能直接成为要求 48 kHz PCM24 的 ProjectAsset/layer source。独立 normalization job 生成 `normalized_composition_input_48k_pcm24`，receipt 冻结 resampler source/version/参数、frame mapping、input/output SHA；只有该 derivative 能进入 source review、ProjectAsset 和 compositor。不得直接引用外部可变文件作为权威。

## 4. Tsugi DSP 特殊规则

- Fantasy/Sci-Fi/Motion/Action 的联网验证是开发工具事实，不扩张产品网络策略；
- 当前只允许人工导出，不用鼠标宏或 UI automation；
- 输出可作为项目候选，但默认 `soundLibraryRedistribution=denied`、`modelTraining=denied`；
- DSP Deck 只是播放/组织工具，不作为生成 API；
- 没有书面证据时不保存专有内部 preset/工程格式到可分发资源。

## 5. Krotos 特殊规则

- demo 和教育折扣只走官方渠道；
- 带 voice/noise 水印或禁用保存的 demo 输出标为 `evaluation_only`；
- 不破解、不修改该 exact 产品适用的 iLok/自有 key/离线授权状态，不自动重置试用；
- 插件需要 DAW 时，DAW session 与插件版本也进入 provenance；
- 只有用户持有的正式许可和明确可用输出才进入项目候选。

## 6. 用户体验

MVP CLI-first 流程不等待完整 Desktop：

1. 显示冻结 event score；
2. 告诉用户需在工具中实现哪些 phase；
3. 用户把 WAV 放入预登记的一次性 intake root，并提交安全相对路径；
4. 系统显示格式、时长、峰值、hash、权利字段；
5. 用户确认后保存一次；
6. 进入同一 composition/review 流程。

Phase 7 Desktop 仅把第 3 步替换成 native file picker + opaque token，不改变后端事实或重新导入。

## 7. 测试与完成标准

- 文件替换、symlink、错格式、重复导入、同字节改名、外部文件后改写均 fail closed；
- notes 与用户声明原样保存；
- rights unknown 阻止 promote；
- evaluation-only 资产不能进入生产或训练；
- native raw 不能直接注册 ProjectAsset；只有 hash-bound 48 kHz PCM24 normalization derivative 可进入 source review/layer graph；
- registered intake root 的相对路径逃逸、重放、跨进程和路径替换测试通过；Phase 7 再补 opaque token 测试；
- 导入后源工具可以关闭，ProjectDocument 仍能恢复和重验 managed copy；
- 至少一个自有或合法 source 完成 normalization closure 即可进入 Phase 6A；商业工具缺失不阻塞本阶段 mechanics。
