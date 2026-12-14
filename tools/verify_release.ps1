#requires -Version 7.0
param([string]$Destination = 'D:\Games\Shanhai', [string]$Manifest)
$ErrorActionPreference = 'Stop'
if (!$Manifest) { $Manifest = Join-Path $Destination 'SHA256.json' }
$expected = Get-Content -LiteralPath $Manifest -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
foreach ($name in @('ShanhaiProject.exe','shanhai_project.dll','libwwise.windows.template_release.release.dll','出牌助手.exe')) {
    if ($expected[$name] -isnot [string] -or $expected[$name] -notmatch '^[0-9a-f]{64}$') { throw "Invalid or missing SHA-256 for $name" }
    $actual = (Get-FileHash -LiteralPath (Join-Path $Destination $name) -Algorithm SHA256).Hash
    if ($actual -ne $expected[$name]) { throw "Release hash mismatch for $name" }
}
if (Test-Path -LiteralPath (Join-Path $Destination 'ShanhaiProject.pck')) { throw 'Unexpected sidecar pack beside embedded game' }
& (Join-Path $PSScriptRoot 'verify_pck.ps1') -Game (Join-Path $Destination 'ShanhaiProject.exe')
Write-Output 'PASS release files match SHA-256 manifest'
