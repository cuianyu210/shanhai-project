# 山海Project

《山海Project》是一款以《山海经》为世界观的回合制卡牌对战游戏。玩家指挥异兽，运用各自的卡组与连续技战斗，通过动作、打击反馈和技能特效获得具有即时战斗感觉的体验。

当前为汤谷战斗 Demo，包含狰对金乌、连续操作教学、一、二阶段各 20 张牌和各六套连续技、临时超进化和 F1 出招表。项目使用 Godot + Rust GDExtension 开发，并提供本地诊断日志。

## 运行

在项目根目录执行：

```powershell
cargo build --offline --locked --manifest-path rust/Cargo.toml
& 'D:/UECodes/godot/Godot_v4.7.2-stable_mono_win64/Godot_v4.7.2-stable_mono_win64.exe' --path .
```

首次获取工程若本机缺少Cargo依赖，先执行不带--offline的同一构建命令。Rust最低版本为1.94；api-4-5是GDExtension API基线，实际引擎为用户指定的Godot4.7.2 Mono。

- 敌方单体牌：从手牌拖出目标箭头，指向金乌后松开。
- 己方牌和全体攻击牌：拖到战场中央。
- 右键取消；主动点击「结束回合」，空能量不自动换轮。
- F1开关出招表，Esc 优先关闭出招表或牌堆，也可打开设置分别调节音乐和音效。
- 点击抽牌堆或弃牌堆图标可按网格查看，滚轮/滚动条浏览更多牌；无消耗区入口。查看出招表、牌区或设置不会暂停正式连招计时。

## 打包发布版本

在项目根目录执行：

```powershell
./tools/publish_release.ps1
```

默认发布到 `D:\Games\Shanhai`，启动文件为 `ShanhaiProject.exe`。脚本会在隔离副本中构建 Rust Release、导出 Windows 版本并检查启动，成功后更新发布文件。现有运行日志保留，被替换的旧版文件备份到项目的 `output/releases/`。

需要其他目录时使用 `-Destination '目标目录'`。首次缺少 Cargo 依赖时，先按上面的运行说明获取依赖；Godot 需安装对应的 Windows 导出模板。发布前请关闭目标目录中的游戏。

## 文档入口

| 文档 | 内容 |
|---|---|
| [玩法设计](docs/玩法设计.md) | 已确认的当前规则 |
| [战斗数值附表](docs/Demo实现计划.md) | 两阶段完整牌表、连续技费用和追加效果、金乌招式 |
| [内容接入](docs/内容接入说明.md) | 异兽、阶段和资源配置 |
| [音频制作](docs/音频制作.md) | 音源、循环点、混音与验证 |
| [代码架构](docs/代码架构.md) | 模块职责、数据来源与扩展边界 |
| [测试审计](docs/Demo测试审计.md) | 最近实际验证及尚未完成的验收 |
| [手动测试清单](docs/Demo手动测试清单.md) | 真实鼠标、键盘、音效和体验待测项目 |
| [日志说明](docs/Demo日志说明.md) | 正常试玩日志、汇总和问题报告 |
| [项目维护](docs/项目维护.md) | 目录用途、清理与备份 |
| [历史资料](docs/archive/README.md) | 旧审计、旧清单、早期讨论 |

## 开发与验证

玩法在rust/src，Godot场景和资源在scenes、images、audio、themes、shaders。tests中的GDScript仅用于验证。SVG、PNG、音频、.import和.uid资源描述应随源码保存；参考包不是构建或运行依赖。

```powershell
./tools/verify_demo.ps1
./tools/verify_demo.ps1 -Render
```

验证脚本检查Rust、Godot场景与正式构建；-Render额外生成布局截图，结束时恢复不带test-harness的正式DLL。日志和截图写入output，Git不保存这些生成文件。自动场景检查不代表真人操作或主观体验已经验收。
