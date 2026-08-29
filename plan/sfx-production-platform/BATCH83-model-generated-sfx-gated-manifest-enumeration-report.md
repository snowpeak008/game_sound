# Batch 83：模型音效 gated 仓库精确清单枚举报告

日期：2026-08-25

## 实际结论

用户只授权访问 gated 仓库并枚举 exact 文件清单，明确禁止下载权重。本批严格停在该边界：

- 对 `stabilityai/stable-audio-3-medium-base` 与 `stabilityai/stable-audio-3-small-sfx-base` 分别执行 bare、depth-1、`blob:none` partial clone；
- 设置 `GIT_LFS_SKIP_SMUDGE=1` 与 `GIT_TERMINAL_PROMPT=0`；
- 只读取 Git tree、上限 2 MiB 的普通 Git blob和 Git LFS pointer；
- 没有执行 checkout、`git lfs pull`、`git lfs checkout`、模型加载、推理或训练；
- 两个 bare metadata clone 的 Git object bytes 分别只有 48,041 与 48,157，LFS object file count 均为 0；
- Batch 83 输出目录只有三个 JSON 文件，没有 `.safetensors`、`.pt`、`.bin`、`.wav` 或其他模型/音频内容；
- 没有序列化 credential，也没有执行 gated 条款接受。元数据可读不等于权重条款已接受或权重已获下载授权。

本批因此只把两个仓库从“网页约数”提升为 exact revision + exact tree + exact LFS content identity；两个 base checkpoint 仍未安装、未训练、未获得 qualification 或 production authority。

## 仓库身份与精确体积

| 仓库 | exact revision | 文件 | LFS 指针 | 普通 Git blob | exact content bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| `stabilityai/stable-audio-3-medium-base` | `b32993f73c3bdc3864043a72d8032606bba737c8` | 18 | 6 | 12 | 14,287,669,242（14.287669 GB / 13.306429 GiB） |
| `stabilityai/stable-audio-3-small-sfx-base` | `cc5ddb990e30daa68336ac61c140c37c7033ab7c` | 18 | 6 | 12 | 4,763,959,688（4.763960 GB / 4.436783 GiB） |

两库路径集合相同，但 `README.md`、根 `model_config.json`、根 `model.safetensors`、根 `svd_bases.pt` 四项内容不同；其余 14 项逐字节相同。若未来明确授权两库下载并按 content SHA 去重：

- 两库简单相加：19,051,628,930 bytes；
- 14 个共享 identity：1,223,183,090 bytes；
- 去重后 22 个唯一 content identity：17,828,445,840 bytes（17.828446 GB / 16.604034 GiB）。

这只是精确容量规划，不是下载授权，也不代表具体下载工具会自动去重。

## exact 文件清单

`SHA-256` 对普通 Git blob 是文件内容 SHA；对 LFS 条目是 pointer 中声明的目标对象 SHA。两个 repository manifest 还额外保存 Git blob SHA-1、pointer 原始 blob SHA-256、mode 与 pointer version/oid/size。

| # | 路径 | Medium bytes / SHA-256 | Small-SFX bytes / SHA-256 |
| ---: | --- | --- | --- |
| 1 | `.gitattributes` | 1,716 / `ad05eef8ec7bef9177cb5c4fca74241860ee9d5355a845608490d6d0af4e5628` | 同 Medium |
| 2 | `LICENSE.md` | 11,852 / `d6f6b1a4dce5c852bd6d7d9482d002baf0ccdb71e662250b73be9eec8764ee8d` | 同 Medium |
| 3 | `LICENSE_GEMMA.md` | 10,541 / `e77acc0d3163bb7534675045c584b4d04b387b529239fc4b3647da0a01ba4745` | 同 Medium |
| 4 | `NOTICE` | 97 / `66f856d7da72797f528fca46b7c80634ab481f917bfe020960e123d84b19f75f` | 同 Medium |
| 5 | `README.md` | 5,240 / `f46e841635ce2c1278dddb67e12d83d4094a5c4ec99d04d47feb026435f3e665` | 5,059 / `663adf5954bc12a7baa25b6b420eee716be447b69c327db7690d08c08c2ce005` |
| 6 | `Stable_Audio_3.0_Thumbnail_1x1.png` | 1,462,873 / `a9834815023e381f367ed5e63a4cf6276a75b876b6fd6076f633e3135b786512` | 同 Medium |
| 7 | `model.safetensors` | 9,222,116,660 / `c443fcc4d491475064cd0ff3eb92459b1e5f5060e86d96d016f048e528e24195` | 2,270,384,940 / `0c7cddb22cd7bf5e8169c6731a9eb7690c27ef5b53e8a4f9b4b2aaf8afcdaea2` |
| 8 | `model_config.json` | 7,842 / `27e2a299f0bda6ff742d3387398f929299575642f2c6a4d4c4f94830928fd0d5` | 8,476 / `cecfbca43fa8ece5d1d128fba74a39594ea954b2b128048534f72665c6721165` |
| 9 | `svd_bases.pt` | 3,842,356,410 / `d62c8d3855998fea824fb651885d220f216d2d6a86d14b19224f806ddb125692` | 1,270,378,123 / `c1b9644f7dc1c02f9589ea3b4289e5abc80573c5f0f2aec271196eeca0b9af67` |
| 10 | `t5gemma-b-b-ul2/.gitattributes` | 1,570 / `34448b82c17d60fec9b65b1f093c115ddbaadc04beb1b0140b6bfed2e012a930` | 同 Medium |
| 11 | `t5gemma-b-b-ul2/README.md` | 18,296 / `6a96748c87d323d6080d037191346e68c3eda39c34c0530cb4f7f3bd8cc20319` | 同 Medium |
| 12 | `t5gemma-b-b-ul2/config.json` | 2,540 / `575334409716886ac2952f5a275ed92868deef8a0ea560258d9970a431c6fb3a` | 同 Medium |
| 13 | `t5gemma-b-b-ul2/generation_config.json` | 156 / `1068b94599a94ceea097dd3936819f108c2e70806d7c6cc5ec425610af347625` | 同 Medium |
| 14 | `t5gemma-b-b-ul2/model.safetensors` | 1,183,022,944 / `9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3` | 同 Medium |
| 15 | `t5gemma-b-b-ul2/special_tokens_map.json` | 636 / `baec30ea10906f16adb8c18af7a34023002c1746542612b8b41c9f09e1351351` | 同 Medium |
| 16 | `t5gemma-b-b-ul2/tokenizer.json` | 34,362,429 / `7794135caa3ea73918949c902a781cc61dab674a4b59c17d85931c77c1114cbd` | 同 Medium |
| 17 | `t5gemma-b-b-ul2/tokenizer.model` | 4,241,003 / `61a7b147390c64585d6c3543dd6fc636906c9af3865a5548f27f31aee1d4c8e2` | 同 Medium |
| 18 | `t5gemma-b-b-ul2/tokenizer_config.json` | 46,437 / `9546baec0dfefec0e29873edea9488ecde153f846e18c06ea48cb44587bf408f` | 同 Medium |

### 仓库总量复算

- Medium：LFS content 14,287,562,319 + inline content 106,923 = 14,287,669,242 bytes；
- Small-SFX：LFS content 4,763,852,312 + inline content 107,376 = 4,763,959,688 bytes。

## 本地既有共享内容

只读复算确认，既有 post-trained Medium staging 中的三项共享 LFS 内容与两个 base manifest 完全相同：

- T5Gemma weights：1,183,022,944 bytes / `9b05ea5a...800d3`；
- tokenizer JSON：34,362,429 bytes / `7794135c...14cbd`；
- tokenizer model：4,241,003 bytes / `61a7b147...d4c8e2`。

这说明未来可以设计 SHA-bound reuse，而不是再次从远端取相同内容；但本批没有创建链接、复制或移动这些文件，也没有把“本地存在”自动升级成 base checkpoint 完整安装。

## 合同与产物

- repository manifest schema：`1c900a3c2f1eea3a8d7754605288f7c0749ba344061cc24f1c181f47e254b0a9`；
- aggregate intake schema：`fe05f68db772eb1f5a8fd066b5bea010c615975025cd0a5495e7a32f81670693`；
- metadata enumerator：`28b687837c983f138c387ba075092f188d7bedc68f8b5f8d9ef7c59564993ef3`；
- Medium repository manifest raw SHA：`8086e91a19a7301fd62cdb0ff2d88d8eab4c5149d5497bab2eb96a0259e853d8`；
- Small-SFX repository manifest raw SHA：`52926d94acd219126df0b141bcdc05d91ffc5dfd19937e0d4fe2b75a0170f32a`；
- aggregate intake raw SHA：`5b53ff2f86903c059e6f2da1588454e0d086b32a5ac4b32379b4cfa25823d566`；
- focused Python test：`8cc939e902bd9a7e86a041c8e87c75c901026d2a5bf075f293cd65480bde8b9a`。

两个 metadata-only bare clones 暂时保留在系统临时目录，合计 Git object bytes 96,198；其中没有 LFS object 或模型二进制。权威清单完全位于 Batch 83 JSON，不依赖该临时目录继续存在。

## 验证

- Batch 83 focused Python：10/10；
- Batch 80–83 Python 组合回归：74/74；
- Batch 80–82 Node 回归未受影响：28/28；
- schema Draft 2020-12 meta-validation、UTF-8/duplicate-key/non-finite strict decode、exact revision/path/order/bytes/SHA、LFS pointer closure、总量与跨仓库去重独立复算均通过；
- authority escalation、revision rebind、unknown field 均 fail closed；
- Python compile 与 `git diff --check` 通过；Batch 83 输出中模型/音频文件数为 0。

## 下一授权边界

本批没有替用户选择训练父本，也没有自动下载任一权重。下一步如继续，必须另行明确：

1. 下载 Medium-base、Small-SFX-base，或二者都下载；
2. 是否允许接受/确认对应 gated 条款；
3. exact 目标目录与可用磁盘预算；
4. 是否采用已存在 T5Gemma 的 SHA-bound reuse；
5. 下载后只做完整 closure/hash admission，还是进一步安装训练依赖并运行 forward/backward/save/load preflight。

在该授权之前，`weightDownloadAuthorized=false`、`weightDownloadPerformed=false`、`inferenceAuthorized=false`、`trainingAuthorized=false`、`qualificationGranted=false`、`productionReachable=false`。
