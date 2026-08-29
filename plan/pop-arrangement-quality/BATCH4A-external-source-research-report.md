# Batch 4A 外部素材与程序化路线候选报告

> 访问日期：2026-08-10  
> 性质：只读联网研究；只采用项目官方仓库、作者页与官方许可文本。  
> 本次没有下载、安装、登录、付款、接受条款或修改素材。候选均非 `ready`。

## 1. 总结

可行的最小路线是：

- 真实乐器优先从 CC0 样本候选中 intake：通用/刷鼓、真电贝斯、upright bass、真电吉他、尼龙吉他；
- Rap/EDM 的电子 kit、sub/808、synth bass/chord/pad/lead/pluck、riser/impact 使用项目自有程序化 DSP；
- 现有 CP80/Pianet/Wurlitzer 只能使用真实名称，不能称 Rhodes；
- 真实 Rhodes 与钢弦民谣吉他仍是明确 blocker；
- CC-BY 候选与 CC0 core 分包，不能丢失署名、许可链接、修改说明或向下游增加限制；
- NC/GPL/SA/custom/unknown 不进入首批 proprietary/independent ModelPack。

这组候选仍需批准后的获取、source snapshot、SHA-256、license receipt、rights record、SBOM/lock、SFZ/sfizz 兼容、角色事件、和声/遮蔽检查与人工试听。因此七风格当前仍是 0 ready。

## 2. 推荐候选

| 角色 | 候选与固定点 | 官方事实摘要 | 状态 |
|---|---|---|---|
| 通用 Pop/R&B/一般 Rock 鼓 | [Virtuosity Drums](https://github.com/sfzinstruments/virtuosity_drums)，[LICENSE](https://github.com/sfzinstruments/virtuosity_drums/blob/master/LICENSE)，[v0.925 / 9f04cf9](https://github.com/sfzinstruments/virtuosity_drums/releases/tag/v0.925) | contemporary live/jazz kit、6 路混音、snare/hat/cymbal/roll/GM percussion；样本和映射 CC0 | `promising_cc0` |
| Folk 刷鼓/轻打击 | [Swirly Drums 作者页](https://shop.karoryfer.com/pages/free-swirly-drums)，[repo](https://github.com/sfzinstruments/karoryfer.swirly-drums)，[license](https://github.com/sfzinstruments/karoryfer.swirly-drums/blob/main/license)，[v1.104 / c40dafe](https://github.com/sfzinstruments/karoryfer.swirly-drums/releases/tag/v1.104) | 4,700+ samples，brush stir/flutter、6 开度 hi-hat、kick、5 tom、cajon、手打击；CC0 | `promising_cc0` |
| Rock/Mainstream Pop 真电贝斯 | [Growlybass](https://github.com/sfzinstruments/karoryfer.growlybass)，[LICENSE](https://github.com/sfzinstruments/karoryfer.growlybass/blob/master/LICENSE)，[v1.002 / 4f48326](https://github.com/sfzinstruments/karoryfer.growlybass/releases) | Squier Jazz Bass，多 velocity/RR；CC0；不代替 808 | `promising_cc0` |
| R&B/Rap/Pop 真电贝斯 | [Swagbass](https://github.com/sfzinstruments/karoryfer.swagbass)，[LICENSE](https://github.com/sfzinstruments/karoryfer.swagbass/blob/master/LICENSE)，[v1.001 / 9d10fca](https://github.com/sfzinstruments/karoryfer.swagbass/releases) | 作者定位 hip-hop bass，多 velocity/RR；CC0；不代替 sub/808 | `promising_cc0` |
| Folk/Ballad upright bass | [D. Smolken Double Bass](https://github.com/sfzinstruments/dsmolken.double-bass)，[LICENSE](https://github.com/sfzinstruments/dsmolken.double-bass/blob/master/LICENSE)，[v1.001 / c2985eb](https://github.com/sfzinstruments/dsmolken.double-bass/releases) | 真实 upright/double bass，arco/pizz/noise；CC0；不能称 acoustic bass guitar | `promising_cc0` |
| Rock 真电吉他 | [Emilyguitar](https://github.com/sfzinstruments/karoryfer.emilyguitar)，[LICENSE](https://github.com/sfzinstruments/karoryfer.emilyguitar/blob/master/LICENSE)，[v1.001 / b4920dc](https://github.com/sfzinstruments/karoryfer.emilyguitar/releases) | 真实 Epiphone，含 major/minor/power chord SFZ；direct 录音；CC0 | `promising_cc0` |
| 预处理 Rock 吉他备选 | [FreePats Distorted Electric Guitar](https://freepats.zenvoid.org/ElectricGuitar/distorted-electric-guitar.html) | 真实 Fender 经 amp/effects，SFZ FLAC/WAV/SF2，作者页标 CC0 | `promising_cc0` |
| Folk/Ballad 尼龙吉他 | [FreePats Nylon Guitar](https://freepats.zenvoid.org/Guitar/acoustic-guitar.html) | 西班牙古典尼龙弦，SFZ FLAC/WAV/SF2，CC0；不能称 steel-string | `promising_cc0` |
| 轻打击/texture | [FreePats World Percussion](https://freepats.zenvoid.org/Percussion/world-and-rare-percussion.html) | cajón/bongo/shaker/tambourine/clap/claves/conga 等，CC0；不是 full modern kit | `promising_cc0` |
| Modern keys（非 Rhodes） | [Greg Sullivan E‑Pianos](https://github.com/sfzinstruments/GregSullivan.E-Pianos)，[LICENSE](https://github.com/sfzinstruments/GregSullivan.E-Pianos/blob/master/LICENSE) | CP80/Pianet T/Wurlitzer EP200，CC BY 3.0；ARIA extension 需兼容测试 | `promising_cc_by` |
| 可选 oscillator 原料 | [AKWF](https://github.com/KristofferKarlAxelEkstrand/AKWF-FREE)，[LICENSE](https://github.com/KristofferKarlAxelEkstrand/AKWF-FREE/blob/main/LICENSE.md) | CC0 单周期波形；不是现成 pad/lead/pluck 或真实乐器 | `promising_cc0` |
| Rock 更完整鼓组备选 | [MuldjordKit](https://github.com/sfzinstruments/DrumGizmo.MuldjordKit)，[LICENSE](https://github.com/sfzinstruments/DrumGizmo.MuldjordKit/blob/master/LICENSE) | Tama Superstar，多 kick/tom/hat/cymbal、16 mic；CC BY 4.0；需锁 commit | `promising_cc_by` |

现有 VCSL 仍可做单件 percussion/texture；其 [官方仓库](https://github.com/sgossner/VCSL) 与 [LICENSE](https://github.com/sgossner/VCSL/blob/master/LICENSE) 为 CC0，但它不能冒充 full kit、真实 guitar/bass/Rhodes。

## 3. 程序化电子路线

建议由项目自有、无第三方样本的受限 DSP 实现：

- `procedural_drum_electronic`：sine/body/click/pitch-envelope kick；noise/filter/envelope snare/hat/clap；resonator tom/perc；只用于 Rap/EDM 电子节奏，不称真实 acoustic/brush kit；
- `procedural_sub_808`：sine/triangle、pitch drop、glide、受限 saturation；只用于 sub/808，不称电/原声 bass；
- `procedural_synth`：解析 oscillator/filter/envelope/noise 生成 synth bass/chord/pad/lead/pluck/hook；
- `procedural_riser_impact`：noise/pitch sweep、transient/tail 形成 buildup/drop transition；
- 不用程序化 DSP 冒充真实 guitar、bass 或 Rhodes。

仍需固定算法/参数/seed、48 kHz、抗 alias/anti-click、峰值/响度/mono/masking tests、输出/事件 manifest 与人工听审。不要为此引入未审查依赖；物理建模只作为未来研究，可参考 [Julius O. Smith 原始技术著作](https://www.dsprelated.com/freebooks/pasp/)，不构成当前听感证明。

## 4. 明确排除或暂停

| 候选 | 官方证据 | 结论 |
|---|---|---|
| jRhodes3d | [LICENSE](https://github.com/sfzinstruments/jlearman.jRhodes3d/blob/master/LICENSE) | samples 是 CC BY-NC 4.0；control/example 才是 CC0。商业/独立 ModelPack 必须另获作者书面许可，当前 `license_incompatible_risk`。 |
| FreePats FSS Steel-String | [项目页](https://freepats.zenvoid.org/Guitar/steel-acoustic-guitar.html)、[许可说明](https://freepats.zenvoid.org/licenses.html) | GPLv3+exception 只保护混入 composition 的结果，不闭合 standalone sample ModelPack/RAR；`license_incompatible_risk`。 |
| Open Samples | [官方 repo](https://github.com/pumodi/open-samples) | 自定义条款禁止重打包 sampler/sample pack，并排除 AI/generative-AI 音乐；`not_suitable`。 |
| Salamander Drumkit | [官方 repo](https://github.com/endolith/Salamander-Drumkit) | CC BY-SA；share-alike 与首批专有独立 ModelPack 目标冲突；`license_incompatible_risk`。 |
| Sample Pi | [官方 repo](https://github.com/alex-esc/sample-pi) | 无全包 root license，子目录来源混合；`redistribution_unclear`。 |
| Stargate sample pack | [repo](https://github.com/stargatedaw/stargate-sample-pack)、[LICENSE](https://github.com/stargatedaw/stargate-sample-pack/blob/main/LICENSE) | 虽标 CC0，但缺本项目所需逐资产来源/授权/hash 证据，不进首轮；`terms_confirmation_required`。 |

真实 steel-string 与真实 Rhodes 在取得明确可再分发授权前保持 blocked。用户若未来要推进 jRhodes，书面许可必须覆盖商业使用、修改、格式转换、独立包再分发及 AI 音乐用途；AI 不代签。

## 5. 运行时与 ModelPack 约束

- `sfizz` [官方仓库](https://github.com/sfztools/sfizz) 已于 2026-06-21 archive；其 [BSD-2-Clause](https://github.com/sfztools/sfizz/blob/develop/LICENSE) 只覆盖播放器代码，不覆盖样本。
- 不升级或在线安装 sfizz；使用现有 retained runtime 做实际 preflight。
- ARIA SFZ v2/Level 2 包必须逐项实测，不能因扩展名是 `.sfz` 就标 compatible。
- 建议分包：`cc0-core`、`cc0-brush-folk`、可选 `cc-by-rock-drums`、可选 `cc-by-keys`、`procedural-electronic`；NC/GPL/SA/custom/unknown 不混入。
- CC BY 义务以 Creative Commons 官方 [4.0 legal code](https://creativecommons.org/licenses/by/4.0/legalcode.en) 与 [3.0 legal code](https://creativecommons.org/licenses/by/3.0/legalcode.en) 为准；CC0 仍无保证且不替代第三方权利核验，见 [CC0 legal code](https://creativecommons.org/publicdomain/zero/1.0/legalcode.en)。

## 6. 下一步门禁

1. 先实现 allowlisted intake/schema/rights/hash/SBOM/limits，不让下载器接受任意 URL/path。
2. 首轮只获取固定 release/commit 的 CC0 候选；CC-BY 独立批次和 NOTICE。
3. 检查 archive traversal/link/resource budget、LFS pointer、sample closure、include/default_path、license 文件与内容 hash。
4. 使用现有 sfizz 做离线兼容 smoke；输出必须 48 kHz，但不得改写源样本后掩盖 source hash。
5. 人工试听决定是否承担角色；名字、官方描述与机器指标都不能自动批准听感。
6. 风格按各自闭合逐项开启；未闭合的角色继续 `ARRANGEMENT_PALETTE_NOT_LICENSED` / `ARRANGEMENT_ROUTE_UNAVAILABLE`。
