# 第五批 · A 方案:SSO 真人 Mixed Chorus + 混响

> B(KBH分声部)已排除,免费无真SATB分声部。回退A:用**已有的 SSO Mixed Chorus(真人采样)**渲合唱铺底 + 加混响,替掉 AceStep 电子合唱。目的=**去电子感**(真人录音非合成)。接受:混声一层、不分声部、音质"真人尚可"。纯 sfizz/CPU,不碰 AceStep/GPU。

## 素材(已在,不用下载)
- `workers/instrument-render/vendor/SSO-Choir/Sonatina Symphonic Orchestra/Chorus - Performance/Mixed Chorus.sfz`
- 许可:CC Sampling Plus 1.0(已在 license-inventory 登记,合唱专用已授权)。
- 渲染器:已有 `workers/instrument-render/sfizz_render.py`。

## 任务
1. **渲 2-3 段合唱铺底 demo**(不同语境,均群奏/铺底,非独唱):
   - 一段**持续和声 pad**(长音元音铺底,如三和弦持续);
   - 一段**缓进和声**(段落式渐入,呼应 swell 语气);
   - (可选)一段和另一乐器(如弦乐群/钢琴)叠层的**合奏语境** demo,体现"当混音层"。
   - 用简单 MIDI 片段喂 sfizz_render 即可。
2. **加混响/空间**(干合唱采样很假,这步是A方案的核心增值)。混响工具**回退链**(本机 sox 和 pedalboard 都没有,按序自适配):
   - 优先:`pip install pedalboard` 后用其 Reverb(离线、质量好);
   - 退一步:用 numpy/scipy 对一个 **hall IR**(找个 CC0/CC-BY 的免费 hall impulse response,或用简单合成 IR)做卷积混响;
   - 再退:sfizz 若支持 reverb opcode 则在 sfz 层加;
   - 都不行:至少输出干声版并在报告里说明混响未加成的原因,别硬卡。
3. **对比留档**:每段同时保留**干声版 + 混响版**,让用户 A/B 听混响增益。
4. 落 `workers/choir-sampled-demos/generated/*.wav` + `manifest.json`(段落→干/湿文件→混响参数→语境说明)。

## 红线
- 只用 SSO 合唱(已授权);不引入新库(除非是混响用的免费CC0/CC-BY IR,需登记来源+许可);不碰 infra/DTO;不 commit;合唱只做群奏铺底不做暴露独唱。

## 停止条件
- sfizz 渲染失败 / 所有混响回退都不可用 → 输出能出的部分 + 报告卡点,不硬卡。

## 报告答清:①渲了几段(干/湿)②混响最终用了哪条回退链、参数③是否比 AceStep 电子版明显"更真人"(你的观察,最终用户耳判)。

## 收尾(workerId 由 leader 发你)
1. `update_task_binding(id=<workerId>, status="completed", progress=100, completionSummary="A方案SSO合唱:N段(干/湿),混响=<方式>")`
2. `report_to_leader(workerId=<workerId>, status="completed", summary="A方案合唱完成,详见PTY")`
3. queued/leader busy → 不重试。
