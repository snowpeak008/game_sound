# Batch 4A 现有素材与调用面盘点报告

> 盘点日期：2026-08-10  
> 性质：只读源码/库存/许可事实盘点；没有联网、下载、运行模型或修改素材。  
> 结论用途：决定 `popular-music-arranger-v1` 哪些风格必须 fail-closed，以及 Batch 4A 后续 intake 的最小范围。

## 1. 结论

当前七个首批风格在“六类角色素材 + 许可/权利闭环 + section-aware 调用面”意义下，`ready` 数为 **0**。

现有 16 个 SFZ 映射能作为五套固定 `support_layer_v1` preset 的泛用支撑材料复用，但不能证明完整现代鼓组、bass、风格化 harmony、motif/countermelody、风格 texture 或 section transition/fill。不能通过默认开启现有 instrument layer 关闭本计划的复发风险。

标记：

- `P[S]`：存在且已映射，可由现有 support preset 调用，但只构成支撑层；
- `M`：角色所需素材/路线缺失；
- `U[S]`：支撑素材存在，但独立 ModelPack/再分发许可未闭环；
- `R`：角色已形成可执行、许可/hash/权利/段落计划闭环；本次为 0。

## 2. 七风格 × 六角色矩阵

| 风格 | rhythm/drum/percussion | bass | harmony | motif/countermelody | texture/space | transition/fill |
|---|---|---|---|---|---|---|
| Rock | `P[S]` 单 snare+cymbal，非 kit/kick/hat | `M` | `P[S]` piano/strings，无 rhythm guitar | `M` | `P[S]` strings/organ | `P[S]` 通用 roll/cymbal，非 rock fill |
| R&B | `P[S]` 单 snare/cymbal，无 pocket kit | `M` | `P[S]` CP80/piano，非 Rhodes | `M` | `P[S]` strings/vibe | `P[S]` 通用 roll，非 R&B fill |
| Folk | `P[S]` 无 brushed/light percussion | `M` | `P[S]` piano/harp，无 acoustic guitar | `M` | `P[S]` strings/clarinet/harp | `P[S]` 通用 cymbal/snare，非 folk fill |
| Rap | `P[S]` 单 snare，不能算 beat | `M`，无 sub/808 | `P[S]` CP80/piano，非 harmonic-loop route | `M`，无 hook route | `P[S]` 泛用铺底 | `M`，无 rap fill/FX |
| EDM | `M`，无 kick/hat/full kit | `M` | `P[S]` piano/strings，无 synth chord/pad | `M`，无 lead/pluck | `M`，无 EDM synth texture | `M`，无 riser/drop/impact/fill |
| Mainstream Pop | `P[S]` 单 snare/cymbal，非完整 pop kit | `M` | `P[S]` piano/CP80/strings | `M` | `P[S]` strings/harp/vibe | `P[S]` 泛用过门，非 section-aware pop fill |
| Pop Ballad | `P[S]` snare/cymbal，无 restrained kit/brush | `M` | `P[S]` piano/strings，无 acoustic guitar | `M` | `P[S]` strings/organ；choir 为 `U[S]` | `P[S]` 泛用 swell/roll |

## 3. 本地事实证据

### 3.1 素材目录与现有 preset

- `workers/instrument-render/instrument-map.csv` 只有 16 个 ID，集中在 piano/CP80/organ/strings/brass/clarinet/timpani/harp/mallet/snare/cymbal/choir；没有 bass、guitar、kick、hat、Rhodes、synth、lead、riser、808 或 rap beat。
- 16/16 映射 SFZ 的实路径存在，每项能匹配一条非空 inventory 行；这证明“支撑素材可找到”，不证明风格角色 ready。
- `workers/instrument-layer/worker.py` 只有 `warm-underscore`、`epic-orchestral`、`atmospheric-shimmer`、`organic-rhythm`、`sacred-choral` 五套 preset。
- 真实 worker 语义把 snare 定位为 grouped support layer，把 CP80 定位为非 lead 支撑；harp/glock 也不作为旋律证明，因此不得从“文件存在”推导 motif/countermelody。
- 当前输入只是 preset/key/bpm/duration/structure/seed；`structure` 是整数等分网格，不是 `SectionArrangementPlan` 的命名 section、六角色 occupancy 或进入/退出。
- 所有 stem 禁止 solo，README 定位为 accompaniment only；现有 tests 证明确定性 MIDI/五 preset/16 映射，不证明七风格、六角色或听感质量。

### 3.2 许可与权利闭环

| 组 | 当前事实 | 可复用边界 | 尚缺 |
|---|---|---|---|
| CC-BY piano/CP80 | inventory 为 CC-BY 3.0，本地含许可文本 | 可继续作现有伴奏支撑 | attribution/notice、rights record、source-file SHA-256、receipt、独立 ModelPack 交付闭环 |
| CC0 organ/strings/brass/clarinet/timpani/harp/mallet/snare/cymbal | inventory 与本地 CC0 文本允许复用/再分发 | 可作 bed/group/accent | rights record、逐文件 hash、receipt、catalog/SBOM/lock 与离线复验 |
| SSO choir | inventory 声明有限使用，本地 LICENSE 仅链接外部 Sampling Plus 条款 | 仅保留现有 sacred-choral 非歌词背景床事实 | 完整条款本地快照、独立 ModelPack/商业/再分发范围人工确认 |

`source-revisions.json` 目前记录来源、commit、license file 和 selection，但没有每项 source SHA-256、`rights_record_id` 或 license receipt。现有 worker 的 inventory gate 只是“匹配唯一非空许可行”，不能替代 Batch 4A 的权利闭环。

## 4. 最小补齐清单

1. 可独立再分发的现代鼓组：pop/rock kit、轻刷/folk percussion、rap kit、EDM kit；必须覆盖 kick/snare/hat/tom/cymbal 或对应风格组件。
2. bass：electric、acoustic/folk、sub/808 至少形成对应风格闭环。
3. guitar：rock rhythm electric、folk/pop-ballad acoustic。
4. R&B/主流流行 keys：Rhodes 或经人工试听确认的等价角色；不得把 CP80 改名代替。
5. EDM：synth chord/pad、lead/pluck、synth bass、riser/impact/drop-fill。
6. Rap：kick/hat/clap/808/percussion 组件、合法 fill/FX、可执行 hook/motif 接口。
7. 七套独立 section-aware profile、角色进入/退出/稀释、transition/fill event；不能共用一个模板只改名字。
8. pitched role 的 chord map/adherence gate；无法验证时只允许无音高 rhythm/transition 或低风险 texture。
9. 每项 catalog、完整本地 license/receipt、source snapshot/revision、逐文件 SHA-256、rights record、SBOM/lock、离线复验与人工试听证据。

### 4.1 本地未映射 SFZ 的二次穷举

对 `workers/instrument-render/vendor/**` 进行不跟随 reparse point 的只读 SFZ/sample 引用闭合检查后，得到：

- vendor 共 87 个 `.sfz`；15 个被现有 map 引用，72 个未映射；
- 72 个未映射项中只有 4 个 sample 引用闭合：Pianet T、Wurlitzer EP200、VSCO OrganQuietPedal、VSCO Timpani；
- Pianet T（49/49 refs）与 Wurlitzer EP200（48/48 refs）可进入“泛 electric keys 候选”后续 intake 评估，但现有 inventory/source metadata 没有对具体 SFZ/sample 建立精确 rights/hash/receipt 绑定，状态仍是 `license_unresolved`；
- OrganQuietPedal（11/11）和 Timpani（28/28）最多是 support/transition 候选，不能填现代 bass、drum kit、guitar 或 synth 缺口；
- 67 个未映射 VSCO SFZ 的 leaf sample 引用全部缺失；`GM-StylePerc.sfz` 有 220 个 region/ref 但 220/220 缺失，不能因名称含 GM 就当完整 drum kit；7 个 Contrabass SFZ 共 317 refs 全缺失；
- SSO 的额外 SFZ 是已映射 Mixed Chorus 的 include fragment，不是新乐器，且许可仍不闭合；
- 全部 vendor SFZ 对 guitar/gtr、synth/Rhodes/808、kick/hat/tom/ride 的边界检索为 0；本地仍硬缺 guitar、现代 drum/beat、bass/808、synth/lead/riser。

因此，本地穷举只能把 Pianet T/Wurlitzer 加入候选研究，不能消除外部素材或程序化路线需求；在精确 license receipt、rights record、逐文件 SHA-256、source revision 和调用面完成前，两者也不得启用。

## 5. 后续执行门禁

### 5.1 可以自主继续的工作

- 对本地现有 CC0/CC-BY 支撑素材建立只读 hash/目录候选清单；
- 设计 intake schema、rights record、receipt、catalog 和 ModelPack 边界；
- 研究可合法再分发的候选来源及其公开条款，但不得点击接受或下载受限内容；
- 设计/实现不依赖第三方采样的程序化鼓/合成路线，但仍需依赖许可/SBOM 和人工听审。

### 5.2 必须暂停并由用户决定

- 付费、订阅、登录下载、点击接受 EULA 或账号绑定；
- 禁止或未明确允许独立再分发、ModelPack 嵌入、样本提取/再打包；
- 地域、商业用途或署名方式存在额外条件；
- CC-BY attribution/notice 的最终交付方式；
- SSO Sampling Plus 对独立 ModelPack/商业再分发的法律结论；
- 无可再分发素材时，是否采用“用户自行安装素材 ModelPack + 缺包 fail-closed”。

AI 和软件不得代签条款、代做法律批准或把未知许可标为 ready。

## 6. 对后续批次的约束

- Batch 3 的 route overview 在 `popular-music-arranger-v1` 尚未逐风格闭合时必须返回精确 blocker。
- Batch 4B 不得在任何风格使用旧 support preset 冒充 guarded route。
- 每个风格独立开启；一个风格 ready 不能使其他风格 ready。
- 素材补齐仍不等于调用面闭合；没有 section-aware role/event manifest 时继续 blocked。
- 机器检查不能批准听感、和声审美、人声遮蔽或 source-quality-90；人工最终听审仍是独立门禁。
