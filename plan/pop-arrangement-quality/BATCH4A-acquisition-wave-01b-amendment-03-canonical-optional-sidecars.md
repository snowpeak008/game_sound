# Wave 01B Amendment 03：optional GUI sidecar字段的唯一canonical形状

> 日期：2026-08-10  
> 触发：Amendment 02实现过渡期间，四份无GUI sidecar的未审查proposal写入了空`gui_sidecar_txt`与0计数；最终实现省略无事实字段，idempotent writer正确检测为content conflict。  
> 裁决：采用唯一canonical表示，不增加legacy-equivalence、不覆盖不同JSON。

## 1. 唯一canonical规则

- archive存在至少1个合法`Resources/pictures/*.txt` GUI sidecar时：
  - 必须写`gui_sidecar_txt`，按canonical path排序，`minItems=1`；
  - 必须写`unpaired_gui_sidecar_count`，允许0；
  - 两字段必须成对出现；
- archive没有GUI sidecar时：两字段都必须**省略**；
- `gui_sidecar_txt=[]`无论count为何均为非canonical，schema/semantic validator必须拒绝；
- 不能把“字段缺失”和“空字段存在”视作byte/canonical等价，different content仍conflict；
- proposal identity/hash必须包含实际存在的sidecar字段。

新增Python/Ajv正反例：无sidecar两字段缺失接受；只出现其一拒绝；空array拒绝；非空array+count0接受；顺序错误/duplicate/计数超范围拒绝。真实Virtuosity应保持两字段缺失且bytes稳定；真实Swirly应保持58条+count0且bytes稳定。

## 2. 四份过渡开发proposal的精确删除授权

以下四个文件均由当前实现者在本任务中生成、尚未独立审查；唯一已知错误是无sidecar时写入了非canonical空字段：

| 文件 | bytes | SHA-256 |
|---|---:|---|
| `dsmolken-double-bass--380986bb52ee6b64--43fc5a733d41d92b.v1.json` | 147877 | `b6b6d6c122b9c29a26bd4240a75a42160c5a649acb0c4dc1e2375979c3ff3cc3` |
| `emilyguitar--ffef3b2897276382--f45fa63e632bcb9e.v1.json` | 137206 | `9963389db92202f07f11afd6b00f44294a95843f459514431121ac779dd47458` |
| `growlybass--b92dca75494fa39d--da4c48b7e35d9fe2.v1.json` | 161402 | `c01d7f0c4228326311bcaf06a644f6691d81ed12b64c9ba5913228e030b76166` |
| `swagbass--4b4db964413be99a--12d47164d8436ad7.v1.json` | 142451 | `f2d9f29f33436093e9c2f06f75325ac7ee8c8154a0e2da14a8fce392af5e71fc` |

删除每个文件前逐项验证：

- resolved path位于exact`workers/instrument-render/intake/wave-01b-subset-proposals`目录；
- regular、nonlink、nonreparse；
- filename/bytes/SHA与表格逐字一致；
- 未被其他Agent改写；
- 不是registry、旧Wave 01A proposal、ZIP、partial或vendor。

四项全部验证后，授权只删除表中四个exact文件；不得glob/递归，不得删除Virtuosity/Swirly当前最终形状。若任一项不匹配，全部暂停并报告。使用`apply_patch`或同一PowerShell端到端`Remove-Item -LiteralPath`逐文件；记录删除方式、不可恢复性和原因。

修正schema/semantic/tests后逐一重检四archive。重新生成必须使用最终canonical形状，并且六source整组重复检查byte-stable/idempotent；不得引入自动覆盖或legacy-equivalence。

## 3. 不变边界

不改变entry分类、root、许可/SFZ/WAV/FLAC结果、0网络、fixed ZIP、partial不打开、registry/vendor/旧proposal零改与0准入。此次授权只处理本批自有未审查过渡JSON。
