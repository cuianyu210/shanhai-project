# 山海 Project · 出牌助手

这是独立的 Windows WinForms 工具。教学跟随当前步骤，正式决斗显示推荐牌、手牌位置、连招余时与顺序。游戏在助手已连接时用战斗副本推演，比较单牌、可完成的连招、选牌和结束回合，每条路线用同一批 32 个独立种子。未知牌序先排序再重洗；后续采用简化策略，胜率仅为估算。未提供推演时使用本地短线估分。

交付时先运行 `./tools/publish_release.ps1`，再用 PowerShell 7 运行 `./tools/package_delivery.ps1`。后者将自包含的 `出牌助手.exe`、说明与玩法文档放进游戏目录并生成 ZIP。助手可放在其他目录，运行它只会打开助手窗口。游戏和助手可按任意顺序启动，游戏中途也可以随时关掉助手再打开。

在项目根目录运行：

```powershell
./tools/Shanhai.Advisor/start.ps1
```

开发脚本需要 .NET 10 SDK，只编译和打开助手。游戏单独按[项目首页](../../README.md)运行。关闭游戏后助手会清空信息并等待下一局。

新版 Windows 游戏普通启动即可接入。只有助手连接时才发送战况并推演；设置 `SHANHAI_ADVISOR=0` 可禁用。每次只连接一个游戏进程和一个助手窗口。

接口使用当前用户的本机命名管道，只发送版本化 JSON。游戏不接收指令，助手不读取牌库顺序或随机种子，不接管输入。单独从 Godot 导出不会包含助手。

后台验证：

```powershell
dotnet build tools/Shanhai.Advisor
dotnet tools/Shanhai.Advisor/bin/Debug/net10.0-windows/Shanhai.Advisor.dll --self-test
```
