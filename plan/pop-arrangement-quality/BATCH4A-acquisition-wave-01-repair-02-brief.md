# Batch 4A 获取 Wave 01A Repair-02 任务书：signed URL分类与handle-bound marker释放

> 日期：2026-08-10  
> 执行者：原Wave 01A实现子Agent（Codex 5.6 Terra，max）。  
> 触发：第二次独立复验`FAIL`，P0=0、P1=2、P2=2。  
> 本批只关闭报告02四项，不进入Wave 01B、不批准素材。

## 1. 必读与范围

完整重读根规则、主计划、Wave原brief、signed-URL amendment、Repair-01 brief/lock amendment/实现报告、独立报告01/02和当前源码/schema/tests。

允许修改：

- `tools/music/material_intake/acquisition_wave01.py`；
- `schemas/music/material-acquisition-pin-proposal.v1.schema.json`（仅URL observation条件确需时）；
- `tests/python/test_material_acquisition_wave01.py`；
- `tests/js/material-acquisition-wave01.test.mjs`；
- 恰好六份proposal仅在identity规则确实改变文件名时离线重建；
- Repair-02实现报告。

禁止修改registry、vendor、通用intake framework、archive目录/XML/FLAC门禁、模型、音频、Rust、UI、IPC/MCP、`outputs/**`、`evidence/**`。真实网络请求应为0；不得重下载或处理retained partial。

先固化报告02的四项RED，再改production。

## 2. 冻结动态signed URL分类

### 2.1 当前Wave唯一合法chain

当前六项官方实物均为一跳：

```text
chain[0] = canonical stable github.com initial URL, query_present=false
chain[1] = ephemeral release-assets.githubusercontent.com URL, query_present=true
final_url = chain[1]
```

本Wave proposal语义冻结为恰好两个observations。若GitHub未来改变redirect结构，必须fail-closed并另开计划，不做宽松fallback。

`chain[1]/final_url`必须同时满足：

- scheme精确`https`；
- host精确小写`release-assets.githubusercontent.com`；
- path严格匹配`/github-production-release-asset/{positive-decimal}/{lowercase-uuid}`，无query原文持久化；
- `query_present=true`；
- final与chain[1]逐字段完全相等。

stable initial必须继续由frozen owner/repo/tag/asset逐字重建，host=`github.com`且`query_present=false`。

### 2.2 单一分类helper

实现一个本地权威helper，由上述事实判定`stable_initial`或`ephemeral_signed_release_asset`。schema条件、Python semantic validator、proposal writer和identity必须使用同一冻结语义；不能只查看`query_present`。

identity只允许删除已通过完整semantic分类的`final_url.exact_url_sha256`和`redirect_chain[1].exact_url_sha256`。任何其他observation的hash必须保留或整份proposal拒绝。`_proposal_identity`不得对未通过semantic验证的输入静默归一化。

必测：

- reviewer的稳定`github.com`+fake query flag+两个hash写入级复现必须变为`PROPOSAL_INVALID`或promotion conflict，绝不能幂等；
- release-assets host大小写/端口/错误prefix、非数字ID、非lowercase UUID、query=false、chain 0/1/3项、final!=tail全部拒绝；
- 真实合法signed final仅hash变化仍幂等；host/path/query/chain任一变化仍冲突或拒绝；
- initial hash永远参与identity；raw signed query仍零持久化。

## 3. Windows marker必须handle-bound

### 3.1 生命周期

Windows上，创建marker时必须取得一个可读、可写、可删除的ownership handle，并从创建成功一直持有到protected body结束及cleanup commit：

- 创建必须是`CREATE_NEW`等价的独占创建；
- share只允许合法waiter读取/必要写入，不允许第三方delete/rename owner对象；
- handle打开时使用不跟随reparse的语义；
- 随机payload写入、flush、稳定volume/file identity、size/type均从该handle验证；
- protected body期间不关闭ownership handle；
- cleanup从同一handle重新读回exact payload/size/type/identity；
- 删除必须通过同一handle设置delete disposition（Windows可用`SetFileInformationByHandle`/等价handle-bound API），禁止再按canonical path调用`Path.unlink/os.unlink`；
- handle-bound delete成功后关闭handle；若其他reader暂时阻止delete，保留同一handle并有界重试；
- identity/payload/type不匹配或API不支持时typed fail-closed并保留，不得降级为path unlink。

可以使用Python标准库`ctypes`/`msvcrt`实现一个极小Windows-only wrapper，但只允许固定module-owned lock path上的`CreateFileW`、`GetFileInformationByHandle`、bounded read/write/flush和`SetFileInformationByHandle`/`CloseHandle`；必须声明arg/restype、检查所有return/last-error、RAII/finally关闭，禁止任意path/public API扩展和新依赖。若选择其他方案，必须先证明同一handle完成compare-and-delete且无path窗口。

非Windows分支不得因Windows wrapper导致import/compile/test回归，也不得声称path unlink具有同等级原子性；当前正式验收平台为Windows。

### 3.2 必测

- 原reviewer hook在“验证完成、删除提交前”尝试替换：replacement必须被OS拒绝，或handle-bound delete只删除原owner对象；foreign文件必须存活，release不能误报；
- owner handle存活的整个body期间，rename/remove/replace同路径重建均不能分裂预算锁；
- 真实reader短暂持有后关闭：owner通过同一handle删除，waiter随后正常取得锁；
- persistent reader到deadline：typed cleanup error、owner marker保留、无假成功；
- 同payload不同identity、同identity不同payload、reparse/special/missing全部保留；
- delete commit后不再按canonical path二次检查/删除；
- body error+cleanup error保留主错误且不会无界等待；
- 20×50进程外层硬timeout继续0 hang、每轮1 archive/1 proposal/0 partial/0 marker。

## 4. 真正的cleanup hard bound

- cleanup必须使用不受调用者/业务测试注入影响的真实monotonic clock；可把真实clock在模块加载时封闭保存；
- logical/injected monotonic不得成为唯一deadline依据；
- attempt上限必须由0.5秒deadline和10ms poll共同推导，另设更小固定硬上限作为纵深；
- 每次API尝试前与sleep前均检查真实remaining，sleep不得跨越remaining；
- 固定fake monotonic+持续sharing的独立复现必须在0.5秒语义边界内退出；测试可给小量调度容差，但不得再出现64×10ms的结构性0.64秒下限。

## 5. File identity边界

`_stable_file_identity`及Windows handle identity均要求device/volume和inode/file-index为非布尔正整数；0、负数、缺失、类型错误全部typed拒绝。补`device=0`与`inode=0`正反矩阵。

## 6. 回归、禁止状态与命令

重复Repair-01全部命令和独立20×50压力；另报告：

- 四项RED转绿输出；
- handle创建/share/delete disposition及真实Win32错误；
- deadline attempts/真实elapsed；
- 六份proposal/archive hashes、blocked原因；
- registry 18/0/0/0/pins0、vendor零写、partial未动；
- 所有skip与网络请求数。

必须执行：

```powershell
python -m compileall tools/music/material_intake
python tools/music/material_intake/run_batch4a_tests.py
python -m unittest discover -s tests/python -p "test_material_acquisition_wave01.py"
node --test tests/js/material-intake-batch4a.test.mjs
node --test tests/js/material-acquisition-wave01.test.mjs
npm.cmd run check:workspace
npm.cmd test
git diff --check -- tools/music/material_intake workers/instrument-render/intake schemas/music tests/python tests/js plan/pop-arrangement-quality
```

## 7. 退出标准

- 动态hash只能由严格release-assets URL类别剥离，fake flag不能launder稳定hash；
- Windows cleanup从创建到删除持续绑定同一handle，foreign replacement不可能被path unlink误删；
- 真实hard deadline与identity零值边界闭合；
- 20×50、六份proposal、全量命令和零准入状态通过；
- 实现者不自判PASS，交同一reviewer第三次独立复验。

