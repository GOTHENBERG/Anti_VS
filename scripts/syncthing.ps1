[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet('Start', 'Open')]
    [string]$Mode,
    [string]$Executable = $env:ANTIVS_SYNCTHING_EXE,
    [string]$GuiUrl = $env:ANTIVS_SYNCTHING_GUI,
    [string]$HomeDirectory = $env:STHOMEDIR,
    [ValidateRange(1, 300)]
    [int]$TimeoutSeconds = 20,
    [switch]$NoBrowser
)

$ErrorActionPreference = 'Stop'

function Get-SyncthingExecutable {
    if ($Executable) {
        if (!(Test-Path -LiteralPath $Executable -PathType Leaf)) {
            throw "Syncthing executable does not exist: $Executable"
        }
        return (Resolve-Path -LiteralPath $Executable).Path
    }
    $command = Get-Command syncthing.exe -CommandType Application -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($command) { return $command.Source }
    if ($Mode -eq 'Start') {
        throw 'Syncthing was not found on PATH. Set ANTIVS_SYNCTHING_EXE or pass -Executable.'
    }
}

function Get-ConfiguredGuiUrl([string]$binary) {
    if ($env:STGUIADDRESS) {
        if ($env:STGUIADDRESS -match '^[a-z]+://') { return $env:STGUIADDRESS }
        return "http://$($env:STGUIADDRESS)"
    }
    if ($HomeDirectory) {
        $config = Join-Path $env:STHOMEDIR 'config.xml'
    } elseif ($binary) {
        $paths = & $binary paths
        if ($LASTEXITCODE -ne 0) { throw "syncthing paths exited with code $LASTEXITCODE" }
        # Syncthing prints each path on the line after its descriptive heading.
        $configLine = [Array]::IndexOf([string[]]$paths, 'Configuration file:')
        if ($configLine -lt 0 -or $configLine + 1 -ge $paths.Count) {
            throw 'Syncthing did not report a config.xml path. Pass -GuiUrl to set the GUI address.'
        }
        $config = $paths[$configLine + 1].Trim()
    } elseif ($env:STCONFDIR) {
        $config = Join-Path $env:STCONFDIR 'config.xml'
    } else {
        $config = Join-Path $env:LOCALAPPDATA 'Syncthing/config.xml'
    }

    if (!(Test-Path -LiteralPath $config -PathType Leaf)) { return 'http://127.0.0.1:8384/' }
    $gui = ([xml](Get-Content -LiteralPath $config -Raw)).configuration.gui
    if (!$gui -or $gui.enabled -ne 'true') {
        throw "Syncthing GUI is disabled in $config"
    }
    $scheme = if ($gui.tls -eq 'true') { 'https' } else { 'http' }
    return "${scheme}://$($gui.address)"
}

function Get-LocalGuiUri([string]$configuredAddress) {
    $uri = $null
    if (![Uri]::TryCreate($configuredAddress, [UriKind]::Absolute, [ref]$uri) -or
        $uri.Scheme -notin @('http', 'https') -or $uri.AbsolutePath -ne '/' -or
        $uri.UserInfo -or $uri.Query -or $uri.Fragment -or $uri.Port -lt 1) {
        throw 'Provide an HTTP(S) GUI URL with a local host and port, e.g. http://127.0.0.1:8384/.'
    }

    $builder = [UriBuilder]::new($uri)
    switch ($uri.Host) {
        '0.0.0.0' { $builder.Host = '127.0.0.1' }
        '[::]' { $builder.Host = '[::1]' }
        { $_ -in @('localhost', '127.0.0.1', '[::1]') } { }
        default { throw 'The launcher supports a local Syncthing GUI address. Pass -GuiUrl to use its loopback address.' }
    }
    return $builder.Uri
}

function Test-SyncthingReady([Uri]$uri) {
    try {
        $result = Invoke-RestMethod -Uri ([Uri]::new($uri, 'rest/noauth/health')) `
            -UseBasicParsing -TimeoutSec 1 -MaximumRedirection 0 -ErrorAction Stop
        return $result.status -eq 'OK'
    } catch {
        return $false
    }
}

function Test-GuiPortOccupied([Uri]$uri) {
    $client = [System.Net.Sockets.TcpClient]::new()
    try {
        $connection = $client.ConnectAsync($uri.DnsSafeHost, $uri.Port)
        return $connection.Wait(350) -and $client.Connected
    } catch {
        return $false
    } finally {
        $client.Dispose()
    }
}

try {
    if ($HomeDirectory) {
        $env:STHOMEDIR = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($HomeDirectory)
    }
    $binary = Get-SyncthingExecutable
    $address = if ($GuiUrl) { $GuiUrl } else { Get-ConfiguredGuiUrl $binary }
    $uri = Get-LocalGuiUri $address
    $ready = Test-SyncthingReady $uri
    $process = $null
    if (!$ready -and $Mode -eq 'Start') {
        if (Test-GuiPortOccupied $uri) {
            throw "GUI port $($uri.Port) is occupied and Syncthing health did not respond at $uri"
        }
        $arguments = @('serve', '--no-browser', '--no-console', '--no-port-probing')
        # A bootstrap without a config must use the same address as the health probe.
        $arguments += "--gui-address=$($uri.AbsoluteUri)"
        $process = Start-Process -FilePath $binary -ArgumentList $arguments -WindowStyle Hidden -PassThru
    }

    $timer = [System.Diagnostics.Stopwatch]::StartNew()
    while (!$ready -and $timer.Elapsed.TotalSeconds -lt $TimeoutSeconds) {
        if ($process -and $process.HasExited) {
            throw "Syncthing stopped before its GUI became ready (exit $($process.ExitCode))."
        }
        Start-Sleep -Milliseconds 250
        $ready = Test-SyncthingReady $uri
    }
    if (!$ready) {
        throw "Syncthing GUI health did not respond at $uri within $TimeoutSeconds seconds. Check the port, TLS trust and Syncthing log."
    }

    if (!$NoBrowser) { Start-Process -FilePath $uri.AbsoluteUri }
    Write-Output "Syncthing GUI ready at $uri"
    exit 0
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
