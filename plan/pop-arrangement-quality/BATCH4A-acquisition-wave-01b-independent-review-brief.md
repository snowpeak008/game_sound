# Batch 4A 获取 Wave 01B：独立只读验收任务书

> 状态：待Wave 01B实现者完成实现报告并停止写入后派发。  
> 执行者：不同于实现者的Codex 5.6 Terra（max）子 Agent。  
> 性质：只读；不修改仓库、不联网、不写registry/vendor/quarantine、不运行素材/worker/模型/音频。  
> 裁决：必须给出`PASS|FAIL`、P0/P1/P2计数、真实复现、文件/行号、影响和最小修复；任一P0/P1/P2未闭合即FAIL。

## 1. 前置

完整阅读根规则、主计划、Batch4A intake全部brief/repair/独立PASS、Wave 01A原任务/三轮repair与最终独立PASS、Wave 01B任务书和实现报告。盘点完整scoped diff与未跟踪文件，不采信实现者自报统计。

确认输入仅为六个frozen SHA-named ZIP；retained partial绝不能被打开、hash、重命名、删除、复用或提取。

## 2. 独立攻击面

### 2.1 固定API与archive identity

用系统temp或import级检查证明：

- public API只能传封闭source ID，没有path/root/URL/hash/bytes/header/proxy/token参数；
- unknown/case/traversal/Unicode变体拒绝；
- actual path只由fixed root+source+SHA派生；
- missing/wrong bytes/wrong SHA/symlink/reparse/special拒绝；
- six ZIP每次打开前完整identity复验，不能只信Wave 01A proposal；
- inspector没有网络client/subprocess/shell extraction路径。

### 2.2 ZIP与目录metadata

不要只跑项目fixture。用真实ZIP metadata与tiny crafted ZIP独立复现：

- 合法Unix/DOS zero-byte directory只成为metadata，不创建目录、不进subset；
- nonzero compressed/uncompressed/CRC/body、encrypted、data descriptor矛盾、missing slash、symlink/device/FIFO/socket伪装拒绝；
- directory/file同名、parent冲突、case/NFC collision、NUL/ADS/device/absolute/traversal/backslash/control拒绝；
- directory计入entry/depth/size budgets；max/max+1边界精确；
- inspector不把archive写出到system temp/vendor或跟随链接。

### 2.3 分类互斥与闭包

每个非目录entry必须恰好一类。独立检查：

- `.sfz/.wav`才可作为当前runtime candidate；
- legal/readme单列；
- XML/PNG/PDF/Kontakt只做bounded raw hash并excluded，不解析/执行、不进runtime subset；
- `.flac`或SFZ引用的任何非WAV sample只能是unsupported runtime dependency，不能excluded后伪装closure；
- nested archive/script/executable/HTML/link/LFS/unknown extension整体blocked；
- ancillary不能被SFZ include/sample引用；
- orphan WAV也逐个strict RIFF/RF64/PCM闭合；
- restricted SFZ include/default_path/sample/macro/opcode/URI/dynamic表达边界无回归。

重算canonical subset SHA：顺序、path、entry SHA/bytes、classification必须全部进入；增删/改类/改hash均改变identity或conflict。

### 2.4 Legal evidence

独立读取六个archive内license/readme：

- path唯一、safe、bounded UTF-8；完整text hash/entry hash/bytes准确；
- SPDX/CC0识别不能替代最终legal approval；
- README附加限制、0/2 license、非UTF8、超限、hash/registry/commit不匹配均blocked；
- proposal只可`requires_independent_review|blocked_*`，没有acquired/compatible/ready语义。

### 2.5 Resource、并发与产物

- chunk与entry/total/depth/text/count/ratio exact/max+1；
- read error/cancel/deadline/exception不留下partial/staging/marker；
- 50并发同source产生单一canonical proposal或同一idempotent结果；不同manifest/registry/inspector/archive identity稳定conflict；
- proposal生成不含absolute path/mtime/random/current time；
- schema与semantic validator在写proposal前完成，malformed不落盘；
- 实际六ZIP检查的总读取bytes、耗时与峰值内存有界，不能把大entry整包读入内存。

## 3. 六个真实source复核

逐项独立复算：

- full archive bytes/SHA；
- central entry/directory/extension统计；
- root、license path/hash；
- SFZ/WAV/FLAC与ancillary分类；
- SFZ sample closure；
- proposal schema/semantic/canonical hash；
- status与第一/全部blocker。

预期不是硬编码：四个WAV archive只有在目录/legal/SFZ/WAV全部闭合时才可`requires_independent_review`；Swirly可排除ancillary后继续检查；Virtuosity若runtime SFZ引用FLAC必须保持`blocked_runtime_dependency`。任何实际额外unknown/forbidden内容按事实blocked。

## 4. 零写入与范围审计

前后对比：

- registry仍18 sources，enabled/acquired/ready/pins均0；
- vendor file/dir数量及hash不变；
- 六份Wave 01A proposal、六个ZIP、retained partial bytes/hash/mtime不变；
- outputs/evidence/model/worker runtime无写入；
- Wave 01B只新增任务允许的inspector/schema/manifest/proposals/tests/report；
- 若共享helper有任何改动而未获主Agent显式授权，列范围finding。

## 5. 规定命令

执行Wave 01B任务书第13节全部命令，并额外运行：

- 独立crafted directory/collision/classification harness；
- 同一六ZIP proposal重算两次的byte/hash一致性；
- 50并发同source压力与owned temp leftover统计；
- Python/Ajv schema正反例矩阵；
- scoped diff/禁止区域统计。

所有skip逐项说明；symlink privilege skip不能代替ZIP central metadata link反例。全量npm若受并行lane影响，必须等稳定信号重跑并精确归因，不能伪装PASS。

## 6. 最终门槛

只有同时满足以下条件才PASS：

1. 固定六ZIP/API/路径无外部输入或网络面；
2. 目录metadata严格安全且不写磁盘/不进runtime subset；
3. runtime/legal/ancillary/unsupported/forbidden分类互斥闭合；
4. FLAC/XML/Kontakt/PDF/PNG没有被误标runtime-ready；
5. SFZ/WAV/reference/legal/canonical proposal可独立重算；
6. 资源/并发/错误清理闭合；
7. registry/vendor/ZIP/partial/旧proposal零改、准入仍为0；
8. 全量测试与diff通过；
9. P0/P1/P2均为0。

PASS只允许主Agent另写Wave 01C pin/promotion任务书；它本身不批准许可、不证明sfizz/听感/角色质量，也不允许将任何素材标记ready。
