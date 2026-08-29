# Batch 4A Intake Framework 独立审查任务书

> 初始只读，不改文件。审查者不得是实现者。  
> 目标是判断框架是否能安全承接未来素材，而不是批准任何真实素材。

## 必读

- AGENTS/AI_README/current memory；
- `BATCH4A-intake-framework-brief.md`、现有/外部素材两份报告；
- 实现者全部 scoped diff、schema、registry、Python tool、fixtures/tests；
- 现有 ModelPack/path/archive/fuzz 规则与 ProjectDocument rights contract。

## 红线分级

- P0：任意 URL/credential/path/command、archive escape、执行内容、删除越界、未知许可可 promote、真实候选误标 ready；
- P1：hash/license/rights/file closure 可绕过，ZIP bomb/link/collision/LFS pointer 漏检，partial promote，CAS/idempotency/concurrency 丢状态，schema/实现不一致；
- P2：资源上限边界、恢复/诊断/测试覆盖问题，不直接造成严重越界。

每项给真实复现、预期/实际、影响、最小修复。无证据不报假阳性。

## 强制审查

1. registry 是封闭 allowlist；真实候选全部 candidate_only/not_acquired/inspection_only，policy false、pins null、0 ready；blocked license 无启用 URL。
2. 本批没有网络 client、subprocess shell、PowerShell/Expand-Archive、credential/header/output-path/user URL 接口。
3. Python `zipfile` 走同一真实 metadata+stream extraction 路径；测试 adapter 不能绕过安全逻辑。
4. 拒绝 absolute/UNC/device/drive-relative/`..`/ADS/reserved/trailing dot-space/control/NUL、case/NFC collision、duplicate、symlink/hardlink/reparse/special、encrypted/nested archive/script/executable/LFS pointer。
5. entry/depth/path/file/compressed/unpacked/ratio limits 在边界和 forged metadata/实际 streamed bytes 上 fail-closed；不只相信 central-directory 声明。
6. 不用 `extractall`；逐文件写入新 staging，父目录 lstat/reparse 复查，目标 `xb`/no overwrite，CRC/hash 错误不 promote。
7. SFZ include/default_path/sample/macro parser 有 include count/depth/cycle，所有引用在 root、regular、存在；unknown dynamic macro/opcode blocked。静态 range/RR 事实不被标成角色/听感 ready。
8. license/source/receipt/rights/file manifest/catalog/SBOM/inspection 必须互相 hash/ID 闭合；unknown extra/missing license/hash mismatch/coverage hole 阻止 promote。
9. source hash 未人工/可信锁定时不可 self-pin；第一次下载结果不能自动写 expected hash 后直接批准。
10. staging 目录强唯一且原子创建；target only exact canonical idempotent；different content conflict；cancel/error/recovery只清理带自有 marker+nonce 的目录，不删未知/用户目录。
11. 并发相同 source 50+ 次无共享 temp、互删、双 promote；Windows symlink privilege skip 如实，但 ZIP link-metadata test必须执行。
12. 错误只暴露稳定 code/source/relative entry/guidance，不泄露绝对路径、URL token 或内部 traceback给外部合同。
13. schema strict/unknown field/limits，Python 输出经真实 Ajv2020；canonical JSON/hash跨运行稳定。
14. 绝不改 vendor/map/5 presets/worker/engine/UI/MCP/models/outputs/evidence；无真实素材 acquired/rendered。

## 必跑

按实现实际命令，至少：

```powershell
python -m compileall tools/music/material_intake
python -m unittest discover -s tools/music/material_intake -p "test_*.py"
npm.cmd run check:workspace
npm.cmd test
git diff --check -- schemas/music tools/music/material_intake workers/instrument-render/intake workers/instrument-render/tests tests/js
```

另用临时目录/inline harness独立制造：traversal、Windows device/ADS、case/NFC duplicate、ZIP symlink、nested zip、LFS pointer、ratio/entry/bytes off-by-one、missing sample、include cycle/escape、license tamper、target conflict、marker cleanup、concurrency。临时文件只在系统 temp 中，自有清理。

## 输出

先 findings，再给 P0/P1/P2 与 PASS/FAIL、命令数量、skipped、范围审计。醒目标注：即使框架 PASS，也仍是 0 acquired / 0 ready，下一批真实下载/intake需要固定 pins 与单独验收。
