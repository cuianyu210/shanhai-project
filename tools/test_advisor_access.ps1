param([Parameter(Mandatory)][string]$Game, [string]$Advisor, [string]$Project)
$ErrorActionPreference = 'Stop'
$gameArgs = @('--headless','--max-fps','60','--quit-after','900')
if ($Project) { $gameArgs += @('--path', ('"' + $Project + '"')) }
$process = Start-Process -FilePath $Game -ArgumentList $gameArgs -WindowStyle Hidden -PassThru
try {
    # A different current-user server must see EOF before the first byte.
    $server = [IO.Pipes.NamedPipeServerStream]::new('Shanhai.Advisor.v1', 'In', 1, 'Byte', 'Asynchronous,CurrentUserOnly', 65536, 0)
    try {
        if (!$server.WaitForConnectionAsync().Wait(12000)) { throw 'Game did not connect to test pipe' }
        $read = $server.ReadAsync([byte[]]::new(1), 0, 1)
        if (!$read.Wait(2500) -or $read.Result -ne 0) { throw 'Unexpected battle data or missing EOF for unapproved peer' }
    } finally { $server.Dispose() }
    'PASS unapproved peer received zero bytes'
    if ($Advisor) {
        foreach ($round in 1..2) {
            $probe = Start-Process -FilePath $Advisor -ArgumentList '--probe tutorial' -WindowStyle Hidden -PassThru
            try {
                if (!$probe.WaitForExit(8000) -or $probe.ExitCode -ne 0) { throw "Paired advisor failed on connection $round" }
                "PASS paired advisor connection $round"
            } finally { if (!$probe.HasExited) { $probe.Kill() } }
        }
    }
    if (!$process.WaitForExit(22000) -or $process.ExitCode -ne 0) { throw 'Game did not exit cleanly' }
} finally { if (!$process.HasExited) { $process.Kill() } }
