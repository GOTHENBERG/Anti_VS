param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot 'dist'),
    [switch]$SkipBuild,
    [switch]$LanOnly
)

$ErrorActionPreference = 'Stop'
$binary = Join-Path $PSScriptRoot 'target/release/Anti_VS.exe'
Push-Location $PSScriptRoot
try {
    if (!$SkipBuild) {
        $cargoArguments = @('build', '--locked', '--release')
        if ($LanOnly) { $cargoArguments += '--no-default-features' }
        cargo @cargoArguments
        if ($LASTEXITCODE -ne 0) { throw "cargo build: $LASTEXITCODE" }
    }

    if (!(Test-Path -LiteralPath $binary -PathType Leaf)) {
        throw "Не найден исполняемый файл $binary"
    }
    $output = [System.IO.Path]::GetFullPath($OutputDirectory)
    New-Item -ItemType Directory -Force -Path $output | Out-Null
    $stage = Join-Path $output ('.stage-' + [Guid]::NewGuid().ToString('N'))
    $package = Join-Path $stage 'Anti_VS'
    New-Item -ItemType Directory -Path $package | Out-Null
    Copy-Item -LiteralPath $binary -Destination $package
    Copy-Item -LiteralPath 'assets', 'models' -Destination $package -Recurse
    Copy-Item -LiteralPath 'LICENSE', 'README.md' -Destination $package
    $temporaryZip = Join-Path $stage 'Anti_VS-Windows.zip'
    Compress-Archive -LiteralPath $package -DestinationPath $temporaryZip
    Move-Item -LiteralPath $temporaryZip -Destination (Join-Path $output 'Anti_VS-Windows.zip') -Force
    Copy-Item -LiteralPath $binary -Destination (Join-Path $output 'Anti_VS.exe') -Force

    $resolvedStage = (Resolve-Path -LiteralPath $stage).Path
    if ([System.IO.Path]::GetDirectoryName($resolvedStage) -eq $output -and
        [System.IO.Path]::GetFileName($resolvedStage).StartsWith('.stage-')) {
        Remove-Item -LiteralPath $resolvedStage -Recurse -Force
    }
    Write-Host "Архив готов: $(Join-Path $output 'Anti_VS-Windows.zip')"
} finally {
    Pop-Location
}
