# Wave 01B Repair-01 Amendment-02：单份defect Virtuosity proposal替换授权

> 日期：2026-08-10  
> 性质：只授权删除本批Repair-01自生成且真实验收失败的一份开发proposal；不可扩展到其他路径

## 1. 删除目标

精确目标：

```text
workers/instrument-render/intake/wave-01b-subset-proposals/virtuosity-drums--c6c5d0fe11a394e9--9cd7f0efacdbf559.v1.json
```

冻结删除前identity：

- bytes：2,722,614；
- SHA-256：`46ca9fcc95ceae1244fd4fe32cc3836724c209a277e7f5a7cd47541dd9ba11f4`；
- resolved path位于精确Wave01B proposal目录；
- regular file=true、nonlink=true、nonreparse=true；
- 当前同目录除它外仅`README.md`。

该文件由Repair-01首次真实Virtuosity运行生成，包含3,390 dependencies但0 evidence/3,390 false orphan，未通过独立合同，不是审查通过的证据。

## 2. 执行规则

删除前在同一安全节点再次逐项核对exact filename、containment、regular/nonlink/nonreparse、bytes和SHA；任一不符立即停止。全部一致后，只能用`apply_patch`精确删除上述一个JSON。禁止glob、递归删除、目录删除、删除README或任何ZIP/partial/Wave01A/registry/vendor文件。

删除不可恢复，但正式frozen ZIP可确定性重建proposal。删除后先确认目标不存在且README仍存在，再以已验证的Repair01/v2实现生成预期新proposal；不得覆盖同名文件或建立legacy equivalence。

## 3. 新proposal验收基线

内存只读预计算得到：

- filename：`virtuosity-drums--c6c5d0fe11a394e9--f460be90c91cc38f.v1.json`；
- bytes：6,109,995；
- SHA-256：`8099d77fba0df9a550d4d4cc306c8655f80b476251dbb0215660e6f33aede490`；
- 3,390 dependencies / 3,462 raw evidence / 0 orphan；
- 8 serialized static contexts；
- `blocked_archive`、subset null；
- archive bytes/SHA exact，partial仅lstat且unchanged。

新输出必须逐项匹配；否则停止，不继续其余五个ZIP，也不再次删除，先报告主Agent。

