# 槽位分类学与主题推导图 —— 语义定稿(供 Codex 落 schema;版本见版本块)

```
documentId: timbre-sfx-slot-catalog-derivation-semantics
documentVersion: 1.3
supersedes: 1.2 → 1.1 → 1(同路径,2026-08-23;1.2 前版本未留快照,1.2 起有 git 快照 60c6f3b)
status: 供用户审查,未经批准不进入执行
note: 再修订前必须先快照旧版(git commit)。批准时的精确内容 SHA 由外部批准清单
      (approval manifest,批准流程中由 Codex 生成)绑定,本块不自记 SHA。
```

日期:2026-08-23
配套:[合同修订稿](THEME-VOCABULARY-CONTRACT-AMENDMENT-v1.md)(已通过)、手册与标准(现行版,版本以各自版本块为准)
v1→v1.1 变更:direction 拆为 axis+polarity;repetitionLifecycle 拆为 triggerFrequency+playbackLifecycle;A3 改为 outcomeClass 区分;节点独立 eventScoreId+scoreSha256、继承走 scoreFamilyId;状态改应用权威计算;推导边改 primaryRelationKind+semanticOperations[],changedDimensions 自动计算;三个开放项按 Codex 结论定案。
v1.1→v1.2 变更:triggerFrequency 从语义向量移为产品使用约束字段(不参与推导/可听提示);directionAxis 枚举扩为方向轴注册表(新增 activation/selection/engagement/connectivity/transfer);版本块补 documentId 与快照规则。
v1.2→v1.3 变更:**28 槽属性全量冻结表**(outcomeClass 十值枚举定稿,逐槽 oc/向量/trig/prom/备注,批准后 Codex 不得实施期自行增改);**primaryRelationKind 真值表**(五 kind 合法操作形状,mirror 恰 1 项限 polarity、ordinal_scale 限相邻级、compound 禁单 kind 归约);**axis+polarity 计为两项操作禁止合并**,含 axis 变更的关系不可成边;`delete_commit` 改为独立 root(原 compound 示例实为 4 维变化违反 C3/C9),compound 示例换为 notify→notify_priority。

本稿只定义**语义**。三层分离:catalog(平台级)/ profile(产品级)/ theme graph(主题级)。

## A 层:Slot Catalog(槽位目录)

### 字段

| 字段 | 类型 | 语义 |
| --- | --- | --- |
| `catalogId` / `catalogVersion` | id / semver | 目录标识与版本;槽位增改必须升版本 |
| `slotId` | id | 如 `confirm_light` |
| `tier` | enum | `T0_core` / `T1_extended` / `T2_scenario` |
| `plainLanguageOutcome` | text | 用户结果白话描述(闭眼判断依据) |
| `outcomeClass` | 受控枚举 | 用户结果类别,十值冻结枚举见下节;用于区分属性向量恰好相同的槽位 |
| `attributes` | object | 语义属性向量,见下 |
| `defaultProminence` | enum | `background` / `low` / `medium` / `high` |
| `accessibilityNotes` | text | 辅助功能约束(该槽可能是视障用户唯一反馈通道时禁止 silent,须注明) |

### 语义属性向量 `attributes`(v1.2 修订)

枚举维度:

| 维度 | 枚举值 | 语义 |
| --- | --- | --- |
| `directionAxis` | 引用**方向轴注册表**(见下) | 方向所在的轴 |
| `directionPolarity` | `positive` / `negative` / `not_applicable` | 轴上的极性(各轴的极性语义在注册表逐轴定义);axis=none 时必须 not_applicable |
| `finality` | `ongoing` / `settled` / `suspended` / `terminated` | 未结束/落定/悬置未解决/被终止 |
| `reversibility` | `reversible` / `irreversible` / `not_applicable` | 是否可撤销 |
| `valence` | `positive` / `neutral` / `negative` | 结果情绪极性 |
| `playbackLifecycle` | `one_shot` / `loop_with_lifecycle` | 播放生命周期;loop 必须绑定 start/update/release/stop 生命周期合同,可由合同验证 |

有序维度:

| 维度 | 等级 | 语义 |
| --- | --- | --- |
| `weight` | `w1_feather` < `w2_light` < `w3_committed` < `w4_heavy` | 交互分量 |
| `urgency` | `u0_ambient` < `u1_informative` < `u2_attention` < `u3_immediate` | 紧迫度 |

**方向轴注册表 `directionAxisRegistry`(可版本化受控清单,v1 初版)**:

| 轴 | positive 语义 | negative 语义 | 典型镜像族 |
| --- | --- | --- | --- |
| `proximity` | 到达/抵达 | 离开/远去 | message_sent/received |
| `aperture` | 开启/展开 | 关闭/收合 | session_start/end |
| `activation` | 置于开启态 | 置于关闭态 | toggle_on/off |
| `selection` | 获得选中 | 失去选中 | select/deselect |
| `engagement` | 拾起/接合 | 放下/脱离 | drag_pickup/drop |
| `connectivity` | 接入 | 断开 | connect/disconnect、lock/unlock |
| `transfer` | 移入/纳入 | 移出/清除 | delete_commit(negative) |
| `none` | — | — | 无方向槽位 |

注册表随 catalogVersion 版本化;新增轴走受控流程,不即兴扩充。

**产品使用约束字段(不属于语义向量,v1.2 移出)**:

| 字段 | 枚举值 | 语义 |
| --- | --- | --- |
| `triggerFrequency` | `rare` / `occasional` / `frequent` | 触发频率。这是产品使用约束,不是单条音频能表达的可听语义——**禁止**出现在 semanticOperations 与 audibleCueBindings 中;它约束时长/响度/重复舒适度门禁与人审的重复适用性判断 |

### outcomeClass 受控枚举(v1.3 冻结)

`acceptance`(被接受)/ `commitment`(承诺执行)/ `state_flip`(状态翻转)/ `information`(告知)/ `caution`(劝告警示)/ `refusal`(系统拒绝)/ `cessation`(用户主动终止)/ `completion`(任务了结)/ `presence_change`(出现/离开/接入/断开)/ `summons`(持续召唤)。扩充走 catalog 升版本流程。

### 目录 v1 内容:28 槽属性冻结表(v1.3,批准即冻结;主题不得改写,Schema 实施阶段不得增删改)

列:outcomeClass | directionAxis/Polarity | finality | reversibility | valence | playback | weight | urgency ‖ triggerFrequency | defaultProminence | 备注(生命周期/辅助功能)

**T0 核心层:**

| 槽位 | oc | axis/pol | fin | rev | val | pb | w | u | trig | prom | 备注 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `confirm_light` | acceptance | none/n-a | settled | n/a | positive | one_shot | w2 | u1 | frequent | low | 旗舰核心五槽,禁 silent;可为视障用户"操作被接受"主反馈 |
| `action_commit` | commitment | none/n-a | settled | reversible | neutral | one_shot | w3 | u1 | occasional | low | — |
| `toggle_on` | state_flip | activation/positive | settled | reversible | neutral | one_shot | w2 | u1 | frequent | low | 与 toggle_off 成对设计验收 |
| `toggle_off` | state_flip | activation/negative | settled | reversible | neutral | one_shot | w2 | u1 | frequent | low | 同上 |
| `notify` | information | none/n-a | settled | n/a | neutral | one_shot | w2 | u1 | occasional | medium | 旗舰核心五槽 |
| `warning` | caution | none/n-a | suspended | n/a | negative | one_shot | w3 | u2 | occasional | medium | 旗舰核心五槽;必须保留未解决感 |
| `error_blocked` | refusal | none/n-a | terminated | n/a | negative | one_shot | w3 | u2 | occasional | medium | 旗舰核心五槽;必须有已阻止边界;可为视障用户唯一即时拒绝反馈 |
| `complete` | completion | none/n-a | settled | n/a | positive | one_shot | w3 | u1 | occasional | medium | 旗舰核心五槽;可条件性 reuse confirm_light |

**T1 扩展层:**

| 槽位 | oc | axis/pol | fin | rev | val | pb | w | u | trig | prom | 备注 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `select` | state_flip | selection/positive | settled | reversible | neutral | one_shot | w1 | u0 | frequent | background | 高频,重复舒适优先 |
| `deselect` | state_flip | selection/negative | settled | reversible | neutral | one_shot | w1 | u0 | frequent | background | 与 select 成对 |
| `drag_pickup` | state_flip | engagement/positive | ongoing | reversible | neutral | one_shot | w2 | u0 | occasional | low | finality=ongoing:拖动仍在继续 |
| `drag_drop` | commitment | engagement/negative | settled | reversible | neutral | one_shot | w3 | u1 | occasional | low | = item_docked 锚点归槽 |
| `dismiss` | presence_change | transfer/negative | settled | reversible | neutral | one_shot | w1 | u0 | frequent | background | 方向性滑出,无 closure 重量 |
| `delete_commit` | commitment | transfer/negative | settled | **irreversible** | negative | one_shot | w4 | u1 | occasional | medium | **典型图中为独立 root**(v1.3,见 C 层) |
| `cancel_abort` | cessation | none/n-a | terminated | n/a | neutral | one_shot | w2 | u1 | occasional | low | 中性停止,无惩罚感 |
| `notify_priority` | information | none/n-a | suspended | n/a | neutral | one_shot | w3 | u2 | occasional | medium | 与 warning 区别:valence neutral、oc information |
| `message_sent` | presence_change | proximity/negative | settled | n/a | neutral | one_shot | w2 | u1 | frequent | low | 离开感 |
| `message_received` | presence_change | proximity/positive | settled | n/a | neutral | one_shot | w2 | u1 | frequent | low | 抵达感;与 notify 的区别由 oc+axis 承载 |
| `connect` | presence_change | connectivity/positive | settled | n/a | positive | one_shot | w2 | u1 | occasional | low | — |
| `disconnect` | presence_change | connectivity/negative | settled | n/a | neutral | one_shot | w2 | u1 | occasional | low | 断开常为主动操作,valence 中性 |

**T2 场景层:**

| 槽位 | oc | axis/pol | fin | rev | val | pb | w | u | trig | prom | 备注 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `lock` | state_flip | connectivity/positive | settled | reversible | neutral | one_shot | w3 | u1 | occasional | low | 与 unlock 成对;valence 均中性以保 mirror 合法 |
| `unlock` | state_flip | connectivity/negative | settled | reversible | neutral | one_shot | w3 | u1 | occasional | low | 同上 |
| `session_start` | presence_change | aperture/positive | settled | n/a | positive | one_shot | w3 | u1 | rare | medium | 全主题最有署名感槽位 |
| `session_end` | presence_change | aperture/negative | settled | n/a | neutral | one_shot | w3 | u1 | rare | medium | 镜像收束(valence 差由 compound 承载,非 mirror) |
| `attention_loop` | summons | none/n-a | suspended | n/a | neutral | **loop_with_lifecycle** | w3 | u3 | rare | high | 唯一循环槽;必须绑定 start/update/release/stop 生命周期合同 |
| `capture` | commitment | none/n-a | settled | n/a | neutral | one_shot | w2 | u1 | occasional | low | 拟物惯例强(快门),允许引用现实原型 |
| `progress_milestone` | information | none/n-a | ongoing | n/a | neutral | one_shot | w1 | u0 | occasional | background | 默认 silent |
| `low_resource` | caution | none/n-a | suspended | n/a | negative | one_shot | w2 | u1 | occasional | low | 低紧迫可延迟(与 warning 区别在 w/u) |

冻结规则:本表批准后即为语义事实;任何修改(含 Schema 实施期间发现的问题)必须回到本文件升版本并重新经用户批准,Codex 不得在实施阶段自行决定或补充。

### 硬约束

- A1:槽位属性向量与 outcomeClass 是**语义事实**,主题不得改写;主题只决定如何发声;
- A2:新增槽位必须证明"该用户结果无法由现有槽位表达",并升 catalogVersion;
- A3(v1.1 修订):两槽属性向量相同**允许**,但必须 outcomeClass 不同,或附书面区别理由;既同向量又同 outcomeClass 且无区别理由的槽位应合并;
- A4:`playbackLifecycle=loop_with_lifecycle` 的槽必须携带生命周期合同引用。

## B 层:Required Profile(产品需求档案)

字段与 v1 不变:`profileId`、`catalogVersion`、`requiredSlots[]`、`minimumAudibleSlots[]`、`slotClosurePolicy`(native/reuse/silent/unsupported)、`reuseTargets`、`closureJustifications`、`completenessRule`。

旗舰通用主题最小可听核心(`flagship_general_system_v1`)不变:五槽(confirm_light/notify/warning/error_blocked/complete)不得 silent/unsupported;complete 可条件性精确 reuse confirm_light;notify/warning/error_blocked 不得三者复用同一 cell;warning 保留未解决感、error 有已阻止边界;最低为五个非静音槽、至少四个可感知语义角色。仅约束旗舰通用 profile。

硬约束不变:B1 requiredSlots 外不参与完整性判定;B2 reuse 只由语义等价决定、禁止预算驱动;B3 profile 变更需用户批准。

## C 层:Theme Derivation Graph(主题推导图)

### 顶层字段

与 v1 不变:`themeId`、`themeSpecSha256`、`catalogVersion`/`profileId`、`nodes[]`、`primaryEdges[]`、`secondaryRelations[]`(仅文档用途)、`reuseClosures[]`、`silentClosures[]`/`unsupportedClosures[]`。

### 节点 `nodes[]`(v1.1 修订)

| 字段 | 类型 | 语义 |
| --- | --- | --- |
| `slotId` | ref | 对应槽位 |
| `nodeKind` | enum | `root` / `derived` |
| `eventScoreId` + `scoreSha256` | id + hash | **每节点独立的 event score 精确身份**(v1 的"derived 与父共享 baseScoreId"作废——共享会破坏乐谱精确身份) |
| `scoreFamilyId` | id | score 家族谱系标识;派生继承关系由此与主推导边表达,不由共享 score 实体表达 |
| `realizationId` | id | 主题实现(材料绑定、engine patch、采样资产引用) |
| `evidenceRefs` | object | **只引用不可变工件哈希**:wav_sha256、机器预检回执 sha、人工评审回执 sha |

**状态权威(v1.1 修订)**:图文件**不存储、不自我声明** status/quality_tier/confidence。节点状态(`planned/machine_eligible/human_reviewed/qualified_A/rejected/retired`)由应用根据 evidenceRefs 指向的不可变回执**权威计算**;图文件写入状态字段即 schema 校验失败。

### 主推导边 `primaryEdges[]`(v1.1 修订)

| 字段 | 类型 | 语义 |
| --- | --- | --- |
| `edgeId` / `fromSlot` / `toSlot` | id / ref | 标识与端点 |
| `primaryRelationKind` | enum(单值) | `mirror` / `ordinal_scale` / `state_transition` / `lifecycle_transition` / `compound` |
| `semanticOperations[]` | list | 逐项声明:`{dimension, fromValue, toValue}`;这是唯一手填的变化声明 |
| —(派生量) | computed | `changedDimensions` 与 `invariantDimensions` 由 semanticOperations 对照 catalog 向量**自动计算**,不手填(v1 双手填字段作废,消除漂移源) |
| `transformId` | id | 确定性推导变换实现引用 |
| `audibleCueBindings` | map | 每个变化维度 → 受控词表提示(见下),主提示必填,受控次级提示至多一个 |
| `machineToleranceContract` | ref | 混合容差合同(见下) |
| `requiredHumanQuestion` | text | 人审必答题 |

**primaryRelationKind 真值表(v1.3 新增,Schema 与门禁按此校验合法操作形状)**:

| kind | 操作数 | 允许作用的维度 | 形状约束 |
| --- | --- | --- | --- |
| `mirror` | 恰好 1 | 仅 `directionPolarity`(positive↔negative) | 父子的 directionAxis 必须相同且非 none;其余全部维度不变;镜像对必须成对设计验收 |
| `ordinal_scale` | 恰好 1 | 仅 `weight` 或 `urgency` 之一 | 只允许**相邻等级**(±1 级);跨级变化禁止,应立新根或经用户批准的特例 |
| `state_transition` | 恰好 1 | 仅 `finality`、`reversibility`、`valence` 之一 | 枚举单值变化;from/to 必须与父子槽位冻结表实际值一致 |
| `lifecycle_transition` | 恰好 1 | 仅 `playbackLifecycle` | one_shot↔loop_with_lifecycle;目标为 loop 时边必须绑定 start/update/release/stop 生命周期合同引用 |
| `compound` | 2–3 | 上述各 kind 允许维度的组合 | 每项操作单独看必须符合上面某一 kind 的形状;若全部操作可归入同一单一 kind,禁止用 compound(应拆用该 kind);仍受 C9 ≤3 项约束 |

**directionAxis 与 directionPolarity 计数规则(v1.3 新增)**:二者是两个独立维度;axis 变更必然连带 polarity 变更,**计为两项操作,禁止合并申报**。且 axis 变更不属于任何单一 kind 的合法形状——含 axis 变更的关系不能成为推导边,该槽位应立为独立 root。

**违例即拒绝示例**:mirror + valence 变化 = 2 项操作,不是 mirror(mirror 恰好 1 项),必须申报为 compound 且逐项合法,否则 Schema 拒绝。

### audibleCueBindings 受控词表(开放项 2 定案)

独立于动作词库:动作词描述"发生了什么",可听提示描述"人耳通过什么听出来"。初版词表:

- `pitch_contour_up` / `pitch_contour_down`
- `spatial_approach` / `spatial_recede`
- `closure_settled` / `closure_suspended` / `closure_terminated`
- `transient_weight_increase` / `transient_weight_decrease`
- `body_resonance_increase` / `body_resonance_decrease`
- `repetition_single` / `repetition_periodic` / `repetition_loop_lifecycle`

规则:每个语义维度一个主提示 + 至多一个受控次级提示;自由文本仅作非权威设计说明,**不参与门禁**;词表扩充走受控流程(升词表版本)。

### machineToleranceContract 混合容差(开放项 1 定案)

- 按指标类型声明:时间、响度 dB、峰值位置 → **绝对差值**;能量比例、频带占比 → **相对差值 + 近零保护**(分母低于保护阈时改用绝对差);
- 关键指标可同时声明绝对阈与相对阈,须同时满足;
- 比较基准**双重**:父节点 + 家族根节点(scoreFamilyId 的 root),防多级推导逐步漂移;
- 合同必须绑定:指标定义版本、分析参数(窗长/hop/加权)、校准证据 SHA;
- 职责边界:容差只验证"不变维度没有失控",**不能证明变化维度真的可听**——可听性证明只来自人审(requiredHumanQuestion)。

### 硬约束(v1.1 修订版)

- C1:图无环;
- C2:每个 derived 节点恰好一条 primary incoming edge;root 不得有 primary parent;
- C3:semanticOperations 对照 catalog 向量自动计算的差集必须与父子槽位实际向量差**精确一致**(操作声明的 fromValue 必须等于父槽位实际值,toValue 必须等于子槽位实际值),机器静态校验;
- C4:声学检查只作用于自动计算的 invariantDimensions 的混合容差,不要求 timing/pitch/波形数学相等;
- C5:reuse 不得伪装成 derivation:reuseClosures 与 nodes 互斥;
- C6:`playbackLifecycle=loop_with_lifecycle` 节点必须携带 start/update/release/stop 生命周期合同引用;
- C7:secondaryRelations 不参与设计量计算、不触发门禁;
- C8:设计量 = root 节点数 + primaryEdges 数;人审量按里程碑会话制组包,不从设计量直接换算;
- C9(新增):一条边 semanticOperations ≤ 3 项;
- C10(新增):节点状态由应用从 evidenceRefs 权威计算,图文件不得自我声明。

### clean_digital 示例(预估,非承诺)

- root 约 7 个:`complete`(现锚点归槽)、commit 语法、toggle 机构、attention 标记、interrupt 边界、通信手势、**delete_commit**(v1.3 改为独立 root:它与 action_commit 的差含 directionAxis 变更 none→transfer,连带 polarity 共 4 项维度变化,超出 C9 且 axis 变更不属于任何合法 kind 形状——不可推导,独立设计);
- 派生边示例(全部符合真值表):
  - `complete → confirm_light`:ordinal_scale,semanticOperations=[{weight, w3→w2}](相邻级),主提示 transient_weight_decrease;注意二者 outcomeClass 不同(completion/acceptance)但 outcomeClass 不是语义向量维度,不参与操作计数;
  - `toggle_on → toggle_off`:mirror,semanticOperations=[{directionPolarity, positive→negative}],axis 同为 activation,主提示 pitch_contour_down,必答"哪个是开、哪个是关?";
  - `notify → notify_priority`:**compound**,semanticOperations=[{finality, settled→suspended}, {weight, w2→w3}, {urgency, u1→u2}](恰好 3 项,各自符合 state_transition / ordinal_scale 形状,达 C9 上限)。

## 人审预算规则、cosmetic-transform reachability test 归位、门禁数据分层

三节内容与 v1 无变化,以手册(现行版)§4.4/§5 与标准(现行版)§6/§7 为准,此处不再重复。

## 开放项状态

v1 的三个开放项已按 Codex 结论全部定案(容差=混合式;词表=独立受控;多维=compound+semanticOperations),无遗留。schema、Rust/Ajv 校验、状态文件同步与回归测试在用户批准后由 Codex 落地。
