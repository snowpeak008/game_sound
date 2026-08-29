# 死测试 + 孤儿代码清理

> 三模式重构后,大量 0.x 旧工作台代码从 `main.tsx` 已完全不可达。规则:**用到的留,没用到的清。**
> Leader 已完成静态可达性侦查,结论固化于此。Codex 按本文执行。

## 判死活的硬信号(Leader 已验证)

从 `apps/desktop/src/main.tsx` 静态 import 闭包 = 当前活着的全部功能:

```
main → App、theme(→dark-neutral.json)
App  → audio/preview-progress → preview-session → transport
       ipc/generation、ipc/app-info
       presets/music-presets、presets/ai-providers
       timeline/viewport
       components/{SimpleMusicPanel, ExpertMusicPanel, ProviderSettings}(中文已内联进组件)
```

闭包之外的模块只被测试、或被孤儿之间互相 import → **死代码**。

---

## PART 1 — 删除死源码(整文件 `git rm`)

以下模块从 main 完全不可达,连源码删:

- `apps/desktop/src/candidates/` **整个目录**(20 个 .ts:audition-compare / audition-feedback / audition-quality-scorecard / audition-remediation-*(12) / audition-remediation-iteration*(若干) / review 等)
- `apps/desktop/src/audio/procedural-preview.ts`
- `apps/desktop/src/audio/preview-summary.ts`
- `apps/desktop/src/audio/preview-target-link.ts`
- `apps/desktop/src/dialogue/workbench.ts`(删后若 `dialogue/` 空则删目录)
- `apps/desktop/src/timeline/interactions.ts`
- `apps/desktop/src/timeline/clip-parameters.ts`
- `apps/desktop/src/timeline/ghost-commit.ts`
- `apps/desktop/src/i18n/index.ts`(全项目无人 import,文案已内联进组件;删后若 `i18n/` 空则删目录)

**不许碰的活模块**:App.tsx、main.tsx、audio/{preview-progress,preview-session,transport}、ipc/*、presets/*、theme/*、timeline/viewport.ts、components/*。

---

## PART 2 — 删除死测试(整文件删)

subject 模块已死的测试文件,整文件删:

- 全部 `candidate-audition-*.test.mjs`(px-008/010/011/012/013/014/015/016/017/018/019/020/021/022/023/024/025/026/028 等)
- `candidate-review-p2-020.test.mjs`(读 candidates/review)
- `character-voice-assignment-p3-002.test.mjs`
- `listening-review-pack-p2-024.test.mjs`
- 全部 `procedural-preview-*.test.mjs`(px-004/009/027/029/030/031/032/033/034/035/036/037/038)
- `audio-preview-summary-px-007.test.mjs`(读 preview-summary)
- `audio-preview-target-link-px-006.test.mjs`(读 preview-target-link)
- `workbench-shell-p1-004.test.mjs`(读旧 workbench 壳)
- `timeline-interactions-p1-018.test.mjs`(读 interactions/ghost-commit)
- `clip-parameters-p1-019.test.mjs`(读 clip-parameters)
- `i18n-registry-p1-002.test.mjs`(读 i18n/index)

判据:一个测试文件若 `read()/readFile` 的 `apps/desktop/src/...` 目标**全部**落在 PART 1 死名单里 → 整文件删。

---

## PART 3 — 活功能测试:只删脆断言,保留行为+红线

这些文件读的是**活模块**,文件保留;只删掉针对 `App.tsx` 源码做字符串匹配的那几个 `test()` 块(`assert.match(appSource, /符号/)` / 针对 App.tsx 内容变量的结构断言,它们因重构把接线挪进 components/ 而失配),**保留**:①对活逻辑模块的行为测试;②针对该逻辑模块自身源码的 `doesNotMatch` 红线(禁持久化/IO)。

- `audio-preview-progress-px-005.test.mjs` → 保留 3 个 progress 行为测试 + 逻辑模块红线;删「progress ... wired to App animation frames」这个读 App.tsx 的块。
- `audio-preview-session-px-003.test.mjs` → 保留 session 行为;删读 App.tsx 的接线块。
- `timeline-viewport-p1-016.test.mjs` → 保留 viewport 行为;删读 App.tsx 的接线块。
- `dual-mode-music-ui.test.mjs` → 保留对 components/ipc 的断言;删失配的 App.tsx 旧布局结构断言。
- `desktop-shell.test.mjs` → zh-CN 文案目录守卫守的是已废弃设计(文案已内联),删失配块;保留仍成立的壳断言(若无则整文件删)。

原则:改完这些文件后每个剩下的 `test()` 必须真过,不许留“为了绿而空壳”的断言。

---

## PART 4 — 真回归:P1-003 裸色值守卫(保留测试,修源码)

`theme-pack-p1-003.test.mjs` 的「组件源码不许有裸 `#色值`」不是快照,是重构把硬编码颜色带回了源码。**保留该测试**,改源码让它合法通过:把 `collectSourceFiles` 扫到的 offender 文件里的裸十六进制色值挪到设计 token / theme。先跑该测试拿到 offender 清单再改;注意确认 `collectSourceFiles` 的 glob 范围(大概率只扫 .ts/.tsx,不含 styles.css / theme json)。

---

## 验收

1. `npm test` → **fail 数为 0**(当前 50 fail)。
2. `npm run check:workspace` 通过。
3. `apps/desktop` 前端 `tsc`/build 编译通过(删孤儿不应破坏,因无人 import)。
4. 无残留空目录(candidates/ dialogue/ i18n/)。
5. 汇报:实删了哪些源码/测试文件、strip 了哪些 test 块、P1-003 改了哪些色值。

## 红线(勿越)

- 不许碰 PART 1 「活模块」清单里的任何文件的**功能**(只在 PART 3/4 按规定改测试/色值)。
- 不许改基础设施层 AI/生成逻辑(sft 硬禁令等与本次无关)。
- 有拿不准是否真孤儿的模块 → 停下问 Leader,别猜删。
