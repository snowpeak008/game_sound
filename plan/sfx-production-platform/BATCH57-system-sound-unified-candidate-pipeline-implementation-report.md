# Batch 57 — 系统音效统一候选流水线与资产晋级闭环实施报告

## 结论

系统音效新候选不再允许由历史 Python 脚本直接生成试听页。正式入口现为 Rust `SystemInteractionCandidateDevelopmentService`：它解析严格事件谱、调用登记 renderer、独立哈希 renderer 源码、审计阶段实现与 WAV 内容，再以不可伪造的机器批准类型构建试听包。失败候选没有可读取的试听 WAV。

本批没有要求用户试听，也没有授予新 event/style 生产资格。当前新增 renderer 只登记 `clean_digital / verified_state_lock / render_verified_state_lock`，其用途是证明完整软件闭环；未登记事件明确失败，不回退到 Generic DSP。

## 唯一事实源与机器门禁

- `system_interaction_event_score_v1` 继续是候选的结构事实源，并新增 phase `entryBehavior` 语义。
- `VerifiedSystemInteractionCandidateRenderer` 直接消费 score 的阶段时间与状态模型；renderer registry 之外的 function/event fail closed。
- `SystemInteractionCandidatePipeline` 自行计算规范化 score SHA 和实际 renderer source bytes SHA，不信任 renderer 自报哈希。
- PCM24/48 kHz/stereo WAV 由应用重新解码；检查 RIFF、fmt、data、byte rate、block align、奇数 padding、阶段越界、未申报/缺失 onset、阶段内无声音和阶段外偷塞声音。
- renderer phase audit 必须与 score 的 phase id、render function、noise weight 精确一致。
- 只有 `passed=true && reviewPackAllowed=true` 才能转换为 opaque machine-approved candidate；原始 blocked outcome 无公开 WAV 字段。

## 试听与人工结论

- `SystemInteractionCandidateReviewPackV1::build` 只接受 machine-approved 类型，绑定 package/slot/score/WAV/preflight receipt SHA。
- 试听音频只能通过 package SHA + slot id 读取。
- 人工正向结论必须逐项确认 event clarity、causal coherence、comfort、repetition、production usability、theme cohesion，并达到 solid/exceptional + high confidence。
- 人工提交必须重绑 package、slot、score、WAV、preflight receipt；stale/null/enum casing/unknown field 均失败。

## 正式项目资产与重启闭包

- 正向人工结论通过 `SystemInteractionReviewedCandidateAssetService` 写入 managed project storage。
- ProjectAsset 与 `timbre.system-interaction-reviewed-assets` lineage 在同一次 CAS snapshot 中提交。
- lineage 冻结 asset/WAV/score/renderer source/preflight/review pack/human review SHA，并永久保持 `productionReady=false`。
- `ValidatedProjectDocument::new` 在每次加载/重启时重验 lineage 与真实 ProjectAsset 的 asset id、media SHA、字段和值域。
- 只有后续修改 checked-in exact production cell registry 才能授予标准模板生产资格；一次人工通过不会自动扩面。

## IPC 与 Desktop

新增四个严格 IPC 命令：

- `get_system_interaction_candidate_development_overview`；
- `prepare_system_interaction_candidate_review`；
- `get_system_interaction_candidate_review_audio`；
- `submit_system_interaction_candidate_human_review`。

Tauri build manifest、capability、自动权限和 production composition 均已接入。Desktop 当前只展示候选门禁状态与 renderer source fingerprint；未暴露 raw DSP controls，也没有把内部事件谱编辑器伪装成普通用户功能。

## 跨语言合同

新增严格 Ajv 合同：candidate preflight receipt、candidate review pack、positive human review、reviewed candidate asset receipt，以及 ProjectDocument reviewed-assets extension。Rust、IPC camelCase DTO、Desktop TypeScript 与 Ajv 对 production false、hash lineage 和 nullable/unknown/enum 语义保持一致。

## 历史绕过关闭

`render_theme_native_expansion.py` 仍可重放 Batch 54/55 失败诊断，但即使旧 Python preflight 将来通过，也会在 manifest/review HTML 之前停止。Skill 现明确规定 Rust pipeline 是唯一候选 render/preflight authority，Rust review-pack builder 是唯一试听包构造器。

## 验证

最终机器验证全部通过：

- `cargo test --workspace --locked --offline -- --format terse`：387 passed，0 failed，1 个仅在空闲 NVIDIA GPU 上执行的 Stable Audio 3 E2E ignored；
- `cargo check --workspace --locked --offline`、`cargo fmt --all -- --check`、`git diff --check`：PASS；
- `node --test tests/js/sfx-system-interaction-*.test.mjs`：66 passed；
- Batch 55/56/57 与 Batch 41 定向跨语言合同：13 passed；
- ProjectDocument 与音乐编排依赖回归：29 passed；
- `python -m unittest tests.python.test_system_sound_skill_preflight`：5 passed；
- `npm run check:workspace`：PASS；
- Desktop production build：PASS，55 modules transformed；
- checked-in renderer 实际文件 SHA-256 与候选事件谱冻结值一致：`1991f5f352429a25360ea453e8c85ccb03fe55448cc511b8d0654fb8b141ba48`。

最终回归期间发现既有音乐编排 Ajv 测试仍按旧 ProjectDocument schema 依赖集合编译，新增 reviewed-assets `$ref` 无法解析。该入口已补入严格 extension schema，并在 Batch 57 测试中新增真实 ProjectDocument 的 asset/media/lineage/`productionReady=false` 正反例，复跑通过。

## 资格边界

- 新生产单元：0。
- 新完整主题资格：0。
- 用户试听请求：0。
- 机器闭环：已实现并通过最终全量回归与主代理最终审计。
- 人工边界：下一轮只需试听机器批准的新候选；本批不要求再次验证旧失败，也不把一次人工通过自动扩张为整套风格资格。
