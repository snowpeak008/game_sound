# 反模式与禁止事项

## 禁止提交

- 密钥、令牌、私有证书、Hugging Face token、签名材料。
- 未审批模型权重、社区音色、用户音频、受限素材、gated 权重。
- 临时日志、失败大产物、重复生成目录、下载残片、系统路径配置。
- 自动接受条款、截图里未脱敏账号主体或 token。

## 禁止改法

- 为了演示成功而绕过许可证、离线、安全、人工盲听或资源门禁。
- 在 v1 加入云 endpoint、在线下载、遥测、API key 或联网 fallback。
- 让 UI、SQLite、Waveform Playlist、worker 输出成为 ProjectDocument 之外的编辑事实源。
- 用 shell 字符串拼接 FFmpeg、worker 或用户路径。
- 在英文 TTS 中恢复 eSpeak、phonemizer/GPL fallback，或对 OOV 静默猜读/删词。
- 遇到 OOM 或 pagefile 问题时静默换模型、换授权条件或降低产品承诺。
- 自动点击 gated 条款、替用户做法律/盲听/管理员/签名/发布动作。
- 删除 E 盘源目录或大型缓存前不做 D 盘校验。

## 历史踩坑

| 日期 | 问题 | 结论 |
|---|---|---|
| 2026-07-12 | 资源管理器剪切/粘贴遇到长路径，D 盘缺少深层 license 文件 | 使用 `robocopy` 非删除式补齐；迁移类任务不要靠 Explorer |
| 2026-07-12 | P0-020 ACE-Step 加载 4.8GB safetensors 时报 `os error 1455` | 这是 Windows pagefile/commit memory 不足，不是普通模型 hash 或 CUDA 问题 |
| 2026-07-12 | ACE-Step 官方初始化即使 DiT-only 也要求 1.7B LM | 使用本地 adapter 只预检 DiT + embedding + VAE，禁止自动下载或伪造 LM |
| 2026-07-12 | torchao INT8 在官方锁定 torch 2.7.1+cu128 环境下扩展不兼容 | 记录为当前 INT8 路径不可用，不静默依赖它 |
| 2026-07-12 | PowerShell 默认输出中文可能乱码 | 读取中文文件时设置 UTF-8：`[Console]::OutputEncoding = [System.Text.Encoding]::UTF8` |
