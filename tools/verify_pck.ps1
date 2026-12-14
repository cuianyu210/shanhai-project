#requires -Version 7.2
# Godot 4.7.2: core/io/file_access_pack.h, editor/export/editor_export_platform.cpp.
# Without a build key, only verify the public header of the embedded Windows PCK.
param([Parameter(Mandatory)][string]$Game, [byte[]]$BuildKey)
$ErrorActionPreference='Stop'
$file = [IO.File]::OpenRead($Game)
$r = [IO.BinaryReader]::new($file)
try {
    $file.Position = $file.Length - 12
    $size = $r.ReadInt64()
    $base = $file.Length - 12 - $size
    if ($r.ReadUInt32() -ne 0x43504447 -or $base -le 0 -or $size -lt 152) { throw 'Missing embedded PCK' }
    $file.Position = $base
    if ($r.ReadUInt32() -ne 0x43504447 -or $r.ReadUInt32() -ne 4) { throw 'Expected PCK v4' }
    $version = @($r.ReadUInt32(); $r.ReadUInt32(); $r.ReadUInt32()) -join '.'
    if ($version -ne '4.7.2' -or $r.ReadUInt32() -ne 3) { throw 'Expected Godot 4.7.2 encrypted directory with relative file offsets' }
    $data = $r.ReadInt64()
    $dir = $r.ReadInt64()
    if ($data -lt 104 -or $dir -le $data -or $dir -gt $size-44) { throw 'Invalid PCK offsets' }
    $file.Position = $base + $dir
    $count = $r.ReadInt32()
    $md5 = $r.ReadBytes(16)
    $length = $r.ReadInt64()
    $iv = $r.ReadBytes(16)
    if ($count -lt 1 -or $length -lt 44L*$count -or $length -gt 64MB) { throw 'Invalid PCK directory length' }
    $padded = ($length + 15) -band (-16L)
    $tail = $size - $dir - 44 - $padded
    if ($tail -lt 0 -or $tail -gt 7) { throw 'Unexpected directory padding' }
    if (!$BuildKey) { Write-Output "PASS encrypted PCK header ($count entries)"; return }
    if ($BuildKey.Length -ne 32) { throw 'Expected 256-bit project key' }
    $aes = [Security.Cryptography.Aes]::Create()
    try {
        $aes.Key = $BuildKey
        $index = $aes.DecryptCfb($r.ReadBytes($padded), $iv, [Security.Cryptography.PaddingMode]::None, 128)
    } finally { $aes.Dispose() }
    $stream = [IO.MemoryStream]::new($index,0,$length,$false)
    $entries = [IO.BinaryReader]::new($stream)
    try {
        if (![Linq.Enumerable]::SequenceEqual($md5,[Security.Cryptography.MD5]::HashData($stream))) { throw 'PCK directory checksum mismatch' }
        $stream.Position = 0
        for ($i=0; $i -lt $count; $i++) {
            $n = $entries.ReadUInt32()
            if (!$n -or $n%4 -or $n -gt $length-$stream.Position-36) { throw 'Invalid entry length' }
            $stream.Position += $n
            $offset = $entries.ReadInt64()
            $bytes = $entries.ReadInt64()
            $hash = $entries.ReadBytes(16)
            if ($entries.ReadUInt32() -ne 1) { throw "PCK entry $i is not an encrypted full resource" }
            if ($offset -lt 0 -or $bytes -lt 0 -or $data+$offset+40+$bytes -gt $dir) { throw 'Invalid encrypted resource bounds' }
            $file.Position = $base + $data + $offset
            if (![Linq.Enumerable]::SequenceEqual($hash,$r.ReadBytes(16)) -or $r.ReadInt64() -ne $bytes) { throw "Encrypted entry header mismatch: $i" }
        }
        if ($stream.Position -ne $length) { throw 'Unexpected trailing directory data' }
        Write-Output "PASS Godot $version embedded PCK: directory verified, $count/$count encrypted resources"
    } finally { $entries.Dispose(); [Array]::Clear($index,0,$index.Length) }
} finally { $r.Dispose() }
