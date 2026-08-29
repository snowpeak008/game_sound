# 项目外音效模型暂存区迁移与清理报告

日期：2026-08-22。

状态：`external_model_runtime_staging_removed`。

## 范围

原目录 `D:\WorkWork\Assist\model-runtime-staging` 为历史音效模型下载、探测和比较暂存区，不是 Timbre 正式 ModelPack 根。清理前包含 186552 个文件，逻辑大小约 51.849 GiB。

## 保留并迁入项目

TangoFlux 仍按 Batch 18 结论保留为“简单拟音 source-layer 研究候选”，从项目外迁入：

`D:\WorkWork\Assist\music_and_sound\offline-cache\staging\tangoflux-foley-challenger-v1`

- 迁移后逻辑大小：11.722 GiB；
- source revision：`164420faa2b3f8a28bb013ccde7006422a616fc7`；
- TangoFlux、VAE、FLAN-T5 三份核心权重在迁移前均匹配代码冻结 SHA-256；
- 约 1.582 GiB Hugging Face 下载缓存未迁入；
- editable install 路径已改为项目内绝对路径；
- 迁移后 `tangoflux` 从项目内路径加载，`torch 2.4.0+cu124` 与 CUDA 均可用。

## 已清理

以下内容没有迁入项目：

- `_uv-cache`、`_hf-cache`；
- 项目内已有完整副本的 `woosh-dflow-targeted-validation`；
- 项目内已有模型和 runtime 副本的 `stable-audio-3-small-sfx-probe`；
- `stable-audio-3-medium-probe` 一字节失败残留；
- 没有完整权重的 AudioLDM 48k、MMAudio 和本地 probe；
- TangoFlux local probe；
- 已由项目计划/输出报告覆盖的外部 evaluation archive。

清理的逻辑数据约 40.127 GiB。缓存和虚拟环境中存在硬链接或文件系统分配差异，因此逻辑大小不等于操作系统最终显示的物理释放量。

外部暂存根现已不存在。

## 代码与验证

- `tests/python/test_sfx_mastering_profiles.py` 不再引用项目外 Stable Audio venv，改用 `offline-cache/staging/stable-audio-3-runtime/.venv`；
- Stable Audio mastering Python：8/8 PASS；
- TangoFlux 项目内 runtime import：PASS；
- CUDA availability：`true`；
- 项目源码中不再存在 `D:\WorkWork\Assist\model-runtime-staging` 绝对路径引用。

后续模型下载、探测和运行环境必须放在项目内 `offline-cache/staging/`；正式软件交付仍使用独立外部 ModelPack 合同，不把开发缓存误当发布资产。

## 2026-08-23 落选模型物理资产淘汰

在 Stable Audio 3 Medium 已形成当前拟声音效研究基线、系统交互音效继续使用确定性合成后，对项目内 staging 再次进行运行引用与人工资格结论核查。下列候选均没有当前产品运行入口，且已有冻结的“不推进”或“不作为稳定成品生成器”结论，因此删除其物理权重、源码副本、独立虚拟环境和重复下载包：

- `offline-cache/staging/moss-soundeffect-v2.0/`：Batch 7、10、12 均冻结为 `do_not_advance`；
- `offline-cache/staging/woosh-v1.0.0-source/`；
- `offline-cache/staging/woosh-v1.0.0-assets/`；
- `offline-cache/staging/woosh-v1.0.0-downloads/`：Batch 11–13 未达到稳定生产门槛；
- `offline-cache/staging/tangoflux-foley-challenger-v1/`：Batch 18 仅偶发提供可拆分 source layer，不支持稳定直出，且当前项目不再保留多模型并行候选。

删除前五个目录合计 `50,181,600,726` bytes（`46.735 GiB`），删除时没有 Python 推理进程占用。代码适配器、自动化测试、人工响应、试听输出和分析报告继续保留，用于说明淘汰原因和验证 provider 可替换边界；本次只淘汰可重新下载的物理模型资产。

以下内容明确保留：

- `offline-cache/staging/stable-audio-3-medium/` 及 `stable-audio-3-runtime/`：当前拟声研究基线和运行环境；
- `offline-cache/staging/stable-audio-3-small-sfx/`：当前 source-development 兼容槽仍有直接运行引用，在完成 Medium 物理槽迁移前不得删除；
- `offline-cache/staging/sfx-evaluators-v1/`：后续新模型有界资格比较仍需使用；
- ACE-Step 1.5 源码与权重：当前音乐生成运行时。
