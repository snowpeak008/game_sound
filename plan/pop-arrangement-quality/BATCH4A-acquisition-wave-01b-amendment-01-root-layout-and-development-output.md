# Wave 01B Amendment 01：多顶层archive与错误开发proposal处置

> 日期：2026-08-10  
> 触发：首次只读检查`virtuosity-drums`时，实现者自行增加了任务书未要求的`single_root`准入条件，并在发现前写出一份未审查proposal。  
> 性质：主Agent的最小合同澄清；不放宽entry path、分类、许可、格式或准入边界。

## 1. Root layout裁决

Wave 01B只要求**记录并闭合root layout**，没有要求archive必须只有一个顶层目录。以下布局均可继续进入entry级检查：

- `single_directory_root`；
- `flat_root`；
- `multi_component_root`。

多顶层本身不是`forbidden`或`blocked_archive`。只有以下情况才因root/path阻断：

- absolute、traversal、NUL、backslash、device、ADS、control、超长/超深；
- case/NFC/file-directory collision；
- symlink/reparse/special/encrypted/unknown entry type；
- 顶层或parent关系无法由全部safe entry确定性重建；
- 未来subset路径会因strip/rename产生歧义。

Proposal必须记录：

- `layout_kind`；
- canonical排序的全部`top_level_components`；
- 每个组件是文件还是目录前缀；
- root-layout canonical hash；
- `root_directory`仅在single-directory时非null。

不得自动strip共同前缀、rename、flatten或为未来vendor选择路径。未来若批准promotion，只能统一挂载在source ID派生的独立root下，并保持archive-relative路径；该决策不在Wave 01B实施范围。

新增回归至少覆盖：single directory、flat、合法multi component、case/NFC collision、file-vs-directory collision、unsafe top-level。六个真实archive按实际布局测试，不能硬编码Virtuosity特例。

## 2. Entry类别与blocker卫生

任务书“每个非目录entry恰好一类”继续强制：

- `entry_classifications`的各category计数之和必须严格等于`non_directory_entry_count`；
- 一个WAV header失败时最终category为`forbidden`，不能同时保留为`runtime_candidate`；
- 一个FLAC保持`unsupported_runtime_dependency`，不能同时是ancillary或runtime candidate；
- SFZ语义/引用失败可保留SFZ entry的单一runtime分类，但错误必须落在独立`sfz_closure`/blocker结构，不能另造第二entry分类；
- `forbidden_blockers`是proposal级原因清单，必须能反查对应唯一entry分类，但不能被报告成额外entry数。

实现者首次Virtuosity proposal的五类entry计数实际相加等于5357，本项未确认实现缺陷；本节用于防止后续摘要/修正引入重叠。

## 3. 错误开发proposal的精确处置授权

以下文件是Wave 01B任务开始后由当前实现者首次生成、尚未独立审查、包含额外`single_root`错误规则的**本批自有开发产物**：

`workers/instrument-render/intake/wave-01b-subset-proposals/virtuosity-drums--c6c5d0fe11a394e9--ce16200ecc135cd5.v1.json`

删除前必须重新确认：

- resolved绝对路径仍位于上述`wave-01b-subset-proposals`目录；
- regular file、非link/reparse；
- bytes=`2353288`；
- SHA-256=`9f9cf9292712acd60c6e93f219fdfaa92375cca3f439c253b6527d9d421cf917`；
- 文件未被其他Agent改写；
- 目标不是旧Wave 01A proposal、registry、ZIP、partial、vendor或用户文件。

全部相符时，显式授权当前实现者仅删除这一精确文件，修正root逻辑并重新生成。删除必须使用同一PowerShell端到端的`Remove-Item -LiteralPath`或`apply_patch`，不得使用glob、递归、跨shell命令；删除后在实现报告记录path/旧bytes/hash/原因和不可恢复性。若任一identity不符，停止并报告，不能覆盖或另删。

其他任何已生成proposal仍遵守no-overwrite/conflict，不获得删除授权。重新生成后，同input重复必须字节稳定；不同inspector/manifest/registry/archive identity仍必须新identity或conflict。

## 4. 不变边界

本amendment不改变：

- 六个exact archive SHA/bytes与fixed source API；
- full streaming identity、resource budgets与0网络；
- directory entry严格metadata-only；
- XML/PNG/PDF/Kontakt excluded、FLAC unsupported；
- SFZ/WAV/legal严格检查；
- registry/vendor/旧proposal/ZIP/partial零改；
- 0素材准入、0ready、0worker/模型/音频。

实现者修正后先重跑tiny root/classification矩阵，再重新检查Virtuosity；确认无新的合同冲突后才继续其余五个archive。
