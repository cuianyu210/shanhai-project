# 山海 Project · 汤谷决斗

**你可以想很久。但每出一张牌，金乌就离出手更近一步。**

一场取材于《山海经》的回合制卡牌决斗。深山里，你被金乌追至濒死，狰替你挡下了这一击。接下来，轮到你替它出招。

[English](README.en.md) · [当前版构建](#从源码运行) · [早期试玩包](https://github.com/cuianyu210/shanhai-project/releases/tag/v0.0.1-Alpha) · [完整牌表](docs/Demo实现计划.md) · [反馈](https://github.com/cuianyu210/shanhai-project/issues)

![实机演示：狰在金乌插招后使出绝·五尾崩天](docs/media/tanggu.gif)

*上图录自当前源码的教学战斗。公开下载的 [v0.0.1-Alpha](https://github.com/cuianyu210/shanhai-project/releases/download/v0.0.1-Alpha/Shanhai_demo.zip) 是 2026 年 12 月 10 日的早期版本，画面和玩法与当前版有差异。*

## 同样两张牌，你会先出哪张？

狰的一阶段有两张 1 费牌：挥爪打 6，盘尾挡 6。两张牌各自结算，顺序决定额外招式。

| 出牌顺序 | 连续技 | 额外效果 |
|---|---|---|
| 挥爪 → 盘尾 | 回锋护身 | 再加 6 点护盾，金乌虚弱 1 次 |
| 盘尾 → 挥爪 | 回身连袭 | 再打 10 点伤害 |

如果金乌还差 **1 张牌**就扑过来，先挥爪，可能根本等不到盘尾。正式决斗里，连招相邻两张牌要在 **4 秒内**提交，金乌强制出招时计时暂停。你可以等它扑完，再接下一张。

想试动图里的绝招？先用「吐纳」把能量从 3 补到 5，再打 **蓄力 → 挥爪 → 横扫 → 顶撞**。少一张横扫，打出来的就是另一招「裂岳震魄」。

| 一阶段 · 狰 | 临时超进化 · 狰 |
|:---:|:---:|
| [![一阶段手牌和金乌意图](docs/media/zheng-1.jpg)](docs/media/zheng-1.jpg) | [![二阶段金色卡面和新形态](docs/media/zheng-2.jpg)](docs/media/zheng-2.jpg) |

## 第一次玩

当前是 **Windows x64 中文试玩版 · 汤谷**，包括连续教学和一场正式决斗。两阶段各有 20 张牌、6 套连续技。胜负演出后在汤谷地区的村庄旅馆醒来。WASD 移动，向上进门、向下出门，E 交谈，Esc 关闭对话或调整音量。当前只开放村庄。进入汤谷后，按 Esc 选择「保存并退出游戏」，或正常关闭窗口。下次启动自动回到村中，开场换一个地方做事，按 WASD 可立即接管。序章战斗中途不存档。山海 Project 是开发代号。

**在汤谷过一天**：按 B 查看行囊和路线。从客舍向南走到井西的田，站进金色四角框，按 E 翻土、播种、浇水，Q 换种。到客舍左边床前按 E 两次过夜，第二天就能收菘菜。也可以从客舍沿街向东，到河边按 E 抛竿，白线进入青色或金色时再按 E。井东青篷摊收鱼和粮食，E 卖出全部，1 / 2 买种。

从客舍出门，向西北到药庐，往东到民居和河岸。走过集市，沿石井东边的小巷往南到织坊和渔舍。五间房屋都能进入；靠近画卷、织机或渔网，按 E 查看。两条结局都能继续，不用打赢金乌。

[世界观](docs/世界观设定.md) · [汤谷开发计划](docs/第二阶段开发计划.md) · [后续路线](docs/开发路线图.md) · [开发时直达旅馆](docs/代码架构.md#局外世界--汤谷地区2026-12-16)

- 拖向金乌打出单体攻击，拖向战场中央使用己方牌或全体牌。右键取消。
- **F1** 看出招表，**Esc** 关面板或调整音乐和音效。查看牌堆、设置和出招表时，正式连招仍会计时。
- 没有能量也要手动结束回合。金乌会执行当前预告的招式，即使它刚刚出过手。
- 可选的 [出牌助手](tools/Shanhai.Advisor/README.md) 可以中途打开。它会模拟不同走法，显示推荐牌和连招余时，由你决定怎么打。

## 从源码运行

Windows x64，PowerShell 7，Rust 1.94+（MSVC 工具链）和 Godot 4.7.2 Mono。把最后两条命令中的 `godot` 换成你本机的 Godot 控制台程序路径，或将它加入 PATH 并命名为 `godot`。

```powershell
git clone https://github.com/cuianyu210/shanhai-project.git
cd shanhai-project
./tools/install_wwise.ps1
cargo build --locked --manifest-path rust/Cargo.toml
godot --headless --editor --path . --import --fixed-fps 1000000
godot --path .
```

安装脚本从[插件发布页](https://github.com/alessandrofama/wwise-godot-integration/releases/tag/wwise_v2026.1.5)下载并校验 Wwise 2026.1.5，也可用 `-Archive '本地 ZIP 路径'`。仓库自带 Windows SoundBank，游玩无需 Wwise Authoring。只跑 Rust 测试可直接执行 `cargo test --locked --manifest-path rust/Cargo.toml`。

## 翻翻源码

| 想了解什么 | 从这里读起 |
|---|---|
| 金乌插招、连招计时和伤害结算 | [Rust 战斗模型](rust/src/duel.rs) · [玩法设计](docs/玩法设计.md) |
| 给异兽换一副牌 | [内容配置](content/opening.json) · [接入说明](docs/内容接入说明.md) |
| 助手怎样比较出牌顺序 | [对局推演](rust/src/duel/forecast.rs) · [C# 窗口](tools/Shanhai.Advisor) |
| 竹笛战斗曲怎样循环 | [音频制作](docs/音频制作.md) · [Wwise 事件](rust/src/feedback_audio.rs) |
| 构建、验证与发布 | [架构](docs/代码架构.md) · [项目维护](docs/项目维护.md) · [测试记录](docs/Demo测试审计.md) · [手动清单](docs/Demo手动测试清单.md) |

碰到一次意外的翻盘或不合理的结算，欢迎在 [Issues](https://github.com/cuianyu210/shanhai-project/issues) 留下金乌的预告、出牌顺序和实际结果。[本地日志](docs/Demo日志说明.md)可以帮助复现。

喜欢这种把招式藏在出牌顺序里的设计，欢迎给项目点一颗 **Star**。

[GPL-3.0](LICENSE) · [音频素材与来源](docs/音频制作.md) · [历史记录](docs/archive/README.md)
