# Batch 4A 获取 Wave 01B：第二次独立复验报告

> 日期：2026-08-10  
> Reviewer：同一独立 Codex 5.6 Terra（max）子 Agent  
> 性质：只读复验；0 网络、0素材准入、0仓库写入  
> 最终裁决：**FAIL（P0=0，P1=2，P2=4）**

## 1. 已关闭的原始问题

Repair-01 已真实关闭第一次报告中的两项核心缺口：

- Virtuosity 的 fixed-base static context在真实ZIP上重算为3,390 FLAC dependencies、3,462 lexical evidence、0 missing/ambiguous/orphan、8 serialized contexts；evidence没有按7,839个root support膨胀；
- raw/accepted/rejected central count、compressed/unpacked bytes、depth与central index partition在case collision、file-directory collision、invalid directory body/CRC等crafted矩阵中闭合。

六份proposal仍全部blocked、subset null，registry/vendor/ZIP/partial保持零准入。以下六个新finding使本批仍不能PASS。

## 2. P1.1：raw lexer会从非运行时文本伪造relation/context

当前raw sample scanner逐行调用通用opcode regex，include scanner另行按行匹配；两者不共享comment/script/macro/quote状态。独立crafted复现确认以下均错误生成`raw_unverified_non_wav`或伪include edge：

- 同行与跨行`/* sample=... */`；
- `<script>` opening/body/closing内的sample；
- script/block comment中的伪`#include`，会制造root context并把orphan标成referenced；
- `#define $X sample=...`、`$sample=...`；
- escaped quote残留后的sample token。

普通quoted label、`presample`/`sample_suffix`、`// sample`对照为0。真实Virtuosity恰好没有会改变正式计数的上述形态，因此当前3,390/3,462/0数字仍正确；但scanner合同可被伪文本欺骗，定为P1。

## 3. P1.2：parser-verified relation可被协调抹除

Semantic validator只严格约束resolved WAV，没有按target classification强制unsupported sample relation必须是：

```text
state=unsupported_runtime_dependency
parser_verification=unsupported_runtime_dependency
```

独立crafted proposal可把有效parser FLAC reference改成`invalid/blocked`，同步删除dependency evidence/referenced_by并更新summary/ID后仍通过；也可删除reference/evidence但保留patch的`sample_reference_count=1`和FLAC `sample_paths`。当前expected parser evidence又依赖可篡改state，patch/root counts未反向闭合。这违反Repair-01 §2.3的双向parser evidence核心，定为P1。

## 4. P2.1：safe rejected member从root layout消失

`Other/Broken/` invalid-directory-body已经正确进入raw/rejected统计，但root layout只从accepted path集合重算，仍宣称archive只有`Tiny`的single-directory root。原Amendment要求全部safe entry/top-level component。必须让具有safe canonical path的rejected member进入raw root layout；如保留accepted-only layout，必须用独立明确字段，不能冒充完整archive布局。

## 5. P2.2：validator不强制canonical status/next-step优先级

Builder正确采用`forbidden → license → SFZ closure → unsupported → review`，validator却只验证所选status存在某类blocker。Virtuosity可从`blocked_archive`降为`blocked_sfz_closure`或`blocked_runtime_dependency`，Swirly可从`blocked_license`降为SFZ，重算ID后均被接受。Builder与validator必须共享同一纯派生函数，精确重算status和next step。

## 6. P2.3：managed proposal目录存在顺序相关conflict漏检

Writer遇到expected canonical文件即提前返回idempotent，没有扫描排序在后的其余目录项。因此同source不同identity，或文件名regex合法但source不在六项allowlist的proposal，可能被忽略。必须先完整验证目录、allowlist、每source至多一份及所有文件identity，再决定idempotent/conflict。

## 7. P2.4：短写异常留下final-named损坏文件

Writer用`O_EXCL`直接写最终文件，异常分支不清理本次创建inode。Fault injection写17 bytes后抛错，目录留下17-byte final JSON，下一次运行被毒化。Publication必须有可证明归属的atomic/staging或handle-bound清理；不能覆盖/误删并发文件。Retained partial metadata还必须在publication commit前做最终复核。

## 8. 已独立确认通过的其余边界

- 六正式ZIP两轮完整bytes/SHA与current proposals精确匹配；
- 真实Virtuosity仍为3,390/3,462/0/8、blocked_archive、subset null；
- 六份当前proposal filename/bytes/SHA、两轮删除授权和七个旧目标absence均一致；
- 50并发tiny为1首写/49 idempotent；
- registry 18 sources、enabled/acquired/ready/pins均0；vendor 883/100；partial仅lstat且unchanged；
- compileall、Batch4A、Wave01、Wave01B、Node、workspace、npm与scoped diff通过；仅保留Windows symlink privilege环境skip。

## 9. 裁决

Wave 01B继续FAIL，不得进入Wave 01C/pin/promotion。原实现Agent必须按Repair-02关闭两项P1和四项P2，重建六份仍blocked/subset-null proposal，并交同一Reviewer第三次只读复验。

