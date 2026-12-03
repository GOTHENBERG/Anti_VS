param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot 'dist'),
    [switch]$SkipBuild,
    [switch]$LanOnly,
    [switch]$Pause
)

$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (!$SkipBuild) {
        $cargoArguments = @('build', '--locked', '--release')
        if ($LanOnly) { $cargoArguments += '--no-default-features' }
        cargo @cargoArguments
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    $target = 'target'
    if ($env:CARGO_TARGET_DIR) { $target = $env:CARGO_TARGET_DIR }
    $binary = Join-Path $target 'release/Anti_VS.exe'
    python scripts/package_release.py build --binary $binary --output $OutputDirectory
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
    if ($Pause -and [Environment]::UserInteractive -and ![Console]::IsInputRedirected -and !$env:CI) {
        [void](Read-Host 'Press Enter to close')
    }
}
