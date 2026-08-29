# Batch 40 — 声音表达 authority 与 select 精确晋级实施报告

- 状态：`completed_exact_select_cell_promoted_expression_policy_enforced`；
- 结论：Batch 39 人工通过的候选甲已逐字节进入正式生产，声音表达流程已从口头约定升级为 Rust/Ajv/IPC/Desktop 共同执行的 authority；用户不需要再次试听 select。

## 1. 精确生产闭包

三份音频 SHA-256 完全相同：

- Batch 39 人工试听甲；
- Batch 40 production Run A；
- Batch 40 production Run B。

SHA-256 均为 `81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f`。正式 renderer 为 `select-designed-earcon-dsp-v1`；没有重新近似合成、没有新增候选、没有使用模型/Python renderer/CUDA/外部素材。

Production verification SHA-256：`2328d06dcdba5d1f100ddb475b4ec76b709fccb0d71543fba825b1c901448f53`。

## 2. 声音表达 authority

新增 `system-interaction-sound-expression-authority-v1`，文件 SHA-256 为 `d2e9fbfa3b65b46622c7690ff9b21c70e2bd1ce091ccaf5fa52d4c115158e3fb`。它强制：

- AI 角色固定为 `classification_only`；
- production synthesis 固定为 `qualified_anchor_only`；
- 新映射最多 3 条，禁止同一失败假设继续追加；
- 新映射需要人工审核，机器评分不能提升；
- 精确锚点不能自动外推；
- 未列单元不能获得资格；
- Batch 26 触点/鼓腔路线与 Batch 39 `pressed_release_curve` 保持 retired。

Rust 每次 production admission 都严格解码该 authority。Ajv mutation 覆盖 AI 角色、候选上限、追加权限、外推权限、机器提升、未知字段与伪造 style。

## 3. 公开边界

- `select` 已加入 Rust event enum、request/response schema、IPC DTO 与 Desktop 标准模板；
- 只允许 `select × neutral_clear--balanced`；其他 15 个风格全部 fail closed；
- 自定义文字/AI resolver 只能返回结构化 event/style，命中精确单元才可渲染；
- response 新增 authority SHA-256，调用方可验证当前声音表达政策；
- production cell 从 29 增至 30，公开标准事件从 14 增至 15；cross-style scope SHA-256 更新为 `7032638759346ab0d09d68043cae60a1c14e4d38e9f67e059b5f1f9a1541e43e`。

## 4. 验证

- application：141 passed；
- IPC：15 passed；
- Rust workspace：362 passed，1 个真实 GPU E2E ignored；
- 系统音效 Node/Ajv：9 passed；
- Batch 39–40 Python：4 passed；
- Desktop build：55 modules，PASS；
- `npm run check:workspace`：PASS；
- `cargo check --workspace --locked --offline`：PASS；
- `cargo fmt --all -- --check`、`git diff --check`：PASS。

## 5. 最终边界

select neutral 已完成，不再人工复验。该结果只认证一个精确事件×风格单元，不证明自由声音设计或跨风格能力。未来没有已认证锚点的输入必须阻断或进入一次有界能力开发，不得在正式生成中临时创作。
