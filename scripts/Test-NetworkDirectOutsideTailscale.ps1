param(
    [string]$GameDirectory = $PSScriptRoot,
    [string]$TailscaleAlias = 'Tailscale',
    [Parameter(Mandatory=$true)][string]$MobileWiFiAlias,
    [string]$FallbackLanAddress = ''
)

$ErrorActionPreference = 'Stop'
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
if (!$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run in an elevated PowerShell.'
}

$game = (Resolve-Path -LiteralPath $GameDirectory).Path
$exe = Join-Path $game 'Anti_VS.exe'
$collector = Join-Path $PSScriptRoot 'Run-NetworkTrial.ps1'
if (!(Test-Path -LiteralPath $collector -PathType Leaf)) { throw 'Missing trial collector.' }
$hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($hash -ne '2c54cdea9947c561530e203a7166746fb4b293261037078cf61f64a273263223') {
    throw 'Unexpected game build.'
}
if (@(Get-Process -Name Anti_VS -ErrorAction SilentlyContinue | Where-Object Path -eq $exe).Count) {
    throw 'Close the existing trial game before starting this run.'
}

$vpn = Get-NetAdapter -Name $TailscaleAlias
$wifi = Get-NetAdapter -Name $MobileWiFiAlias
if ($vpn.Name -ne $TailscaleAlias -or $vpn.InterfaceDescription -notmatch 'Tailscale' -or $vpn.Status -ne 'Up') {
    throw 'The supplied alias must identify the active Tailscale adapter.'
}
if ($wifi.Name -ne $MobileWiFiAlias -or !$wifi.HardwareInterface -or $wifi.Status -ne 'Up') {
    throw 'The supplied Wi-Fi alias must identify an active physical interface.'
}
$radmin = @(Get-NetAdapter | Where-Object InterfaceDescription -match 'Radmin')
if (@($radmin | Where-Object Status -eq 'Up').Count) { throw 'The Radmin VPN adapter is still up.' }
if ((Get-NetAdapterBinding -Name $wifi.Name -ComponentID ms_tcpip6).Enabled) {
    throw 'The mobile Wi-Fi IPv6 binding is still enabled.'
}
if (@(Get-NetFirewallProfile -PolicyStore ActiveStore | Where-Object { !$_.Enabled }).Count) {
    throw 'The active firewall policy must already have all profiles enabled.'
}
$route = Find-NetRoute -RemoteIPAddress 1.1.1.1 | Where-Object { $_.CimClass.CimClassName -eq 'MSFT_NetRoute' }
if (!$route -or $route.InterfaceIndex -ne $wifi.ifIndex) {
    throw 'The selected route to the Internet is not on the supplied mobile Wi-Fi adapter.'
}

$restrictedInterface = $vpn.Name
$protocols = @('UDP')
$groupPrefix = 'AntiVS-DirectTrial-'
if ($FallbackLanAddress) {
    if ($FallbackLanAddress -notmatch '^(?<host>100\.\d{1,3}\.\d{1,3}\.\d{1,3}):\d{1,5}$') {
        throw 'The fallback test requires a numeric Tailscale IPv4 and port.'
    }
    $vpnHostAddress = $Matches['host']
    $vpnRoute = Find-NetRoute -RemoteIPAddress $vpnHostAddress | Where-Object { $_.CimClass.CimClassName -eq 'MSFT_NetRoute' }
    if (!$vpnRoute -or $vpnRoute.InterfaceIndex -ne $vpn.ifIndex) { throw 'The fallback host is not routed over Tailscale.' }
    $tailscaleCli = (Get-Command tailscale.exe -ErrorAction Stop).Source
    $trialInvitation = Microsoft.PowerShell.Utility\Read-Host 'Paste the relay control invitation (hidden)' -AsSecureString
    function Read-Host {
        param([string]$Prompt, [switch]$AsSecureString)
        if (!$AsSecureString) { throw 'Only secure invitation input is supported.' }
        return $trialInvitation.Copy()
    }
    $restrictedInterface = $wifi.Name
    $protocols = @('UDP','TCP')
    $groupPrefix = 'AntiVS-FallbackTrial-'
}
$group = $groupPrefix + [Guid]::NewGuid().ToString('N')
$folder = Join-Path $game 'network-trials'
New-Item -ItemType Directory -Path $folder -Force | Out-Null
$timeline = Join-Path $folder ($group + '.jsonl')
$utf8 = New-Object Text.UTF8Encoding($false)
function Record([string]$event, $data) {
    $row = @{ utc=[DateTime]::UtcNow.ToString('o'); event=$event; data=$data }
    [IO.File]::AppendAllText($timeline, (($row | ConvertTo-Json -Depth 5 -Compress) + [Environment]::NewLine), $utf8)
}

function Get-VerifiedRules {
    $rules = @(Get-NetFirewallRule -PolicyStore ActiveStore -Group $group)
    if ($rules.Count -ne ($protocols.Count * 2)) {
        throw 'The expected number of test rules is not in ActiveStore.'
    }
    $seen = @{}
    foreach ($rule in $rules) {
        $interface = $rule | Get-NetFirewallInterfaceFilter
        $app = $rule | Get-NetFirewallApplicationFilter
        $port = $rule | Get-NetFirewallPortFilter
        $protocol = switch ([string]$port.Protocol) { '17' {'UDP'} '6' {'TCP'} default {[string]$port.Protocol} }
        $key = "$($rule.Direction)-$protocol"
        if ($rule.Enabled -ne 'True' -or $rule.Action -ne 'Block' -or $rule.Direction -notin @('Inbound','Outbound') -or
            @($interface.InterfaceAlias).Count -ne 1 -or $interface.InterfaceAlias -ne $restrictedInterface -or
            $app.Program -ne $exe -or $protocol -notin $protocols -or $seen.ContainsKey($key)) {
            throw 'An active rule does not match the intended game, interface, or protocol scope.'
        }
        $seen[$key] = $true
        [ordered]@{ direction=[string]$rule.Direction; interface=$restrictedInterface; program=$exe; protocol=$protocol }
    }
}

Record 'preflight' @{group=$group; exe_sha256=$hash; vpn=$vpn.Name; wifi=$wifi.Name; wifi_route=$route.InterfaceAlias; wifi_ipv6_enabled=$false; radmin_up=$false; fallback_lan=$FallbackLanAddress}
if ($FallbackLanAddress) {
    Record 'relay_before_block' @{}
    & $collector -GameDirectory $game -RelayOnly -NetworkLabel "$group relay-before" -DurationSeconds 25
}
$cleanup = "Get-NetFirewallRule -Group '$group' -ErrorAction SilentlyContinue | Remove-NetFirewallRule"
$action = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -Argument ('-NoProfile -Command "' + $cleanup + '"')
$trigger = New-ScheduledTaskTrigger -Once -At ((Get-Date).AddMinutes(5))
Register-ScheduledTask -TaskName $group -Action $action -Trigger $trigger -User SYSTEM -RunLevel Highest | Out-Null
try {
    foreach ($direction in @('Inbound','Outbound')) {
        foreach ($protocol in $protocols) {
            $name = "$group-$direction-$protocol"
            New-NetFirewallRule -Name $name -DisplayName $name -Group $group -Program $exe -InterfaceAlias $restrictedInterface -Protocol $protocol -Direction $direction -Action Block -Profile Any | Out-Null
        }
    }
    if ($FallbackLanAddress) {
        Record 'wifi_block_on' @{rules=@(Get-VerifiedRules)}
        & $collector -GameDirectory $game -RelayOnly -NetworkLabel "$group relay-blocked" -DurationSeconds 35
        Record 'wifi_block_verified_before_lan' @{rules=@(Get-VerifiedRules)}
        $pingJob = Start-Job -ArgumentList $tailscaleCli,$vpnHostAddress -ScriptBlock {
            param($cli,$peerAddress)
            Start-Sleep -Seconds 15
            $utc = [DateTime]::UtcNow.ToString('o')
            $lines = @(& $cli ping --c=2 --timeout=4s $peerAddress 2>&1 | ForEach-Object { [string]$_ })
            @{utc=$utc; lines=$lines; exit_code=$LASTEXITCODE}
        }
        try {
            & $collector -GameDirectory $game -LanAddress $FallbackLanAddress -NetworkLabel "$group lan-blocked" -DurationSeconds 80
            Record 'tailscale_ping_during_lan' (Receive-Job -Job $pingJob -Wait)
        } finally {
            Remove-Job -Job $pingJob -Force
        }
        Record 'wifi_block_verified_after_lan' @{rules=@(Get-VerifiedRules)}
    } else {
        Record 'udp_block_on' @{rules=@(Get-VerifiedRules)}
        Write-Host 'Paste the invitation promptly. The game runs for 80 seconds.'
        & $collector -GameDirectory $game -NetworkLabel "mobile IPv4-only guest; game UDP blocked on Tailscale; $group" -DurationSeconds 80
        Record 'udp_block_verified_after_game' @{rules=@(Get-VerifiedRules)}
    }
} finally {
    Get-NetFirewallRule -Group $group -ErrorAction SilentlyContinue | Remove-NetFirewallRule
    $remaining = @(Get-NetFirewallRule -PolicyStore ActiveStore -Group $group -ErrorAction SilentlyContinue).Count
    $offEvent = if ($FallbackLanAddress) { 'wifi_block_off' } else { 'udp_block_off' }
    Record $offEvent @{remaining_active_rules=$remaining}
    if ($remaining -ne 0) { throw 'Firewall cleanup is incomplete; the fallback task remains scheduled.' }
    Unregister-ScheduledTask -TaskName $group -Confirm:$false
    Write-Host ('Timeline ready: ' + $timeline)
}
if ($FallbackLanAddress) {
    Record 'relay_after_block' @{}
    try {
        & $collector -GameDirectory $game -RelayOnly -NetworkLabel "$group relay-after" -DurationSeconds 25
    } finally {
        $trialInvitation.Dispose()
    }
    Write-Host ('Fallback sequence finished: ' + $timeline)
}
