# Batch 41 — 系统互动音效项目资产持久化计划

## 1. 问题

当前 Desktop 只把内存 WAV 包装为浏览器 Blob，并通过 `<a download>` 交给浏览器下载目录。该动作既不是 Timbre 项目资产保存，也没有 ProjectDocument、媒体 SHA-256、原子写入或幂等身份闭包。

## 2. 本批目标

- 保留应用内 Blob 试听，但删除浏览器下载作为正式保存路径；
- 新增后端 `save_system_interaction_template_asset` 命令；
- 只允许 application 已解析且 production-ready 的精确事件×风格单元保存；
- WAV 原子写入受管 `generated/system-interaction/` 子目录，并在提交前复核字节数与 SHA-256；
- 以确定性 UUID、媒体 SHA-256、48 kHz/stereo/PCM24 元数据登记 ProjectDocument generated asset；
- 同一精确单元与相同媒体字节重复保存时幂等复用；
- 公开响应 path-free，不接受调用方路径、文件名、DSP、provider 或模型参数；
- 文件写入失败、完整性冲突、ProjectDocument CAS 失败全部 fail closed。

## 3. 合同与验证

- 新增 strict asset receipt schema；
- application 覆盖首次保存、幂等重放、同 ID 冲突与写入失败；
- infrastructure 覆盖原子创建、已有文件复核和不安全路径拒绝；
- IPC/Desktop 覆盖 strict DTO、命令注册、项目保存按钮及浏览器 download 旁路删除；
- 执行 focused Rust、workspace Rust、Node/Ajv、Desktop build、workspace check、fmt 与 diff-check。

## 4. 非目标

- 本批不增加新的声音候选或人工试听；
- 不开放任意绝对路径或浏览器下载目录；
- 不把未认证风格、AI 自由合成或模型生成结果晋级为系统互动音效资产；
- 不实现面向外部控制器的任意目录交付，正式外部交付继续走独立受信 root/policy。
