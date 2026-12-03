param(
    [Parameter(Mandatory)]
    [string]$PackageDirectory,
    [switch]$RenderSmoke
)

$ErrorActionPreference = 'Stop'
$package = (Resolve-Path -LiteralPath $PackageDirectory).Path
$arguments = @(
    (Join-Path $PSScriptRoot 'package_release.py'), 'verify',
    '--archive', (Join-Path $package 'Anti_VS-Windows.zip'),
    '--expected-binary', (Join-Path $package 'Anti_VS.exe')
)
if ($RenderSmoke) { $arguments += '--render-smoke' }
python @arguments
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
