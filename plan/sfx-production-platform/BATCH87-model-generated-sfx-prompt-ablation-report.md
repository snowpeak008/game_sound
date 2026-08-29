# Batch 87：模型生成 SFX 提示词消融报告

## 结论

本批只改变提示词文字风格，未改变模型、seed、时长、steps、CFG、negative prompt 或透明后处理。人工揭盲结论是：自然描述与既有结构化因果描述都未达到目标，因此“继续改写一句提示词”不足以修复当前 SA3 Medium 的 UI `select` 和魔法 `charge_release_impact` 失败。

这不等于已经证明模型是唯一根因。严格结论是：提示词措辞不是充分修复变量；当前模型/条件对亚秒 UI 质感和多阶段魔法流程的可靠表达仍未得到证明。结合 Batch 86 同模型三 seed 全部失败，单一坏 seed 也不能解释全部观察。

## 冻结实验

- 模型：`stabilityai/stable-audio-3-medium` post-trained，revision `27b5a21b791b1b033d193a9e1e3ce78493f102f9`。
- model SHA-256：`48d9c65e290e7bcd5194e0633bfc2424a59ee9683f5c2d58762d997b7d8ce0b5`。
- T5 SHA-256：`9b05ea5a4f211d023832f706fb2c0e83e4fc721b6da35ab69ceb0b55eb7800d3`。
- 每个自然描述槽仅一次 attempt；无 retry、无补 seed、无听后选择。
- 共同参数：8 steps、CFG 1.0、空 negative prompt、`general_transparent`。
- 执行 manifest：`outputs/sfx-batch87/prompt-ablation-natural-v1/execution-manifest.json`，raw SHA-256 `4f5589dd9a72ad2320055b8ec57e96a5950ddbe0115f5a8f371d29c532452c14`；2/2 technical complete、0 failed。

### UI `select`

- 自然描述：`TrackType: SFX, A close, dry recording of a small glazed porcelain button being pressed once, with a crisp click followed by a very short, soft ceramic release.`
- prompt SHA-256：`ce8f245c5aff7c67dc096eac40962181ccb5ee3679b199cf8dba0265d879e288`。
- seed：`1236338336`；时长：`0.22 s`。
- 自然描述 final WAV：`7aedc4e2f14dd425167771094b7693aad41478652654cbbf46118027bea09fa1`。
- 结构化控制 final WAV：`944193fedaba1f6aaec468da66502dba3758b204fc98852b881f406e3db49b4c`。

### 魔法 `charge_release_impact`

- 自然描述：`TrackType: SFX, A crystalline magic spell charges with a rising shimmer, releases in one burst, strikes a target once, and fades away.`
- prompt SHA-256：`2848a663adb4cbb392615b4f0b1148857c9dc5571bdacee4241a10314d801a2d`。
- seed：`663869671`；时长：`2.4 s`。
- 自然描述 final WAV：`b203b44cc9969132ff9d05ff0a1cc95ab4d8cf13d126f62b0e2df48cfc3e497d`。
- 结构化控制 final WAV：`7553a28c853d1db0d04e070ddad73491c4301f3e9a0f0d954f1123c27a1e59d8`。

## 匿名试听与人工原话

试听包 source closure raw SHA-256：`ea0e13e9d0ab4380ec4ab5b9e952f2d890e21f89bc2af5ecc5c01b6395c4192a`。页面每条完整播放一次即可提交，之后允许任意手动重听，没有固定连续播放次数。

用户未提交页面的 V3 六维表单，而是在对话中给出完整评价。因此本批保存独立 conversation observation，不代填 event clarity、comfort、quality tier 或 confidence：

> UI选择里面都不太合适，不是合格的选择音效，声音小，质感一般，魔法音效，让我听起来和魔法毫无关系，A音效像是一个进度条一样的，B音效就是蓄力的，都是不完整流程的，只有蓄力阶段，没有释放阶段和命中阶段，

conversation observation：`outputs/sfx-batch87/prompt-ablation-blind-review-v1/control/conversation-human-observation.json`。

揭盲：

| 范围 | A / 第一条 | B / 第二条 | 人工结论 |
|---|---|---|---|
| UI `select` | 自然描述 | 结构化描述 | 两条都不适合作为选择音效；声音小、质感一般 |
| 魔法 `charge_release_impact` | 自然描述 | 结构化描述 | A 像进度条；B 只有蓄力；两条都缺释放与命中，且无魔法关联感 |

## 根因边界与停止规则

1. 自然描述没有把 UI 提升到合格选择音效，也没有让魔法出现完整 `charge -> release -> impact`。提示词写法对结果有影响，但不是充分修复手段。
2. 魔法自然描述把听感推向“进度条”，结构化描述停在“蓄力”；这说明文本条件可以改变表面方向，却没有可靠执行完整相位拓扑。
3. Batch 86 已对同一 post-trained host 的每任务三 seed 做过 Round B，UI 与 magic 全部 0/3。本批同 seed 的 prompt-only 对照再次失败，因此不再通过继续改写提示词或补 seed 推进。
4. 按 listening-gate，错误因果逻辑必须返回模型/适配/事件生成架构；不能靠 EQ、增益或后处理制造释放与命中。UI 的“声音小”也不通过简单放大来冒充质感修复。
5. 本批没有结构化六维 response，不创建训练标签、calibration、preference pair、qualification 或 production 权限。

本分支终态：`do_not_continue_prompt_wording_iteration`。下一条有意义的假设是更换/适配模型并先做 codec ceiling 与领域数据验证，而不是继续对 SA3 Medium post-trained 裸模型做提示词文字游戏。

## 实现与验证

- runner：`tools/sfx/run_model_generated_sfx_prompt_ablation_batch87.py`，SHA-256 `abdfd6aedd0e57ca860fc35b03924c52033e5e4774deccdfb8c4bcdc5eab7831`。
- review builder：`tools/sfx/build_model_generated_sfx_prompt_ablation_review_batch87.py`，SHA-256 `21d9432fcfe35ade13f49b775b1803b96ecdca6356a56296f06fd7cf3b3e3980`。
- review server：`tools/sfx/serve_model_generated_sfx_prompt_ablation_review_batch87.py`，SHA-256 `e9608c73e5955ad13baa53562e0980eee10a47a79dc9c2b0d815d39e5f9f9aeb`。
- focused Python：7 passed。
- `py_compile`：通过。
- HTTP `/health`、首页和四条缓存音频：通过；served bytes SHA 与包内 SHA 全部一致。
- `git diff --check`：通过。
- 8813 在人工结论记录后关闭；未自动生成下一条声音。
