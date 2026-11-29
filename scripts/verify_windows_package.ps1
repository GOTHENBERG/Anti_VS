param(
    [Parameter(Mandatory)]
    [string]$PackageDirectory
)

$ErrorActionPreference = 'Stop'
$source = Split-Path -Parent $PSScriptRoot
$package = (Resolve-Path -LiteralPath $PackageDirectory).Path
$tempRoot = [IO.Path]::TrimEndingDirectorySeparator((Resolve-Path -LiteralPath ([IO.Path]::GetTempPath())).Path)
$unpacked = Join-Path $tempRoot ('anti-vs-verify-' + [Guid]::NewGuid().ToString('N'))

function Assert-SameBytes([string]$Expected, [string]$Actual) {
    if ((Get-FileHash -LiteralPath $Expected).Hash -ne (Get-FileHash -LiteralPath $Actual).Hash) {
        throw "Extracted file differs from the build input: $Actual"
    }
}

$tracked = @(git -C $source -c core.quotepath=false ls-files -- assets models)
if ($LASTEXITCODE -ne 0 -or $tracked.Count -eq 0) { throw 'Cannot list tracked assets and models' }

try {
    Expand-Archive -LiteralPath (Join-Path $package 'Anti_VS-Windows.zip') -DestinationPath $unpacked
    $root = Join-Path $unpacked 'Anti_VS'
    $exe = Join-Path $root 'Anti_VS.exe'
    Assert-SameBytes (Join-Path $package 'Anti_VS.exe') $exe
    foreach ($file in ($tracked + @('LICENSE', 'README.md'))) {
        Assert-SameBytes (Join-Path $source $file) (Join-Path $root $file)
    }

    Push-Location $root
    try {
        $output = & $exe --sensor-schema
        if ($LASTEXITCODE -ne 0) { throw "Extracted executable failed with exit code $LASTEXITCODE" }
        $schema = ($output -join "`n") | ConvertFrom-Json
        if (!$schema.boss.Count -or !$schema.director.Count -or
            $schema.total -ne $schema.boss.Count + $schema.director.Count) {
            throw 'Extracted executable returned an invalid sensor schema'
        }
        Write-Output "Windows ZIP verified: $($tracked.Count) tracked resource files, $($schema.total) sensor inputs."
    } finally {
        Pop-Location
    }
} finally {
    if (Test-Path -LiteralPath $unpacked) {
        $resolved = (Resolve-Path -LiteralPath $unpacked).Path
        if ([IO.Path]::GetDirectoryName($resolved) -eq $tempRoot -and
            [IO.Path]::GetFileName($resolved).StartsWith('anti-vs-verify-')) {
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
}
