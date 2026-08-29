# Wave 01B Repair-01 Amendment-01：evidence-only static include context

> 日期：2026-08-10  
> 触发：Virtuosity真实SFZ fragment中的`sample=../Samples/...flac`按leaf目录解析为missing，但按root patch固定`Programs` context可由静态include链唯一证明并命中全部FLAC

## 1. 真实边界

独立只读定位确认：

- Virtuosity有3,462个静态`.flac` sample token；
- 按leaf source目录解析为0命中；
- 由root patch parent作为固定base、沿static include chain解析时为3,462命中、3,390 unique target、0 missing/ambiguous；
- 典型链为`Programs/01-basic-kit.sfz` → `Programs/mappings/kickmic_basic.sfz` → `Programs/mappings/kickmic/kick_snoff_map.sfz`，leaf token的`../Samples/...`最终命中archive root下`Samples/...`。

这只证明archive文本中的static relation，不证明runtime parser支持未知section/opcode，也不改变blocked状态。

## 2. 禁止启发式

不得通过以下方法寻找target：

- 选择filesystem路径“最浅”的SFZ；
- 逐级ancestor fallback直到某文件存在；
- 搜索任意同basename文件；
- case/NFC模糊命中；
- 从`Programs`、source ID或Virtuosity名称硬编码base；
- 扩宏、执行dynamic include或忽略root escape。

## 3. Bounded static include-context proof

对每个candidate root SFZ，以其parent作为固定base，使用已capture、strict UTF-8文本，只接受safe static literal `#include`：

1. include target必须在固定base内safe canonical解析；
2. target必须是唯一exact existing `.sfz` entry；
3. nested include继续使用同一fixed base，不改为leaf parent；
4. include depth、edge count、roots per token、total graph nodes/bytes/lines/tokens均有固定max/max+1；
5. cycle、dynamic/macro/URI/absolute/backslash/escape/case/NFC/missing均终止该context并产生stable blocker；
6. 未知SFZ section/opcode不在本扫描中解释，也不能被标为runtime valid。

candidate root不能以path depth猜测。实现可以枚举bounded SFZ entry作为root候选并计算static graph；只有从root到leaf的全部include edge均exact闭合时，该root context才可支持leaf token target解析。

## 4. Evidence canonicalization

每个raw evidence仍以实际lexical token的`source_sfz + source_line + target_path`为唯一事实，不按可达root数量复制。应保存或在内部严格证明`context_root_sfzs`（或等价bounded canonical root-context字段）：

- 多个proven root context解析到同一exact unsupported target时，合并为sorted unique roots；
- 同一token若不同proven context解析到不同target，标记ambiguous blocker，不生成关系；
- 零长度self-root context只按source parent解析，不获得特殊fallback；
- parser-verified relation与raw token重合时，只保留`parser_verified_non_wav`，不重复raw evidence；
- 只有真正已形成parser-verified non-WAV relation的token可从raw层去重；parser在路径解析前失败或仅“看见”token不能跳过。

`referenced_by`仍为最终evidence source并集。真实Virtuosity验收必须是3,390 dependency、3,462 lexical evidence、0 false orphan；不能乘以root数。

## 5. 必测

- 真实三层fixed-base include链与`../Samples`命中；
- leaf-parent 0命中对照；
- 两个roots同target合并、不增加lexical evidence数；
- 两个roots不同target为ambiguous blocker；
- candidate root path depth变化不影响结果；
- nested include误用leaf parent的负例；
- dynamic/macro/URI/absolute/escape/case/NFC/cycle/depth/count/max+1；
- parser在token前失败仍有raw evidence，真正parser verified则去重；
- standalone proposal mutation不能伪造context roots，真实ZIP validator必须重算graph。

