#requires -Version 7.0
param([string]$Destination = 'D:\Games\Shanhai')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dest = (Resolve-Path -LiteralPath $Destination).Path
$game = @('ShanhaiProject.exe','shanhai_project.dll','libwwise.windows.template_release.release.dll')
foreach ($file in $game) {
    if (!(Test-Path -LiteralPath (Join-Path $dest $file) -PathType Leaf)) { throw "Missing $file" }
}
$stage = Join-Path $root ('output/delivery/' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
dotnet publish (Join-Path $PSScriptRoot 'Shanhai.Advisor') -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:EnableCompressionInSingleFile=true -p:DebugType=None -o $stage --nologo
if ($LASTEXITCODE) { throw 'Advisor publish failed' }
$assistant = Join-Path $stage '出牌助手.exe'
Rename-Item -LiteralPath (Join-Path $stage 'Shanhai.Advisor.exe') -NewName '出牌助手.exe'
$check = Start-Process -FilePath $assistant -WindowStyle Hidden -ArgumentList '--self-test' -PassThru -Wait
if ($check.ExitCode) { throw 'Advisor self-test failed' }
Copy-Item -LiteralPath (Join-Path $root 'docs/玩法设计.md') -Destination $stage
$appendix = (Get-Content -LiteralPath (Join-Path $root 'docs/Demo实现计划.md') -Raw).Replace('[opening.json](../content/opening.json)','opening.json')
Set-Content -LiteralPath (Join-Path $stage 'Demo实现计划.md') -Value $appendix -Encoding utf8
$design = (Get-Content -LiteralPath (Join-Path $stage '玩法设计.md') -Raw).Replace('(Demo实现计划.md)','(#data)')
$body = (ConvertFrom-Markdown -InputObject $design).Html
$tables = (ConvertFrom-Markdown -InputObject $appendix.Replace('(玩法设计.md)','(#rules)')).Html.Replace('id="section','id="appendix')
@"
<!doctype html><html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>山海 Project · 玩法设计与战斗数值</title>
<style>body{margin:auto;max-width:920px;padding:28px 5%;background:#f9f7f0;color:#222f2c;font:16px/1.85 'Microsoft YaHei',sans-serif}nav{border-bottom:2px solid #276357;padding-bottom:18px}a{color:#246456}h1,h2{font-family:STSong,SimSun,serif;color:#174d43}h2{margin-top:2em}h3{color:#843c31}table{width:100%;border-collapse:collapse;background:#fff;font-size:15px}th,td{padding:8px 12px;border:1px solid #d0dbd6}th{background:#205e53;color:white}tr:nth-child(even){background:#eff4ef}section{overflow-x:auto}#data{break-before:page}tr{break-inside:avoid}</style>
<nav>山海 Project　/　汤谷决斗　　 <a href="#rules">玩法设计</a>　　 <a href="#data">战斗数值附表</a></nav>
<section id="rules">$body</section><section id="data">$tables</section></html>
"@ | Set-Content -LiteralPath (Join-Path $stage '玩法设计.html') -Encoding utf8
@'
山海 Project · 序章「汤谷决斗」｜Windows x64

完整解压后，两个程序分别启动，顺序不限：
  ShanhaiProject.exe    启动游戏。
  出牌助手.exe           独立助手，可选。未开游戏时等待，游戏运行后自动接入当前对局。

拖动卡牌出牌，F1 查看出招表，Esc 调节音乐和音效。教学结束后自动进入正式决斗。
助手只给建议，不会自动出牌。可勾选窗口置顶。对局中可以随时关闭和重开助手。
游戏退出后助手会等待，重新打开游戏即可自动连接。一次只开一份游戏。
正式战斗中，助手比较当前出牌、连招、选牌或结束回合。每条路线模拟 32 次，胜率为估算。
遇到新手牌、敌方插招或连招超时，以刷新后的提示为准。

双击「玩法设计.html」可离线查看玩法和战斗数值附表，含结局信息。另附 Markdown 文档。
请保留两个 DLL 与游戏同目录。胜负演出后停在黑屏为本版序章结束，可按 Alt+F4 退出。
'@ | Set-Content -LiteralPath (Join-Path $stage '开始游戏.txt') -Encoding utf8BOM
$extras = @('出牌助手.exe','玩法设计.html','玩法设计.md','Demo实现计划.md','开始游戏.txt')
foreach ($name in $extras) { Copy-Item -LiteralPath (Join-Path $stage $name) -Destination $dest }
$archive = Join-Path (Split-Path -Parent $dest) ('山海Project-汤谷决斗-Windows-x64-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.zip')
$zip = [IO.Compression.ZipFile]::Open($archive, 'Create')
try {
    foreach ($name in $game + $extras) {
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,(Join-Path $dest $name),"山海Project/$name",'Fastest') | Out-Null
    }
} finally { $zip.Dispose() }
Write-Output $archive
