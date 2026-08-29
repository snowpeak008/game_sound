# Plan C0: 身份重塑 → Timbre 1.0 — Identity Rebrand

> 角色: Codex worker 执行, Claude leader 验收。目标: 把项目对外身份从旧 `Music and Sound / music-and-sound-* / 0.0.0` **彻底**换成 `Timbre / timbre-* / com.timbre.desktop / 1.0.0`,并清除源码注释里对旧 phase/P 编号的关联引用。**纯重命名 + 版本 + 注释,不改架构逻辑、不删功能、不挪目录大结构(结构重组留 C1)。**

## 背景
B 阶段(分支 `cleanup/phase-b`,HEAD 已含清理)已把仓库瘦身到 AceStep+SA3+Tauri 骨架。本轮是 1.0 彻底切割的身份层: 让代码不再残留旧 demo 的命名与注释关联。判据: 改完 `cargo check --workspace` + 保留 JS 测试 + npm 校验必须全绿,证明只换身份没改断。

## 命名映射(权威)
| 类别 | 旧 | 新 |
|---|---|---|
| 产品名 | Music and Sound | **Timbre** |
| Rust package | music-and-sound-domain | timbre-domain |
| Rust package | music-and-sound-application | timbre-application |
| Rust package | music-and-sound-infrastructure | timbre-infrastructure |
| Rust package | music-and-sound-ipc | timbre-ipc |
| Rust package | music-and-sound-desktop | timbre-desktop |
| npm package | @music-and-sound/desktop | @timbre/desktop |
| npm package | @music-and-sound/schema | @timbre/schema |
| identifier | com.musicandsound.desktop | com.timbre.desktop |
| 版本 | 0.0.0 | 1.0.0 |
| 窗口标题 | Music and Sound | Timbre |

> crate **目录名**本轮保持不变(仅改 Cargo package name);目录树重组与新增 timbre-mcp 留 C1 随架构落地。Rust `extern crate`/`use` 用的是下划线形式(如 `music_and_sound_domain` → `timbre_domain`),一并改。

## 任务
- **T1 Rust package 改名**: 各 crate `Cargo.toml` 的 `[package] name`;根 `Cargo.toml` workspace 成员/依赖引用;crate 间依赖(application→domain、ipc→application/domain、infrastructure→application/domain、desktop→application/domain/ipc)的 `[dependencies]` 名与源码 `use timbre_*`。`cargo metadata --offline` 通过。
- **T2 Tauri/前端身份**: `apps/desktop/src-tauri/tauri.conf.json`(productName、identifier、version、窗口 title);`apps/desktop/package.json` 与根 `package.json`(name、version→1.0.0);`packages/schema/package.json`;`apps/desktop/index.html` title;前端源码/i18n 里出现的产品名字符串;`src-tauri/Cargo.toml` 依赖名。
- **T3 注释/文档去旧关联**: 扫 `crates/ apps/ schemas/ tools/ workers/` **源码与注释**里对旧 phase(`P0-xxx`/`P4-xxx`/`phase N`)、旧产品名 `Music and Sound` 的引用,清理或中性化(只清注释里的旧编号/旧名关联,不动功能逻辑)。重写根 `README.md`、`AI_README.md`、`AGENTS.md` 为 Timbre 1.0 导读;`CLAUDE.md` 保持工作空间说明但更新项目名。
- **T4 版本统一**: 所有活跃 manifest(Cargo/package/pyproject)版本 → 1.0.0。
- **T5 验证**: `cargo check --workspace --offline` 绿;保留 JS 测试全绿;npm workspace 校验绿;`grep -ri` 确认活跃代码区(`crates apps packages schemas tools workers` + 根 manifest/README)已无 `music-and-sound`/`music_and_sound`/`Music and Sound`/`com.musicandsound`/`@music-and-sound` 残留。
- **T6 收尾**: commit 到 `cleanup/phase-b` 分支(信息如 `rebrand: Music and Sound -> Timbre 1.0`);`update_task_binding` 完成 + `report_to_leader` 附改名文件数、验证结果、grep 残留确认。

## 硬约束
- 只改身份(名/版本/注释),**不改架构、不删功能、不挪目录大结构、不接线**(那是 C1+)。
- **不碰历史/证据区**: `.project-evidence/`、`.claude/`、`licenses/` 里的旧 "Music and Sound"/P 编号是历史证据与法务快照,**保留原样不改**;grep 校验时排除这些目录。
- 不动 AceStep/SA3 缓存与证据、offline-cache、运行时工具链。
- 不联网、不下载。
- 任一验证不绿立即停下报 leader,不硬改。
