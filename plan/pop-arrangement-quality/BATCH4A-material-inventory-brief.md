# Batch 4A 前置子 Agent 任务书：七风格素材与许可只读盘点

## 1. 任务性质

这是只读前置调查，不修改任何文件、不下载素材、不运行模型。目标是为后续 Batch 4A/4B 提供当前素材事实，不能把“目录存在”写成可用能力。

## 2. 必读

1. `AGENTS.md`、`AI_README.md`、`knowledge/ai_memory/INDEX.md`
2. `plan/pop-arrangement-quality/00-development-plan.md`
3. `workers/instrument-layer/README.md`、`worker.py`、samples/tests
4. `workers/instrument-render/**` 中 catalog、license inventory、rights/来源相关文件
5. 与现有 instrument palette、multitrack、phase2 expansion 相关计划和 tests

## 3. 盘点范围

为摇滚、R&B、民谣、说唱、EDM、主流流行、流行抒情分别映射：

- rhythm/drum/percussion
- bass
- harmony
- motif/countermelody
- texture/space
- transition/fill

每一项标记：

- 已有 instrument/sample ID；
- 实际 catalog 路径是否存在；
- license inventory 是否唯一、非空、可识别；
- 是否有允许本项目使用/未来独立 ModelPack 再分发的明确证据；
- 当前 worker 是否真正能调用；
- 音域、和声、节奏或混音限制；
- `ready / partial / missing / license_unclear`；
- 证据文件和行号。

特别检查：现代 drum kit/kick、electric/sub bass、rock guitar、acoustic guitar、Rhodes/keys、EDM synth/lead/riser、rap beat/fill 是否真实存在。不要用场景铺底或单个 snare 模糊代替完整角色。

## 4. 回报

只向主 agent 返回：

1. 七风格×六角色矩阵；
2. 可立即复用的合法素材；
3. 确认缺失或许可不清的素材；
4. 对 `popular-music-arranger-v1` 的最小素材补齐清单；
5. 需要用户后续批准的付费/登录/特殊许可类别（只写类别，不搜索或下载）；
6. 证据路径/行号和任何不确定性。

不得创建报告文件、修改计划、memory、源码或证据目录。
