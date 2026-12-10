# 山海 · 汤谷战斗 Demo

Godot + Rust GDExtension。当前内容：狰对金乌、连续操作教学、16种20张卡牌、四套连续技、二阶段临时进化、F1出招表和本地诊断日志。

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
- F1开关出招表，Esc关闭出招表或开关临时音量设置。
- 点击抽牌堆或弃牌堆图标可按网格查看，滚轮/滚动条浏览更多牌；无消耗区入口。查看出招表、牌区或设置不会暂停正式连招计时。

## 文档入口

| 文档 | 内容 |
|---|---|
| [玩法设计](docs/玩法设计.md) | 已确认的当前规则 |
| [Demo实现计划](docs/Demo实现计划.md) | 完整牌表、当前数值、表现与实施范围 |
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
