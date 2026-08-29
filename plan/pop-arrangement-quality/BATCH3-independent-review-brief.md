# Batch 3 路线能力与参考准入：独立验收任务书

> 状态：待Batch 3实现者完成报告并停止写入后派发。  
> 执行者：不同于实现者的Codex 5.6 Terra（max）子 Agent。  
> 性质：只读；不联网、不运行worker/模型/GPU/音频，不修改仓库。  
> 最终必须给出`PASS|FAIL`、P0/P1/P2计数、独立复现、文件/行号、影响和最小修复；任一P0/P1/P2未闭合即FAIL。

## 1. 前置

完整阅读根规则、主计划、model-runtime separation全部计划/repair/review、Batch0/1最终PASS、Batch2任务/实现/独立PASS、Batch3任务书/实现报告与当前完整diff。

用真实production composition和系统temp fixtures独立重放，不只运行实现者测试。不得读取`outputs/double-channel/**`或真实音频。

## 2. Route authority审计

逐一证明Desktop/IPC/MCP facade pre-submit与generation engine pre-spawn调用同一versioned请求级resolver；没有`musicReady`、UI boolean、环境变量、旧generation方法或内存map绕行。

独立矩阵：

- Expert candidate/full/reference none：只有实际ACE single-mix依赖全部通过时ready；
- Expert section/layer、所有guarded、Simple/Advanced guarded：blocked；
- turbo、LM、base、stem、support-layer、reference isolation互不借用；
- LM 1.7B存在不能让guarded/base/stem/section/layer ready；
- support preset存在不能证明六角色；
- unknown route/version/profile/dependency字段fail-closed。

外部IPC/MCP不能注入route ID、ready、dependency fingerprint或trusted limitation。resolved route/version/dependencies必须由本地生成、进入private submission/fingerprint并在load时严格验证。

## 3. 两阶段环境变化攻击

用system temp ModelPack和真实production adapters独立重放：

1. pre-submit ready后、pre-spawn前删除组件；
2. 替换manifest/binding/hash/version/engine role；
3. LM thinking请求移除LM但保留turbo；
4. base/stem请求仅保留turbo；
5. symlink/reparse/path替换；
6. resolver IO错误与恢复；
7. service/store/engine重启。

失败时worker process spawn=0、artifact/candidate SHA/quality pass=0、job稳定typed failed；恢复后durable retry仍是同一logical job，不重复派发。旧ready snapshot不能永久授权。

## 4. ReferenceUsePolicy攻击

冻结顺序必须可观测：shape→ProjectDocument asset→rights→scope review→route隔离→safe path→stream hash。前四步失败时文件open/read计数必须为0。

独立测试：

- none/null正例；none+asset与non-none+null反例；
- missing/duplicate asset、unknown kind、rights ID缺失/冲突/用途不允许；
- timbre_only在当前ACE global reference上blocked；
- vocal_character无consent/anti-clone闭包blocked；
- groove/arrangement/full_acoustic无trusted review blocked；
- 客户端自报rights/hash/review/admitted不能升级；
- absolute/traversal/device/ADS/control/NFC/case/symlink/reparse/special拒绝；
- exact hash/+1、文件替换、pre-submit后篡改；
- reference resolver/store重启与ProjectDocument revision变化；
- raw error不泄露绝对路径、URL/token/命令/音频。

当前production若只允许`none`应视为正确fail-closed，不得为测试fixture启用真实non-none路径。

## 5. Overview、wire与UI

- 单route/单pack IO错误只影响对应状态；SFX和其他route不被整份overview连坐；
- inventory root整体不可读才允许overview级错误；
- `musicReady`仅为粗显示，不能准入route；
- IPC显式camelCase mapper，错误typed字段不解析message；
- MCP capabilities准确区分profile accepted、candidate route与guarded verified；不宣称总控/arranger；
- Desktop前端不访问FS、不计算readiness；loading/error/乱序/unmount fail-closed但表单可编辑；
- Batch2 production旧入口不复活，SFX无回归。

## 6. 资源与安全

- ModelPack扫描沿用既有entry/depth/bytes/version预算；
- reference hash固定chunk/总bytes/deadline/cancel，不能整文件读入内存；
- pre-spawn复验不启动外部工具；
- 并发100个同route assessment确定性，无共享mutable shortcut；
- stable error metadata bounded，不含路径/凭据。

## 7. 规定命令

执行Batch3任务书第11节全部命令，并单列：

- current route矩阵；
- pre-submit与pre-spawn副作用/spawn统计；
- reference失败阶段与file-open计数；
- overview局部错误隔离；
- restart/concurrency统计；
-全部skip/ignored和禁止区域审计。

## 8. PASS门槛

只有P0/P1/P2均为0且以下全部成立才PASS：

1. 所有音乐准入按具体route，粗`musicReady`无绕行；
2. 当前只有真实闭合的Expert ACE full candidate可ready；
3. guarded/section/layer/base/stem/support能力不借用；
4. 排队后环境/资产变化在worker spawn前阻断；
5. 当前所有non-none reference按scope/rights/hash/route fail-closed，ACE不冒充timbre-only；
6. overview/IPC/MCP/Desktop如实、局部错误隔离；
7. 全量离线测试/build/diff通过且禁止区域未动。

PASS不表示arranger、素材、代理质量分析、人工听审或source90已完成。
