#requires -Version 7.2
param(
    [string]$Destination = 'D:\Games\Shanhai',
    [string]$GodotEngine = 'D:\UECodes\godot\Godot_v4.7.2-stable_mono_win64\Godot_v4.7.2-stable_mono_win64_console.exe'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$projectRoot = Split-Path -Parent $PSScriptRoot
$destinationRoot = [IO.Path]::GetFullPath($Destination).TrimEnd('\', '/')
$projectPrefix = $projectRoot.TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
if ($destinationRoot -eq [IO.Path]::GetPathRoot($destinationRoot).TrimEnd('\', '/') -or
    $destinationRoot -eq $projectRoot -or $destinationRoot.StartsWith($projectPrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose a dedicated release directory outside the project.'
}
if (-not (Test-Path -LiteralPath $GodotEngine -PathType Leaf)) {
    throw "Godot executable not found: $GodotEngine"
}

$pckRoot = Join-Path $env:LOCALAPPDATA 'ShanhaiProject/PckBuild/4.7.2'
$keyFile = Join-Path $pckRoot 'pck.dpapi'
$template = Join-Path $pckRoot 'godot/bin/godot.windows.template_release.x86_64.exe'
if (!(Test-Path -LiteralPath $template -PathType Leaf) -or !(Test-Path -LiteralPath $keyFile -PathType Leaf)) {
    throw 'Missing encrypted export template or project key. Run tools/build_pck_template.ps1 first.'
}

function Assert-GameStopped {
    $executable = Join-Path $destinationRoot 'ShanhaiProject.exe'
    $running = Get-CimInstance Win32_Process -Filter "Name='ShanhaiProject.exe'" |
        Where-Object { $_.ExecutablePath -eq $executable }
    if ($running) { throw "Close the game in $destinationRoot, then run this command again." }
}

# Refuse redirected install paths; this script only replaces files in the named directory.
for ($ancestor = [IO.DirectoryInfo]::new($destinationRoot); $null -ne $ancestor; $ancestor = $ancestor.Parent) {
    if ($ancestor.Exists -and ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Release destination must not pass through a junction or symlink: $($ancestor.FullName)"
    }
}
Assert-GameStopped

$runId = (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [guid]::NewGuid().ToString('N').Substring(0, 8)
$runRoot = Join-Path $projectRoot "output/releases/$runId"
$logRoot = Join-Path $runRoot 'logs'
$packageRoot = Join-Path $runRoot 'package'
$backupRoot = Join-Path $runRoot 'previous-release'
$buildRoot = Join-Path ([IO.Path]::GetTempPath()) "shanhai-release-$runId"
New-Item -ItemType Directory -Force -Path $logRoot, $packageRoot | Out-Null

function Invoke-ReleaseCheck([string]$Program, [string[]]$Arguments, [string]$Log, [string]$Marker = '') {
    $logPath = Join-Path $logRoot $Log
    & $Program @Arguments *> $logPath
    $code = $LASTEXITCODE
    $body = [IO.File]::ReadAllText($logPath)
    if ($code -ne 0 -or $body -match '(?m)^(SCRIPT ERROR|ERROR:)' -or
        ($Marker -and -not $body.Contains($Marker))) {
        throw "Release check failed: $Log (exit $code). See $logPath"
    }
    Write-Output "PASS $Log"
}

function Get-InstallPath([string]$RelativeName) {
    $path = [IO.Path]::GetFullPath((Join-Path $destinationRoot $RelativeName))
    $prefix = $destinationRoot + [IO.Path]::DirectorySeparatorChar
    if (-not $path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw "File escapes the release directory: $RelativeName"
    }
    for ($item = $path; $item -ne $destinationRoot; $item = Split-Path -Parent $item) {
        if ((Test-Path -LiteralPath $item) -and
            ((Get-Item -LiteralPath $item -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Release file must not pass through a link: $item"
        }
    }
    return $path
}

$savedEnvironment = @{}
foreach ($name in @('SHANHAI_LOG_DIR', 'SHANHAI_SEED', 'CARGO_TARGET_DIR', 'SHANHAI_ADVISOR_SHA256', 'SHANHAI_ADVISOR', 'SHANHAI_PACKED_CATALOG_SHA256', 'GODOT_SCRIPT_ENCRYPTION_KEY')) {
    $savedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}
Push-Location $projectRoot
try {
    Remove-Item Env:GODOT_SCRIPT_ENCRYPTION_KEY, Env:SHANHAI_PACKED_CATALOG_SHA256 -ErrorAction SilentlyContinue
    $env:SHANHAI_LOG_DIR = Join-Path $logRoot 'diagnostics'
    $env:SHANHAI_SEED = '42'
    # Build into this fresh copy even when the caller uses a shared Cargo target.
    $env:CARGO_TARGET_DIR = Join-Path $buildRoot 'rust/target'
    Invoke-ReleaseCheck 'python' @('tools/prepare_isolated.py', $buildRoot) 'copy.log'
    Set-Location -LiteralPath $buildRoot
    Invoke-ReleaseCheck $GodotEngine @('--version') 'engine-version.log' '4.7.2'
    # Build the single-file companion once. Godot's export plugin inherits this pin too.
    $advisorStage = Join-Path $runRoot 'advisor'
    Invoke-ReleaseCheck 'dotnet' @('publish', 'tools/Shanhai.Advisor', '-c', 'Release', '-r', 'win-x64',
        '--self-contained', 'true', '-p:PublishSingleFile=true', '-p:IncludeNativeLibrariesForSelfExtract=true',
        '-p:EnableCompressionInSingleFile=true', '-p:DebugType=None', '-o', $advisorStage, '--nologo') 'advisor-build.log'
    $assistant = Join-Path $packageRoot '出牌助手.exe'
    Copy-Item -LiteralPath (Join-Path $advisorStage 'Shanhai.Advisor.exe') -Destination $assistant
    $check = Start-Process -FilePath $assistant -WindowStyle Hidden -ArgumentList '--self-test' -PassThru -Wait
    if ($check.ExitCode) { throw 'Advisor self-test failed' }
    $env:SHANHAI_ADVISOR_SHA256 = (Get-FileHash -LiteralPath $assistant -Algorithm SHA256).Hash
    $env:SHANHAI_ADVISOR = '1'
    Invoke-ReleaseCheck 'cargo' @('test', '--offline', '--locked', '--manifest-path', 'rust/Cargo.toml') 'rust-tests.log' 'test result: ok'
    Invoke-ReleaseCheck 'cargo' @('build', '--offline', '--locked', '--manifest-path', 'rust/Cargo.toml') 'editor-build.log'
    $env:SHANHAI_PACKED_CATALOG_SHA256 = (Get-FileHash -LiteralPath 'content/opening.json').Hash
    Invoke-ReleaseCheck 'cargo' @('build', '--offline', '--locked', '--manifest-path', 'rust/Cargo.toml', '--release') 'release-build.log'
    # Batch builds use the checked-in Wwise data. Keep the editor browser's
    # periodic icon refresh out of the dummy renderer during import/export.
    Invoke-ReleaseCheck $GodotEngine @('--headless', '--editor', '--path', '.', '--import', '--fixed-fps', '1000000') 'import.log'
    Invoke-ReleaseCheck $GodotEngine @('--headless', '--path', '.', '--script', 'res://tests/brand_splash.gd', '--max-fps', '60', '--quit-after', '720') 'brand-splash.log' 'BRAND_SPLASH_PASS'
    Invoke-ReleaseCheck $GodotEngine @('--headless', '--path', '.', '--script', 'res://tests/production_smoke.gd', '--quit-after', '300') 'production-contract.log' 'PRODUCTION_SMOKE_PASS'
    $packageExe = Join-Path $packageRoot 'ShanhaiProject.exe'
    # Only the isolated project receives a usable release template. Keep editor debug exports unchanged.
    $presetPath = Join-Path $buildRoot 'export_presets.cfg'
    $preset = [IO.File]::ReadAllText($presetPath)
    foreach ($pair in @{
        'encrypt_pck=false'='encrypt_pck=true'
        'encrypt_directory=false'='encrypt_directory=true'
        'encryption_include_filters=""'='encryption_include_filters="*"'
        'custom_template/release="res://.godot/shanhai-encrypted-release.exe"'=('custom_template/release="' + $template.Replace('\','/') + '"')
    }.GetEnumerator()) {
        if (!$preset.Contains($pair.Key)) { throw "Unexpected release preset: $($pair.Key)" }
        $preset = $preset.Replace($pair.Key, $pair.Value)
    }
    [IO.File]::WriteAllText($presetPath, $preset)
    $key = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($keyFile), $null, 'CurrentUser')
    try {
        if ($key.Length -ne 32) { throw 'Invalid project key length' }
        $env:GODOT_SCRIPT_ENCRYPTION_KEY = [Convert]::ToHexString($key).ToLowerInvariant()
        try {
            Invoke-ReleaseCheck $GodotEngine @('--headless', '--path', '.', '--fixed-fps', '1000000', '--export-release', 'shanhai-project', $packageExe) 'export.log' 'SHANHAI_EXPORT_RUST release'
        } finally { Remove-Item Env:GODOT_SCRIPT_ENCRYPTION_KEY -ErrorAction SilentlyContinue }
        & ./tools/verify_pck.ps1 -Game $packageExe -BuildKey $key
    } finally { [Array]::Clear($key, 0, $key.Length) }
    if (-not (Test-Path -LiteralPath $packageExe -PathType Leaf) -or
        -not (Test-Path -LiteralPath (Join-Path $packageRoot 'shanhai_project.dll') -PathType Leaf)) {
        throw 'Export is missing the executable or the Rust extension.'
    }
    $builtDll = Join-Path $env:CARGO_TARGET_DIR 'release/shanhai_project.dll'
    $exportedDll = Join-Path $packageRoot 'shanhai_project.dll'
    if ((Get-FileHash -LiteralPath $builtDll).Hash -ne (Get-FileHash -LiteralPath $exportedDll).Hash) {
        throw 'Exported Rust extension differs from the current Release build.'
    }

    $smokeLog = Join-Path $logRoot 'exported-startup.log'
    $env:SHANHAI_LOG_DIR = Join-Path $logRoot 'exported-diagnostics'
    $smoke = Start-Process -FilePath $packageExe -WorkingDirectory $packageRoot -WindowStyle Hidden -PassThru `
        -ArgumentList @('--headless', '--quit-after', '480', '--max-fps', '60', '--log-file', "`"$smokeLog`"")
    if (-not $smoke.WaitForExit(30000)) {
        $smoke.Kill()
        $smoke.WaitForExit()
        throw "Exported game did not exit in 30 seconds. See $smokeLog"
    }
    $body = [IO.File]::ReadAllText($smokeLog)
    if ($smoke.ExitCode -ne 0 -or $body -match '(?m)^(SCRIPT ERROR|ERROR:)' -or
        -not $body.Contains('SHANHAI_DEMO_READY') -or -not $body.Contains('SHANHAI_WWISE_READY music=Play_Tanggu effects=true')) {
        throw "Exported game failed its startup check. See $smokeLog"
    }
    $manifest = Get-Content -LiteralPath 'images/creatures/duel/manifest.json' -Raw | ConvertFrom-Json
    foreach ($actor in @('zheng_young', 'jinwu_final')) {
        $idle = $manifest.creatures.$actor.idle
        $rows = [Math]::Ceiling($idle.frames / $idle.columns)
        $marker = "SHANHAI_ACTOR scene=res://scenes/creatures/$actor.tscn texture=$($idle.path) grid=$($idle.columns)x$rows"
        if (-not $body.Contains($marker)) { throw "Wrong exported actor or idle atlas: $actor. See $smokeLog" }
    }
    $sessions = @(Get-ChildItem -LiteralPath $env:SHANHAI_LOG_DIR -Filter session.json -File -Recurse)
    if ($sessions.Count -ne 1) { throw 'Expected one exported-game diagnostic session.' }
    $session = Get-Content -LiteralPath $sessions[0].FullName -Raw | ConvertFrom-Json
    if ($session.status -ne 'closed' -or $session.metadata.test_harness -ne $false) {
        throw 'Exported game did not close cleanly or contains test controls.'
    }
    Write-Output 'PASS exported-startup (production build)'

    $env:SHANHAI_LOG_DIR = Join-Path $logRoot 'advisor-diagnostics'
    & ./tools/test_advisor_access.ps1 -Game $packageExe -Advisor $assistant
    if ((Get-FileHash -LiteralPath $assistant).Hash -ne $env:SHANHAI_ADVISOR_SHA256) { throw 'Advisor changed after build' }
    $artifacts = @('ShanhaiProject.exe', 'shanhai_project.dll', 'libwwise.windows.template_release.release.dll', '出牌助手.exe')
    $hashes = [ordered]@{}
    foreach ($file in $artifacts) { $hashes[$file] = (Get-FileHash -LiteralPath (Join-Path $packageRoot $file) -Algorithm SHA256).Hash }
    $hashes | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $packageRoot 'SHA256.json') -Encoding utf8
    $files = @(Get-ChildItem -LiteralPath $packageRoot -File -Recurse)
    $names = @($files | ForEach-Object { $_.FullName.Substring($packageRoot.Length + 1) })
    if ($names.Count -eq 0) { throw 'Export produced no files.' }
    # Godot can prefer an old sidecar pack over a newly embedded one.
    $obsoletePack = 'ShanhaiProject.pck'
    $managed = @($names + $obsoletePack | Sort-Object -Unique)
    Assert-GameStopped
    New-Item -ItemType Directory -Force -Path $destinationRoot, $backupRoot | Out-Null
    $existing = @{}
    foreach ($name in $managed) {
        $installed = Get-InstallPath $name
        if (Test-Path -LiteralPath $installed) {
            if (-not (Test-Path -LiteralPath $installed -PathType Leaf)) { throw "Expected a file: $installed" }
            # Check locks before touching any installed release files.
            $handle = [IO.File]::Open($installed, 'Open', 'ReadWrite', 'None')
            $handle.Dispose()
            $backup = Join-Path $backupRoot $name
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $backup) | Out-Null
            Copy-Item -LiteralPath $installed -Destination $backup
            $existing[$name] = $backup
        }
    }
    $touched = [Collections.Generic.List[string]]::new()
    try {
        foreach ($name in $names) {
            $installed = Get-InstallPath $name
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $installed) | Out-Null
            $touched.Add($name)
            Copy-Item -LiteralPath (Join-Path $packageRoot $name) -Destination $installed -Force
            if ((Get-FileHash -LiteralPath $installed).Hash -ne (Get-FileHash -LiteralPath (Join-Path $packageRoot $name)).Hash) {
                throw "Installed file differs from export: $name"
            }
        }
        if ($obsoletePack -notin $names -and $existing.ContainsKey($obsoletePack)) {
            $touched.Add($obsoletePack)
            Remove-Item -LiteralPath (Get-InstallPath $obsoletePack)
        }
    } catch {
        foreach ($name in $touched) {
            $installed = Get-InstallPath $name
            if ($existing.ContainsKey($name)) {
                Copy-Item -LiteralPath $existing[$name] -Destination $installed -Force
            } elseif (Test-Path -LiteralPath $installed -PathType Leaf) {
                Remove-Item -LiteralPath $installed
            }
        }
        throw
    }
    Write-Output "RELEASE_PUBLISH_PASS executable=$(Join-Path $destinationRoot 'ShanhaiProject.exe')"
    Write-Output "Logs and previous release: $runRoot"
    Write-Output "Isolated build: $buildRoot"
} finally {
    Pop-Location
    foreach ($name in $savedEnvironment.Keys) {
        if ($null -eq $savedEnvironment[$name]) {
            Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
        } else {
            [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name], 'Process')
        }
    }
}
