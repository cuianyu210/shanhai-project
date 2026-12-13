$ErrorActionPreference = 'Stop'
dotnet build $PSScriptRoot --nologo
if ($LASTEXITCODE) { throw 'Advisor build failed.' }
$app = Join-Path $PSScriptRoot 'bin/Debug/net10.0-windows/Shanhai.Advisor.exe'
Start-Process -FilePath $app -WorkingDirectory $PSScriptRoot
