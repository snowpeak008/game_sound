# Wave 01B Amendment 02：Swirly GUI resource附属文件的封闭分类

> 日期：2026-08-10  
> 触发：真实`swirly-drums`包含`Resources/pictures/*.png`及同目录小型`.txt` GUI sidecar；原实现只允许`GUI/**`路径，和Wave 01B任务书对Swirly GUI资产的明确预期不一致。  
> 性质：封闭路径/扩展澄清，不是通用PNG/TXT放行。

## 1. PNG ancillary边界

以下两类PNG可分类为`excluded_ancillary`：

- safe canonical `GUI/**/*.png`；
- safe canonical `Resources/pictures/*.png`，不递归到其他`Resources`子树。

它们只做固定chunk raw-byte SHA-256/bytes计数，不解码PNG、不执行、不写磁盘、不进入runtime subset、不能被SFZ include/sample引用。路径、NFC/case、size/chunk/entry budgets、link/special/encryption/unknown extra metadata边界全部保留。

任何其他位置的PNG仍fail-closed；不得把本规则扩展为`**/*.png`。

## 2. `Resources/pictures/*.txt` sidecar

实测58个小型`.txt`与Kontakt GUI图片同目录，内容为alpha/animation/resizing等界面资源属性，不是许可文本。仅当同时满足下列条件时可分类为`excluded_ancillary`：

- exact parent为`Resources/pictures`，不递归；
- safe basename，suffix逐字`.txt`；
- strict UTF-8、bytes `1..=4096`、无NUL/control（允许普通CR/LF/TAB）；
- basename/path不含`license|licence|copying|notice|readme|changelog|authors|credits`等legal token；
- 不被SFZ include/sample/default_path引用；
- 不包含URL、absolute path、script marker、binary signature或LFS pointer；
- 只raw hash/bytes，绝不作为运行时或legal evidence。

同目录未知扩展、超限、legal token、非UTF8、unpaired/异常内容保持blocked。是否要求同basename PNG配对必须采用确定性规则并写测试；若现有真实包存在合理未配对sidecar，允许保留为excluded，但proposal必须单列`unpaired_gui_sidecar_count`，不得静默忽略。

## 3. 其他TXT与legal边界

- archive唯一`license`仍是primary license evidence；
- root `changelog.txt`继续作为`legal_metadata`并产生`unreviewed_legal_metadata` blocker，因为它明确包含“License changed”等声明；
- README/NOTICE/COPYING/AUTHORS/CREDITS及其他位置TXT按Wave 01B legal/unknown规则，不因本amendment降为ancillary；
- 本amendment不作CC0最终批准。

新增tiny与真实回归：

- `GUI/x.png`与`Resources/pictures/x.png`接受为ancillary；
- `Other/x.png`拒绝；
- 合法小sidecar接受；legal-token/URL/absolute/script/LFS/非UTF8/NUL/超限/嵌套目录拒绝；
- ancillary不能被SFZ引用，不能进入subset hash；
- `changelog.txt`仍legal blocker；
- 分类计数严格等于non-directory entry总数。

## 4. 错误Swirly开发proposal的精确处置

以下文件由当前实现者在本任务中生成、尚未独立审查，包含过窄的GUI path规则：

`workers/instrument-render/intake/wave-01b-subset-proposals/swirly-drums--dbeb1ad04052da1b--19dc0a0b75a0f5e2.v1.json`

删除前必须再次确认：

- resolved path位于exact Wave01B proposal目录；
- regular、nonlink、nonreparse；
- bytes=`2170758`；
- SHA-256=`0b1f4ef0118b2398de7ab0e1cbab6cb7940fe23f0eead97d10c34f7d41dfad8b`；
- 未被其他Agent改写，且不是registry/旧Wave proposal/ZIP/partial/vendor。

全部相符时，仅授权删除这一错误开发proposal，按本amendment修正并确定性重生成。删除方法、旧identity、不可恢复性和理由写入实现报告；任一identity不符即停止。其他proposal无删除/覆盖授权。

## 5. 不变边界

不改变0网络、六exact archive、retained partial不打开、directory metadata、XML/PDF/Kontakt excluded、FLAC unsupported、SFZ/WAV严格解析、registry/vendor/旧proposal/ZIP/partial零改与0准入/0ready。
