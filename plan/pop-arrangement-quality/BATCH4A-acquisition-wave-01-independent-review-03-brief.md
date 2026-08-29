# Batch 4A 获取 Wave 01A Repair-02 独立复验任务书 03

> 执行者：原Wave 01A独立reviewer（Codex 5.6 Terra，max）。  
> 性质：只读；不修改仓库、不准入素材。  
> 前置：Repair-02实现与报告完成。

完整重读根规则、原Wave合同、两次独立报告、Repair-01/02及两个amendment、最新实现报告和scoped diff。

必须用独立temp harness而非只信项目测试，复现：

1. 稳定`github.com` final + fake `query_present=true` + 两个不同hash不能通过/幂等；
2. 只有严格`release-assets.githubusercontent.com` signed observation可剥离动态hash，chain/final全部边界闭合；
3. Windows ownership handle从CREATE_NEW贯穿body与delete disposition；在验证后提交前替换不会误删foreign；
4. reader transient/persistent、identity/payload/reparse/special/body-error全部fail-safe；
5. fake logical monotonic不能让cleanup越过真实0.5秒结构上限；device/file identity零值拒绝；
6. 独立20×50压力、六ZIP/proposal/partial/registry/vendor统计和规定全量命令。

最终给`PASS|FAIL`、P0/P1/P2计数、每项真实复现/行号/影响/最小修复。P0/P1/P2全0才PASS；PASS也只代表blocked proposal链可审阅，不代表任何素材ready。

