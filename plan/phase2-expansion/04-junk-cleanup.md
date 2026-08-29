# W4 · 垃圾文件清理

## 目标

清掉项目里误建的空文件/乱码文件和 spike 遗留大文件,让根目录可辨认。**先做**(用户要"能看清")。

## A. 根目录误建文件(确认后删)

均为**未跟踪、0 字节空文件**,系终端误重定向/粘贴产生:
- `1.0`、`1695s`、`30min)`、`Value`、`audible`、`maxposs`、`option.seconds`、`span`
- 乱码中文名文件(mojibake,git status 里显示为 `\3xx...` 转义 / 含 "odex" 片段等):
  `30min)锆...`、`缂撳瓨...`、`鈿狅笍`、`鈿狅笍鈿狅笍`、`鍐茬獊鍙戠幇锛圕odex`、`鐢ㄦ埛瑕佺殑鏁堟灉`、`閽愯尅...`

处置规则:
- 逐个确认是 **0 字节 或 明显乱码无意义**再删;非空/拿不准的**移到 `_trash/` 不直接删**(organize-workspace 纪律)。
- **必须保留**:`Timbre 1.0.lnk`(启动器)、`PROJECT.md`、`README.md`、`AGENTS.md`、`AI_README.md`、`LICENSE`、所有真实目录(apps/crates/plan/knowledge/tests/tools/schemas/licenses/offline-cache/spike 等)、所有构建/锁文件(Cargo.*、package*.json、uv.*、*.toml)。

## B. spike 大文件清理

- **保留**:`spike/instrument-track-v2/vendor/SalamanderGrandPiano/`(CC-BY 钢琴,将来 W1 产品钢琴源)+ 两轮 WAV 产物(v1/v2 留档对比)+ render 脚本 + README/report。
- **清掉**:`spike/instrument-track-v2/vendor/Virtual-Playing-Orchestra3/`(GB 级,已否决不用)、`spike/instrument-track-v2/downloads/*.zip`(大压缩包)、任何临时 `.venv/`。
- 目的:把 spike 从"几个 GB"压回"够复现 + 留档"的小体量。

## C. 根目录整洁复查

- 扫一遍根目录还有无其他明显临时物/散落文件;可疑的进 `_trash/`,不删。
- 更新/补 `.gitignore`,把 spike 的 venv、大 vendor、下载压缩包挡在版本控制外,防止再次污染 git status。

## 交付物

- 删除/移动清单(删了什么、移了什么进 _trash、为什么)。
- 清理后 `git status` 根目录干净、可辨认。
- 更新后的 `.gitignore`。

## 红线

- 只清确认的垃圾;拿不准一律 `_trash/`,不删。
- 不碰源码、不碰 Salamander、不碰启动器与文档、不 commit。
