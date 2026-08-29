# Batch 55 — 系统音效 Skill 可执行预检实施报告

## 结论

本批把此前“读过规则但声音设计能力没有稳定提升”的根因转成了可执行门禁。工作流外壳此前确实被使用，但事件谱、锚点对比、材料因果和架构门禁只存在于文字或 renderer 自报字段，无法在试听前阻断错误。现在 theme-native expansion 必须经过独立 event-score preflight；失败不能生成或提供人工试听页。

本批不生成新音频，也不请求人工验收。

## 已实施

1. 修正 Skill 路由：当前词汇版本固定为 `theme-vocabularies.v2.json`，人工状态固定为 `theme-vocabulary-review-status.v3.json`。
2. 移除“每个 engine 必须先共同事件锚点”的旧冲突规则；共同事件仅为各主题都原生支持时的可选诊断。
3. 新增 `timbre_system_sound_event_score_v1` 严格合同：一至三段有序 causal phase、source kind/role、material motion、state model、energy relation、noise weight、render helper 与 engine-source SHA-256 全部显式冻结。
4. 新增 `preflight_native_expansion.py`：
   - exact-field、token、范围、顺序和 transition closure 校验；
   - accepted-anchor 身份绑定；
   - 五个 causal dimension 的真实差异比较，名称、频率、振幅和 module/graph ID 不计作变化；
   - Python AST render call-graph 审计，所有本地 helper 必须属于某个 phase；
   - AST 实际 noise weight 与 score 申报一致性；
   - 持续 noise causal body、noise material masquerade、continuous mechanics energy break 阻断；
   - PCM24/48 kHz/stereo 解码与 onset topology 诊断。
5. 旧 `render_theme_native_expansion.py` 已在写 manifest/review HTML 前调用预检；任何报告 `passed: false` 都抛错并停止试听包创建。

## Batch 54 真实负向回归

### Clean digital / credential verified

真实 candidate、accepted anchor 和原 engine source 被重新送入预检，结果为：

- `declared_topology_change_not_real`：所谓 source mechanism change 实际不存在；
- `candidate_reuses_anchor_audible_topology`：两段 mark→settle、FM source family 与 independent re-excitation 全部复用。

这对应人工反馈“原声音的音调加强版，并未改变其他内容”。

### Dry tactile / toggle engaged

真实 candidate、accepted anchor 和原 engine source 被重新送入预检，结果为：

- `sustained_primary_causal_body_uses_noise`：158 ms press body 的 AST 实测 noise weight 为 700/1000；
- `filtered_noise_masquerades_as_material`：低通 noise 被声明成 polymer body；
- `mechanical_energy_disconnected`：press 与 detent 没有共享 state model，transition 是 independent re-excitation。

这对应人工反馈“前面一团白噪声，后面突然一声打断”。

冻结报告位于：

- `outputs/sfx-batch55/skill-preflight-regression-v1/clean-digital-report.json`
- `outputs/sfx-batch55/skill-preflight-regression-v1/dry-tactile-report.json`

## 正向与严格性证据

Python 测试另外构造了一条 source-bound、单连续动作、非噪声主体的候选；它相对两段 anchor 在 phase count/topology/source/energy/material motion 上真实变化，预检 `passed: true`。unknown field mutation 则 fail closed。这证明预检既能放行结构真实的候选，也不会把未来字段静默吞掉。

## 验证

- Skill Creator `quick_validate.py`: PASS。
- Python focused unittest: 5/5 PASS；其中真实执行旧 Batch 54 renderer，确认只写 blocked preflight reports，不写 manifest 或 review HTML。
- Batch 55 Node behavior tests: 3/3 PASS。
- Batch 49–55 focused Node regression: 30/30 PASS（其中 Batch 55 3/3）。
- `npm run check:workspace`: PASS（2 个 workspace manifests）。
- 冻结报告 SHA-256：clean digital `40504dc39ee933ad5e2fb1552ed5c5b084d0f2b024dd99bb87a655e0d2cb5091`；dry tactile `d89d0c32ffd2ea86b9aca1e2cef63ce3bd9d4e81bb1aded52ad4630ba1cb5362`。

## 当前产品事实

- Batch 52 的 `clean_digital/data_sync_completed` 和 `dry_tactile/item_docked` accepted anchors 保持不变。
- Batch 54 两条 candidate 仍被拒绝，不因新增机器规则翻案。
- 完整系统声音主题资格仍为 0；本批提升的是“错误设计不会再次轻易进入人工试听”的流程能力，不声称已掌握全部风格，也不声称系统音效已经全部完成。
- 下一次生成前应先写新 event score，并让预检通过；只有此后才值得消耗用户试听。
