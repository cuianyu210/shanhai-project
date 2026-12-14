#requires -Version 7.2
# Build outside res://. Godot generates key-bearing C++ and object files here.
param([ValidateRange(1,64)][int]$Jobs = [Math]::Min(16, [Environment]::ProcessorCount))
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$IsWindows) { throw 'This template targets Windows x86_64.' }
$cache = Join-Path $env:LOCALAPPDATA 'ShanhaiProject/PckBuild/4.7.2'
New-Item -ItemType Directory -Path $cache -Force | Out-Null
Push-Location -LiteralPath $cache
try {
    if (!(Test-Path -LiteralPath 'godot')) {
        git clone --quiet --depth 1 --branch 4.7.2-stable --single-branch https://github.com/godotengine/godot.git godot
        if ($LASTEXITCODE) { throw 'Godot source download failed.' }
    }
    if ((git -C godot rev-parse HEAD) -ne 'ed1daf0bf001b61586d9930840f2f1394092c079') { throw 'Expected upstream 4.7.2-stable.' }
    git -C godot diff --quiet HEAD --
    if ($LASTEXITCODE) { throw 'Unexpected modifications to Godot source.' }
    $py = Join-Path $cache 'venv/Scripts/python.exe'
    if (!(Test-Path -LiteralPath $py)) {
        python -m venv venv
        if ($LASTEXITCODE) { throw 'Python environment creation failed.' }
    }
    & $py -m pip install --disable-pip-version-check SCons==4.11.1
    if ($LASTEXITCODE) { throw 'SCons setup failed.' }
    # Only the MSVC x64 artifact from Godot misc/scripts/install_d3d12_sdk_windows.py is needed.
    if (!(Test-Path -LiteralPath 'mesa.zip')) {
        Invoke-WebRequest 'https://github.com/godotengine/godot-nir-static/releases/download/25.3.1-3/godot-nir-static-x86_64-msvc-release.zip' -OutFile 'mesa.zip'
    }
    if ((Get-FileHash -LiteralPath 'mesa.zip').Hash -ne 'F7796C97657FAB348774906DC938BB46FBFD1E45434244141FC8886E5E4B5530') { throw 'NIR dependency checksum mismatch.' }
    if (!(Test-Path -LiteralPath 'mesa/bin')) { Expand-Archive -LiteralPath 'mesa.zip' -DestinationPath 'mesa' }
    $keyFile = Join-Path $cache 'pck.dpapi'
    $template = Join-Path $cache 'godot/bin/godot.windows.template_release.x86_64.exe'
    if (!(Test-Path -LiteralPath $keyFile)) {
        if (Test-Path -LiteralPath $template) { throw 'Existing template without its key; restore the matching local build cache.' }
        $raw = [Security.Cryptography.RandomNumberGenerator]::GetBytes(32)
        try {
            $protected = [Security.Cryptography.ProtectedData]::Protect($raw, $null, 'CurrentUser')
            $stream = [IO.File]::Open($keyFile, 'CreateNew', 'Write', 'None')
            try { $stream.Write($protected,0,$protected.Length) } finally { $stream.Dispose() }
        } finally { [Array]::Clear($raw,0,$raw.Length) }
    }
    Set-Location -LiteralPath 'godot'
    $old = $env:SCRIPT_AES256_ENCRYPTION_KEY
    $key = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($keyFile),$null,'CurrentUser')
    try {
        if ($key.Length -ne 32) { throw 'Expected a 256-bit project key.' }
        $env:SCRIPT_AES256_ENCRYPTION_KEY = [Convert]::ToHexString($key).ToLowerInvariant()
        & $py -m SCons "-j$Jobs" platform=windows arch=x86_64 target=template_release module_mono_enabled=no d3d12=yes "mesa_libs=$cache/mesa" use_mingw=no accesskit=no angle=no debug_symbols=no
        if ($LASTEXITCODE -or !(Test-Path -LiteralPath $template -PathType Leaf)) { throw 'Godot template build failed.' }
    } finally {
        [Array]::Clear($key,0,$key.Length)
        [Environment]::SetEnvironmentVariable('SCRIPT_AES256_ENCRYPTION_KEY',$old,'Process')
    }
    "PASS encrypted Windows template: $template"
} finally { Pop-Location }
