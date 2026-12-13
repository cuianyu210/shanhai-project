#requires -Version 7.0
param([string]$Archive)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root 'addons/Wwise'
$hash = '1A41171693BFFEA033C9EA1F054812CB6CB8A510EF6FABDC623C15BF632AD49C'
$url = 'https://github.com/alessandrofama/wwise-godot-integration/releases/download/wwise_v2026.1.5/wwise-2026.1.5-for-godot.zip'
if (Test-Path -LiteralPath $dest) {
    if (!(Test-Path -LiteralPath "$dest/native/wwise.gdextension")) { throw "Incomplete installation: $dest" }
    Write-Output 'Keeping existing addons/Wwise. Expected integration: 2026.1.5.'
    return
}
if (!$Archive) {
    $Archive = Join-Path ([IO.Path]::GetTempPath()) 'wwise-2026.1.5-for-godot.zip'
    if (!(Test-Path -LiteralPath $Archive)) {
        Invoke-WebRequest -Uri $url -OutFile $Archive
    }
}
if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -ne $hash) {
    throw "Unexpected Wwise archive: $Archive. Check the release and use -Archive with a fresh download."
}
$zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Archive).Path)
try {
    foreach ($entry in $zip.Entries) {
        $name = $entry.FullName
        if (!$entry.Name -or !$name.StartsWith('addons/Wwise/')) { continue }
        if ($name.StartsWith('addons/Wwise/native/lib/') -and !$name.StartsWith('addons/Wwise/native/lib/win64/')) { continue }
        if ($name -match '\.(pdb|lib|exp)$') { continue }
        $target = Join-Path $root $name
        [IO.Directory]::CreateDirectory((Split-Path -Parent $target)) | Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $target, $false)
    }
} finally { $zip.Dispose() }
Write-Output "Installed Wwise 2026.1.5 for Windows x64: $dest"
