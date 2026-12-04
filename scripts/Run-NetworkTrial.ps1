param(
    [ValidateSet('Join', 'Host')][string]$Mode = 'Join',
    [switch]$RelayOnly,
    [string]$LanAddress = '',
    [switch]$AuditMetrics,
    [switch]$AuditScriptedGuest,
    [ValidateRange(1,17)][int]$HostMatchMinutes = 17,
    [string]$InvitationFile = '',
    [string]$GameDirectory = $PSScriptRoot,
    [string]$NetworkLabel = 'Not specified; CGNAT unverified',
    [ValidateRange(0, 3600)][int]$DurationSeconds = 0
)

$ErrorActionPreference = 'Stop'
if ($InvitationFile -and $Mode -ne 'Host') { throw 'InvitationFile is only supported in Host mode.' }
if ($LanAddress -and ($InvitationFile -or $RelayOnly)) { throw 'LanAddress cannot be combined with iroh options.' }
if ($AuditScriptedGuest -and $Mode -ne 'Join') { throw 'Scripted actions are for a trial guest only.' }
$game = (Resolve-Path -LiteralPath $GameDirectory).Path
$exe = Join-Path $game 'Anti_VS.exe'
$manifest = Get-Content -Raw -LiteralPath (Join-Path $game 'package-manifest.json') | ConvertFrom-Json
$expected = $manifest.files.'Anti_VS.exe'.sha256
$actual = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
if (!$expected -or $actual -ne $expected) { throw 'EXE does not match package-manifest.json.' }

$invitation = ''
$gameArguments = @('--host-iroh')
if ($LanAddress) {
    $address = [regex]::Match($LanAddress, '^(?<ip>\d{1,3}(?:\.\d{1,3}){3}):(?<port>\d{1,5})$')
    $ip = $null
    if (!$address.Success -or ![Net.IPAddress]::TryParse($address.Groups['ip'].Value, [ref]$ip) -or
        [int]$address.Groups['port'].Value -lt 1 -or [int]$address.Groups['port'].Value -gt 65535) {
        throw 'Use a numeric IPv4 address and port for LanAddress.'
    }
    $gameArguments = @($(if ($Mode -eq 'Host') { '--host' } else { '--connect' }), $LanAddress)
} elseif ($Mode -eq 'Join') {
    $secret = Read-Host 'Paste the iroh invitation (hidden; not recorded)' -AsSecureString
    $credential = New-Object System.Net.NetworkCredential('', $secret)
    $invitation = $credential.Password.Trim()
    $credential = $null
    $secret.Dispose()
    if ($invitation -notmatch '^iroh://[a-zA-Z0-9]+/[a-fA-F0-9]{32}$') {
        throw 'Invalid invitation. Expected the complete iroh://.../... code.'
    }
    $gameArguments = @('--join-iroh', $invitation)
}
if ($RelayOnly) { $gameArguments += '--iroh-relay-only' }
if ($Mode -eq 'Host' -and $HostMatchMinutes -ne 17) {
    $gameArguments += @('--match-minutes', [string]$HostMatchMinutes)
}
if ($InvitationFile) {
    $exportPath = [IO.Path]::GetFullPath($InvitationFile)
    if ($exportPath.Contains('"')) { throw 'InvitationFile cannot contain a quote.' }
    $gameArguments += @('--export-invitation', ('"' + $exportPath + '"'))
}

$trialName = 'network-trial-' + [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss') + '-' + [Guid]::NewGuid().ToString('N').Substring(0, 8)
$trial = Join-Path (Join-Path $game 'network-trials') $trialName
$raw = Join-Path $trial 'local-only'
$report = Join-Path $trial 'report'
New-Item -ItemType Directory -Path $raw, $report -Force | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding($false)
$writer = New-Object System.IO.StreamWriter((Join-Path $report 'game.log'), $false, $utf8)
$metadata = [ordered]@{
    schema_version = 1
    started_utc = [DateTime]::UtcNow.ToString('o')
    finished_utc = $null
    mode = $Mode
    requested_policy = $(if ($LanAddress) { 'lan-ip' } elseif ($RelayOnly) { 'relay-only' } else { 'auto' })
    audit_metrics = [bool]($AuditMetrics -or $AuditScriptedGuest)
    audit_scripted_guest = [bool]$AuditScriptedGuest
    network_label = $NetworkLabel
    cgnat_status = 'unverified'
    exe_sha256 = $actual
    manifest_sha256 = (Get-FileHash -LiteralPath (Join-Path $game 'package-manifest.json')).Hash.ToLowerInvariant()
    os = [Environment]::OSVersion.VersionString
    timestamp_note = 'UTC time when the wrapper reads a complete line; polling interval 250 ms'
    stopped_by_timer = $false
    exit_code = $null
    error = $null
}

function Write-SafeLine([string]$channel, [string]$line) {
    if ($invitation) { $line = $line.Replace($invitation, '[invitation-redacted]') }
    $line = [regex]::Replace($line, 'iroh://[^\s"''<>]+', '[invitation-redacted]')
    $writer.WriteLine(('{0} [{1}] {2}' -f [DateTime]::UtcNow.ToString('o'), $channel, $line))
    $writer.Flush()
}

function Read-Available($state) {
    $state.Pending += $state.Reader.ReadToEnd()
    while (($index = $state.Pending.IndexOf("`n")) -ge 0) {
        Write-SafeLine $state.Channel ($state.Pending.Substring(0, $index).TrimEnd("`r"))
        $state.Pending = $state.Pending.Substring($index + 1)
    }
}

$process = $null
$readers = @()
$failed = $false
try {
    $oldMetrics = $env:ANTI_VS_WAN_METRICS
    $oldProbe = $env:ANTI_VS_WAN_PROBE
    try {
        $env:ANTI_VS_WAN_METRICS = if ($AuditMetrics -or $AuditScriptedGuest) { '1' } else { $null }
        $env:ANTI_VS_WAN_PROBE = if ($AuditScriptedGuest) { '1' } else { $null }
        $process = Start-Process -FilePath $exe -ArgumentList $gameArguments -WorkingDirectory $game -PassThru `
            -RedirectStandardOutput (Join-Path $raw 'stdout.txt') -RedirectStandardError (Join-Path $raw 'stderr.txt')
    } finally {
        $env:ANTI_VS_WAN_METRICS = $oldMetrics
        $env:ANTI_VS_WAN_PROBE = $oldProbe
    }
    # Keep the handle before HasExited/Refresh can discard it (Windows PowerShell 5.1).
    $null = $process.Handle
    foreach ($channel in @('stdout', 'stderr')) {
        $stream = [IO.File]::Open((Join-Path $raw ($channel + '.txt')), 'Open', 'Read', 'ReadWrite')
        $reader = New-Object IO.StreamReader($stream, $utf8, $true)
        $readers += @{ Channel = $channel; Reader = $reader; Pending = '' }
    }
    Write-Host 'Game started. Play for at least 60 seconds after joining, then close the game window.'
    if ($Mode -eq 'Host' -and !$LanAddress) { Write-Host 'F10 in the game copies the invitation. Share it privately with the guest.' }
    $started = [DateTime]::UtcNow
    while (!$process.HasExited) {
        foreach ($state in $readers) { Read-Available $state }
        if ($DurationSeconds -gt 0 -and ([DateTime]::UtcNow - $started).TotalSeconds -ge $DurationSeconds) {
            $metadata.stopped_by_timer = $true
            Stop-Process -Id $process.Id -ErrorAction SilentlyContinue
            break
        }
        Start-Sleep -Milliseconds 250
        $process.Refresh()
    }
    $process.WaitForExit()
    $metadata.exit_code = $process.ExitCode
} catch {
    $failed = $true
    $metadata.error = 'Trial collection failed; see game.log.'
    Write-SafeLine 'collector' $_.Exception.Message
} finally {
    if ($process) {
        if (!$process.HasExited) { Stop-Process -Id $process.Id -ErrorAction SilentlyContinue; $process.WaitForExit() }
        $process.Dispose()
    }
    foreach ($state in $readers) {
        Read-Available $state
        if ($state.Pending) { Write-SafeLine $state.Channel $state.Pending }
        $state.Reader.Dispose()
    }
    $writer.Dispose()
    $invitation = $null
    $gameArguments = $null
    $metadata.finished_utc = [DateTime]::UtcNow.ToString('o')
    [IO.File]::WriteAllText((Join-Path $report 'trial.json'), ($metadata | ConvertTo-Json -Depth 3), $utf8)
    $archive = Join-Path (Split-Path $trial -Parent) ($trialName + '.zip')
    Compress-Archive -LiteralPath (Join-Path $report 'game.log'), (Join-Path $report 'trial.json') -DestinationPath $archive
    Write-Host ('Report ready: ' + $archive)
    Write-Host 'Send only this ZIP. It contains game diagnostics and trial metadata, not a packet capture.'
}
if ($failed) { exit 1 }
