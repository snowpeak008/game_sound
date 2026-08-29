# Batch 4A Wave 01A Repair-02 Amendment 01：Windows delete-pending提交点与`prefixItems`授权

> 日期：2026-08-10  
> 触发：第三审对真实persistent reader的Windows share兼容性复验，以及实现中新增Draft 2020-12 `prefixItems`支持的范围审计。  
> 本amendment是主Agent的显式架构裁决；不放宽来源、archive、准入或foreign-file边界。

## 1. Windows事实与裁决

正式owner handle从`CREATE_NEW`开始就请求`DELETE`，以便同一handle完成`FileDispositionInfo`提交；它只向后续handle共享READ，从而阻止rename/delete/replace。

Windows share compatibility要求：后续reader若要在该owner handle存活时打开，必须在自己的share flags中包含DELETE。实测reader使用share=READ或READ|WRITE均得到WinError32；只有READ|WRITE|DELETE可以打开。于是合法reader不会阻止owner成功设置delete disposition，但可能延迟最后一个handle关闭前的物理目录项消失。

在不弱化“同一ownership handle贯穿创建、body、删除”与“不允许replacement”的前提下，不能同时要求persistent reader阻止disposition并令owner返回cleanup error。故冻结如下语义：

1. `SetFileInformationByHandle(FileDispositionInfo)`成功是**逻辑释放commit point**；owner可以成功返回。
2. commit后owner对象处于delete-pending；旧reader只可读已打开对象，不能成为owner或进入budget critical section。
3. 在所有reader关闭前，canonical path可能仍可`lstat`，但新的`CREATE_NEW`/owner获取必须失败或进入仅针对delete-pending WinError5/32的短handoff retry；绝不能产生第二owner。
4. handoff retry仍使用独立真实0.5秒hard clock。persistent reader超过该窗口时，**下一waiter**返回typed `MATERIAL_WAVE01_QUARANTINE_UNSAFE`；这是正确fail-closed，不回溯为前一owner失败。
5. reader关闭后，delete-pending对象必须物理消失；后续waiter可以创建全新identity marker并正常执行。
6. 只有`SetFileInformationByHandle`本身在deadline内始终未成功时，当前owner才返回`MATERIAL_WAVE01_LOCK_CLEANUP_FAILED`并保留未提交marker。
7. 仍禁止任何Windows path-based unlink fallback；disposition之后owner不得按canonical path再检查或删除。

本节取代`BATCH4A-acquisition-wave-01-repair-02-brief.md`第3.2节“persistent reader必须令owner cleanup error”的一句要求；其余foreign/replacement、identity/payload、deadline与no-path-unlink要求全部保留。

### 1.1 必测

- persistent真实reader：owner disposition成功；marker可能暂存，但rename/replace/new owner均失败；第二owner在0.5秒内typed fail；0重叠critical section；
- 关闭reader后：delete-pending path消失，新owner成功且identity不同；
- 短暂reader：handoff在0.5秒内自动完成，下一owner成功；
- synthetic/真实disposition API持续失败：当前owner在0.5秒内返回cleanup error，不假提交；
- replacement hook仍被WinError5/32拒绝，foreign文件不被删除；
- 20×50继续无hang、无双owner、每轮单archive/proposal。

## 2. `schema_contract.py`的受限授权

Repair-02实现为使Python离线validator与Ajv一致冻结redirect chain位置，修改了通用`tools/music/material_intake/schema_contract.py`。原Repair-02允许列表没有该文件，因此现作显式、最小授权：

只允许：

1. 将标准Draft 2020-12关键字`prefixItems`加入受支持关键字集；
2. schema自检要求`prefixItems`为array且递归验证每个child schema；
3. array实例索引落在`prefixItems`范围内时使用对应位置schema；超出部分才使用`items`；
4. 增加Python/Ajv一致性回归：正确顺序接受、反序拒绝、0/1/3长度按schema拒绝、malformed `prefixItems` schema fail-closed、remainder `items`语义不被错误应用到前缀项。

禁止加入其他schema关键字、宽松忽略unknown keyword、修改资源路径/网络/文件边界或重构通用intake framework。独立reviewer必须核对该文件diff严格限于上述语义；超出仍为范围finding。

## 3. 裁决边界

本amendment不改变：

- dynamic signed URL严格分类；
- 六份proposal内容/hash/blocked状态；
- registry/vendor零准入；
- retained partial不可复用/删除；
- archive目录/XML/FLAC门禁；
- 0网络、0模型/音频执行；
- Repair-02真实hard clock与nonzero identity要求。

同一独立reviewer应按本amendment重新评估persistent-reader候选与`schema_contract.py`范围候选；若实现和测试完全符合，本两项不再构成P1/P2。其他新finding不受影响。

