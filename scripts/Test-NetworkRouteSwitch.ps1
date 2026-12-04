param(
    [Parameter(Mandatory=$true)][string]$GamePath,
    [Parameter(Mandatory=$true)][int]$HostProcessId,
    [Parameter(Mandatory=$true)][string]$HostLog,
    [Parameter(Mandatory=$true)][int]$GuestSlot,
    [ValidateRange(0,1800)][int]$WaitForDirectSeconds = 0,
    [ValidateRange(30,120)][int]$BlockSeconds = 90,
    [ValidateRange(30,180)][int]$RecoverySeconds = 120
)
$ErrorActionPreference = 'Stop'
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
if (!(New-Object Security.Principal.WindowsPrincipal($identity)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Run in an elevated PowerShell.' }
$exe = (Resolve-Path -LiteralPath $GamePath).Path
$logPath = (Resolve-Path -LiteralPath $HostLog).Path
$gameProcess = Get-Process -Id $HostProcessId
if ($gameProcess.Path -ne $exe) { throw 'PID does not match the expected game.' }
if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -ne '2c54cdea9947c561530e203a7166746fb4b293261037078cf61f64a273263223') { throw 'Unexpected game build.' }
if (@(Get-NetFirewallProfile | Where-Object { !$_.Enabled }).Count) { throw 'All firewall profiles must already be enabled; this script will not change them.' }
$id = 'AntiVS-RouteTrial-' + [Guid]::NewGuid().ToString('N')
$output = Join-Path (Split-Path $logPath -Parent) ($id + '.jsonl')
$utf8 = New-Object Text.UTF8Encoding($false)
function Record([string]$kind, $data) {
    $row = @{ utc=[DateTime]::UtcNow.ToString('o'); event=$kind; data=$data }
    [IO.File]::AppendAllText($output, (($row | ConvertTo-Json -Depth 5 -Compress) + [Environment]::NewLine), $utf8)
}
function Observe([string]$phase) {
    $p = Get-Process -Id $HostProcessId -ErrorAction Stop
    if ($p.StartTime -ne $gameProcess.StartTime) { throw 'Host process changed.' }
    $line = [string](Get-Content -LiteralPath $logPath -Tail 1 -Encoding UTF8)
    $line = [regex]::Replace($line, 'iroh://\S+', '[invitation-redacted]')
    Record 'sample' @{phase=$phase; line=$line}
    return $line
}
$slotPattern = 'guest=Some\(' + $GuestSlot + '\) (?<fields>.*?)(?= guest=Some\(| tick=|$)'
# The audited build runs the standard 17-minute match at 20 ticks per second.
$ticksPerSecond = 20
$matchCapTicks = 17 * 60 * $ticksPerSecond
$latestStartTick = $matchCapTicks - ($BlockSeconds + $RecoverySeconds + 30) * $ticksPerSecond
if ($WaitForDirectSeconds -gt 0) {
    Record 'armed' @{wait_seconds=$WaitForDirectSeconds; slot=$GuestSlot}
    Write-Host 'Armed: waiting for the expected direct guest and advancing host tick.'
    $deadline = [DateTime]::UtcNow.AddSeconds($WaitForDirectSeconds)
    $previous = Observe 'waiting'
    $found = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Seconds 3
        $current = Observe 'waiting'
        $peer = [regex]::Match($current,$slotPattern)
        $a = [regex]::Match($previous,'tick=Some\((\d+)\)')
        $b = [regex]::Match($current,'tick=Some\((\d+)\)')
        $fresh = ((Get-Date).ToUniversalTime() - (Get-Item -LiteralPath $logPath).LastWriteTimeUtc).TotalSeconds -le 10
        if ($fresh -and $b.Success -and [long]$b.Groups[1].Value -gt $latestStartTick) {
            throw 'Not enough match time for the full route test. No rules were created.'
        }
        if ($fresh -and $peer.Success -and $peer.Groups['fields'].Value -match 'route=direct ' -and $peer.Groups['fields'].Value -match 'ready=true disconnected=false' -and $a.Success -and $b.Success -and [long]$b.Groups[1].Value -gt [long]$a.Groups[1].Value) { $found=$true; break }
        $previous = $current
    }
    if (!$found) { throw 'Timed out waiting for direct guest and advancing tick. No rules were created.' }
}
$first = Observe 'before'
Start-Sleep -Seconds 3
$second = Observe 'before'
$match = [regex]::Match($second,$slotPattern)
if (!$match.Success -or $match.Groups['fields'].Value -notmatch 'route=direct ' -or $match.Groups['fields'].Value -notmatch 'ready=true disconnected=false') { throw 'Expected guest is not ready on direct. No rules were created.' }
$tick1 = [regex]::Match($first,'tick=Some\((\d+)\)')
$tick2 = [regex]::Match($second,'tick=Some\((\d+)\)')
if (!$tick1.Success -or !$tick2.Success -or [long]$tick2.Groups[1].Value -le [long]$tick1.Groups[1].Value) { throw 'Host tick is not advancing. No rules were created.' }
if (((Get-Date).ToUniversalTime() - (Get-Item -LiteralPath $logPath).LastWriteTimeUtc).TotalSeconds -gt 10) { throw 'Stale host log.' }
if ([long]$tick2.Groups[1].Value -gt $latestStartTick) {
    throw 'Not enough match time for the full route test. No rules were created.'
}
# A SYSTEM task removes only this unique rule group if this shell is interrupted.
$cleanupCode = "Get-NetFirewallRule -Group '$id' -ErrorAction SilentlyContinue | Remove-NetFirewallRule"
$action = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -Argument ('-NoProfile -Command "' + $cleanupCode + '"')
$trigger = New-ScheduledTaskTrigger -Once -At ((Get-Date).AddMinutes(5))
Register-ScheduledTask -TaskName $id -Action $action -Trigger $trigger -User SYSTEM -RunLevel Highest | Out-Null
try {
    Record 'begin' @{pid=$HostProcessId; exe=$exe; slot=$GuestSlot; group=$id; block_seconds=$BlockSeconds; recovery_seconds=$RecoverySeconds}
    foreach ($direction in @('Inbound','Outbound')) {
        New-NetFirewallRule -Name ($id+'-'+$direction) -DisplayName ($id+'-'+$direction) -Group $id -Program $exe -Direction $direction -Protocol UDP -Action Block -Profile Any -Enabled True | Out-Null
    }
    $active = @(Get-NetFirewallRule -PolicyStore ActiveStore -Group $id)
    if ($active.Count -ne 2 -or @($active | Where-Object { $_.Enabled -ne 'True' -or $_.Action -ne 'Block' }).Count) { throw 'Rules were not active.' }
    Record 'udp_block_on' @{active_rules=$active.Count}
    $until = [DateTime]::UtcNow.AddSeconds($BlockSeconds)
    while ([DateTime]::UtcNow -lt $until) { $null = Observe 'udp_blocked'; Start-Sleep -Seconds 2 }
} finally {
    Get-NetFirewallRule -Group $id -ErrorAction SilentlyContinue | Remove-NetFirewallRule
    if (@(Get-NetFirewallRule -Group $id -ErrorAction SilentlyContinue).Count -eq 0) {
        Record 'udp_block_off' @{remaining_rules=0}
        Unregister-ScheduledTask -TaskName $id -Confirm:$false
    } else { throw 'Cleanup incomplete; SYSTEM fallback task remains scheduled.' }
}
$until = [DateTime]::UtcNow.AddSeconds($RecoverySeconds)
while ([DateTime]::UtcNow -lt $until) { $null = Observe 'after_unblock'; Start-Sleep -Seconds 2 }
Record 'end' @{note='Rule presence alone does not prove packet loss or a route transition. Check paired game logs.'}
Write-Host ('Timeline ready: ' + $output)
