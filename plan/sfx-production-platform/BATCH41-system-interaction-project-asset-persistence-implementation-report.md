# Batch 41 — 系统互动音效项目资产持久化实施报告

- 状态：`completed_managed_project_asset_persistence`；
- 结论：系统互动音效不再通过浏览器下载目录完成“保存”。应用内 Blob 只承担试听；正式保存经 Rust 后端进入 Timbre 受管数据目录和 ProjectDocument。

## 1. 正式保存闭包

新增 `SystemInteractionTemplateAssetService`：

1. 重新执行同一 strict template request，并再次经过 production-ready event×style admission；
2. 严格复核 RIFF size、fmt、PCM、48 kHz、stereo、24-bit、byteRate、blockAlign、data chunk 与 frame alignment；
3. 对 WAV bytes 计算 SHA-256，并由 event、style、media hash 生成确定性 v5 UUID 资产与 rights identity；
4. 仅生成 application-owned `generated/system-interaction/*.wav` 相对地址；调用方不能提交路径或文件名；
5. infrastructure staging file `sync_all` 后以同目录 hard-link 原子提交，已有文件必须逐字节与 SHA 一致，否则冲突失败；
6. `GenerationService` 使用既有 ProjectDocument CAS 登记 generated asset，并同步其内存快照；
7. 同一精确单元重复保存返回同一 asset ID、media SHA 与 `idempotentReplay=true`。

公开 receipt 仅包含 request/event/style、asset/media identity、音频元数据、project revision 与 replay 状态；不含绝对路径、相对路径、provider/model/runtime、seed 或 DSP controls。

## 2. Desktop 与 Tauri

- 删除 `<a download>` 浏览器下载旁路；
- 保留 Blob URL 作为应用内 `<audio>` 试听；
- 新按钮为“保存到项目资产”，调用 `save_system_interaction_template_asset`；
- 保存后显示 asset ID、ProjectDocument revision 和新资产/幂等复用状态；
- Tauri handler、build manifest、generated permission 与 default capability 已同步；
- portable production composition 集成测试真实创建受管 WAV，并确认项目概览立即出现同一 asset ID。

## 3. 合同

新增 `system-interaction-template-asset-receipt.v1.schema.json`，冻结：

- strict unknown-field rejection；
- lowercase v5 asset UUID 与 lowercase media SHA-256；
- 48 kHz / stereo / PCM24；
- 正整数 bytes、frames、project revision；
- 非 nullable `idempotentReplay`；
- path-free 响应。

## 4. 验证

- application focused system interaction：10 passed；
- infrastructure managed writer：2 passed；
- IPC focused：2 passed；
- Desktop production composition：1 passed；
- Rust workspace：366 passed，1 个真实 GPU E2E ignored；
- 系统互动 Node/Ajv：11 passed；
- Desktop build：55 modules，PASS；
- `npm run check:workspace`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`、`git diff --check`：PASS。

## 5. 用户介入边界

本批没有更改任何已认证声音字节，不需要新增人工听审。后续用户只在开发全新、未认证声音表达单元时介入一次有界听审；保存、重启、幂等与项目登记属于自动回归责任。

面向外部控制器或用户选定目录的正式交付仍应复用受信 output root 与 conflict policy，不能恢复浏览器下载作为项目保存。
