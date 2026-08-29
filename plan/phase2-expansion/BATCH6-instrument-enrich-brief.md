# 第六批 · 乐器"治单薄"(升级呈现,不换库)

> 用户实听:乐器整体单薄、质量一般。根因一半是**孤立干声单音 stem 的呈现方式**(免费采样最吃亏的听法),一半是免费采样音质天花板(已认,不换库)。本批**只升级渲染/呈现**:加混响空间 + 丰满编配 + 立体声 + 多乐器叠层合奏 demo。纯 sfizz/CPU,不碰 AceStep/GPU。**人声本阶段彻底不动。**

## 硬边界
- **不换库、不下新采样库**(音质天花板已认)。只改 MIDI 编配 + 后期(混响/立体声/混音)。
- 仍**只做群奏/铺底/叠层/混音**语境,**绝不暴露独奏**。
- 混响用 **pedalboard.Reverb**(0.9.24 已装,算法混响无外部IR无许可问题);若要用卷积IR须是CC0/CC-BY并登记。

## 任务
### 1. 单乐器"去薄"重渲(16件)
对已 map 的 16 件各重渲一版**更丰满**的 demo:
- **编配加厚**:从单音/双音 ostinato 改成**饱满和声**(三/四和弦持续、八度叠置、合理声部),该长音的给足时值;
- **力度/表情**:MIDI 力度有起伏(利用 SFZ 的 velocity/round-robin 层,别一个力度到底);
- **立体声 + 混响**:输出立体声,套 pedalboard.Reverb 给空间;
- **干/湿都留**,manifest 记参数,供 A/B。

### 2. 多乐器叠层合奏 demo(本批重点,2-3 段)
这才是证明"当铺底不薄"的关键。渲 2-3 段**小合奏场景**(各自混音+混响+立体声铺开),例如:
- **温暖场景**:钢琴 bed + 弦乐群 sustain + 木管铺层;
- **史诗场景**:弦乐群 + 铜管群 + 定音鼓滚奏 + 镲 swell;
- **氛围场景**:氛围 pad(弦乐/合唱) + 竖琴 + glockenspiel/vibraphone 点缀。
- 每段:分别渲各 stem → 电平平衡混音 → 立体声铺开 → 整体混响。可参考 W3 `genre_playbooks.md` 的编制建议。
- (合唱若入场景,用已定案的 SSO+混响那条,见记忆 choir-sampled-sso-reverb-decision。)

### 3. 汇总
- 落 `workers/instrument-render/demos-v2/`(单乐器去薄版) + `workers/instrument-render/ensemble-demos/`(合奏场景) + 各自 manifest(编配/混响/混音参数 + 语境)。
- 旧的 `demos/`(v1 干声单音)保留留档对比,别删。

## 红线
不换库不下新采样;不碰 infra/DTO;不 commit;绝不暴露独奏;混响IR若引入须CC0/CC-BY登记。

## 停止条件
sfizz渲染失败/pedalboard不可用/混音出错 → 输出能出的部分 + 报告卡点,不硬卡。

## 报告答清:①16件去薄版渲了几件(干/湿)②合奏场景渲了几段、各含哪些乐器③混响/混音怎么做的④是否比 v1 单音干声明显更厚(你的观察,最终用户耳判)。

## 收尾(workerId 由 leader 发你)
1. `update_task_binding(id=<workerId>, status="completed", progress=100, completionSummary="乐器去薄:单件N版+合奏M段,混响pedalboard")`
2. `report_to_leader(workerId=<workerId>, status="completed", summary="乐器治单薄完成,详见PTY")`
3. queued/leader busy → 不重试。
